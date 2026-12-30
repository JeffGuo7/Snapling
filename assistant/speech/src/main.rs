//! One explicit user recording per process. No audio paths, network or cache.
//! Default CLI accepts raw rate + PCM. The desktop uses bounded snapshots.
mod protocol;
use protocol::{LAST, MAX_BYTES, MAX_PREVIEWS, Pack};
use serde_json::json;
use sha2::{Digest, Sha256};
use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig, OfflineSenseVoiceModelConfig};
use std::io::{self, Read, Write};
use std::path::Path;

type Result<T> = std::result::Result<T, &'static str>;

fn verify(root: &Path, (name, size, hash): (&str, u64, &str)) -> Result<String> {
    let path = root.join(name);
    if !path
        .symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.len() == size)
    {
        return Err("speechModel");
    }
    let mut file = std::fs::File::open(&path)
        .map_err(|_| "speechModel")?
        .take(size + 1);
    let mut hasher = Sha256::new();
    io::copy(&mut file, &mut hasher).map_err(|_| "speechModel")?;
    if format!("{:x}", hasher.finalize()) != hash {
        return Err("speechModel");
    }
    path.to_str().map(str::to_owned).ok_or("speechModel")
}

fn samples(input: &[u8]) -> Result<(i32, Vec<f32>)> {
    let (header, bytes) = input.split_first_chunk::<4>().ok_or("speechInput")?;
    let rate = u32::from_le_bytes(*header);
    if !(8000..=192000).contains(&rate) {
        return Err("speechInput");
    }
    let max = rate as usize * 30 * 2;
    if bytes.len() > max || !bytes.len().is_multiple_of(2) {
        return Err("speechInput");
    }
    if bytes.len() < rate as usize / 2 {
        return Err("silence");
    }
    let data: Vec<f32> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&b| i16::from_le_bytes(b) as f32 / 32768.0)
        .collect();
    if !data.iter().any(|x| x.abs() > 0.003) {
        return Err("silence");
    }
    Ok((rate as i32, data))
}

fn load(pack: Pack) -> Result<OfflineRecognizer> {
    let root = protocol::model_dir(pack, &std::env::current_exe().map_err(|_| "speechModel")?)
        .ok_or("speechModel")?;
    let [model, tokens] = pack.assets(&root);
    let model = Some(verify(&root, model)?);
    let mut config = OfflineRecognizerConfig::default();
    match pack {
        Pack::Light => config.model_config.paraformer.model = model,
        Pack::Multi => {
            config.model_config.sense_voice = OfflineSenseVoiceModelConfig {
                model,
                language: Some("zh".into()),
                use_itn: true,
            }
        }
    }
    config.model_config.tokens = Some(verify(&root, tokens)?);
    config.model_config.num_threads = 3;
    OfflineRecognizer::create(&config).ok_or("speechModel")
}
fn decode(recognizer: &OfflineRecognizer, data: (i32, Vec<f32>)) -> Result<String> {
    let (rate, samples) = data;
    let stream = recognizer.create_stream();
    stream.accept_waveform(rate, &samples);
    recognizer.decode(&stream);
    let result = stream.get_result().ok_or("speechInput")?;
    let text = result.text.trim();
    if text.is_empty() || text.chars().count() > 2000 || text.chars().any(char::is_control) {
        return Err("silence");
    }
    Ok(text.to_owned())
}
fn read_frame(input: &mut impl Read) -> Result<(bool, Vec<u8>)> {
    let mut header = [0u8; 4];
    input.read_exact(&mut header).map_err(|_| "speechInput")?;
    let size = u32::from_le_bytes(header);
    let len = size & !LAST;
    if !(4..=MAX_BYTES).contains(&len) || !len.is_multiple_of(2) {
        return Err("speechInput");
    }
    let mut bytes = vec![0; len as usize];
    input.read_exact(&mut bytes).map_err(|_| "speechInput")?;
    Ok((size & LAST != 0, bytes))
}

fn recognize() -> Result<String> {
    let mut args = std::env::args().skip(1);
    let (pack, session) = match (args.next(), args.next(), args.next()) {
        (None, None, None) => (Pack::Multi, false),
        (Some(mode), Some(id), None) if matches!(mode.as_str(), "--model" | "--session") => {
            (Pack::parse(&id).ok_or("speechModel")?, mode == "--session")
        }
        _ => return Err("speechModel"),
    };
    // Initialize once per utterance, while the user speaks. No model is resident
    // between requests. Each preview starts with a fresh recognizer stream.
    let recognizer = load(pack)?;
    let mut input = io::stdin().lock();
    if !session {
        let mut raw = Vec::new();
        input
            .take(u64::from(MAX_BYTES) + 1)
            .read_to_end(&mut raw)
            .map_err(|_| "speechInput")?;
        let data = samples(&raw)?;
        drop(raw);
        return decode(&recognizer, data);
    }
    let mut output = io::stdout().lock();
    for n in 0..=MAX_PREVIEWS {
        let (last, frame) = read_frame(&mut input)?;
        if !last && n >= MAX_PREVIEWS {
            return Err("speechInput");
        }
        let audio = samples(frame.as_slice());
        drop(frame);
        let answer = audio.and_then(|a| decode(&recognizer, a));
        if last {
            return answer;
        }
        let draft = match answer {
            Ok(text) => text,
            Err("silence") => String::new(),
            Err(e) => return Err(e),
        };
        writeln!(output, "{}", json!({"partial":draft}))
            .and_then(|_| output.flush())
            .map_err(|_| "cancelled")?;
    }
    Err("speechInput")
}
fn main() {
    let value = match recognize() {
        Ok(text) => json!({"text":text}),
        Err(code) => json!({"error":code}),
    };
    let _ = writeln!(io::stdout().lock(), "{value}");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_too_short_or_malformed_audio_without_loading_the_model() {
        assert_eq!(samples(&[][..]), Err("speechInput"));
        assert_eq!(samples(&800u32.to_le_bytes()[..]), Err("speechInput"));
        let mut buffer = 16000u32.to_le_bytes().to_vec();
        buffer.push(0);
        assert_eq!(samples(buffer.as_slice()), Err("speechInput"));
        buffer.resize(16004, 0);
        assert_eq!(samples(buffer.as_slice()), Err("silence"));
        buffer[5] = 16;
        assert_eq!(samples(buffer.as_slice()).unwrap().1.len(), 8000);
        buffer.resize(960006, 0);
        assert_eq!(samples(buffer.as_slice()), Err("speechInput"));
    }

    #[test]
    fn validates_the_snapshot_frame_before_allocating() {
        for size in [0, 3, 5, LAST, MAX_BYTES + 1, u32::MAX] {
            assert_eq!(read_frame(&mut &size.to_le_bytes()[..]), Err("speechInput"));
        }
        assert_eq!(read_frame(&mut &8u32.to_le_bytes()[..]), Err("speechInput"));
        let input = [(LAST | 4).to_le_bytes(), 16000u32.to_le_bytes()].concat();
        assert_eq!(
            read_frame(&mut input.as_slice()),
            Ok((true, 16000u32.to_le_bytes().to_vec()))
        );
        assert!(Pack::parse("../external").is_none());
    }
}
