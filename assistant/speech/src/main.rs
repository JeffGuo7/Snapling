//! One explicit user recording per process. No audio paths, network or cache.
//! File format on stdin is little-endian u32 sample rate, then mono i16 PCM.
use serde_json::json;
use sha2::{Digest, Sha256};
use sherpa_onnx::{OfflineRecognizer, OfflineRecognizerConfig, OfflineSenseVoiceModelConfig};
use std::io::{self, Read, Write};
use std::path::Path;

const MODEL: (&str, u64, &str) = (
    "model.int8.onnx",
    239_233_841,
    "c71f0ce00bec95b07744e116345e33d8cbbe08cef896382cf907bf4b51a2cd51",
);
const TOKENS: (&str, u64, &str) = (
    "tokens.txt",
    315_894,
    "f449eb28dc567533d7fa59be34e2abca8784f771850c78a47fb731a31429a1dc",
);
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

fn samples(mut input: impl Read) -> Result<(i32, Vec<f32>)> {
    let mut header = [0; 4];
    input.read_exact(&mut header).map_err(|_| "speechInput")?;
    let rate = u32::from_le_bytes(header);
    if !(8000..=192000).contains(&rate) {
        return Err("speechInput");
    }
    let max = rate as usize * 30 * 2;
    let mut bytes = Vec::new();
    input
        .take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "speechInput")?;
    if bytes.len() > max || !bytes.len().is_multiple_of(2) {
        return Err("speechInput");
    }
    if bytes.len() < rate as usize / 2 {
        return Err("silence");
    }
    let data: Vec<f32> = bytes
        .chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0)
        .collect();
    if !data.iter().any(|x| x.abs() > 0.003) {
        return Err("silence");
    }
    Ok((rate as i32, data))
}

fn recognize() -> Result<String> {
    let root = std::env::current_exe()
        .map_err(|_| "speechModel")?
        .with_file_name("sensevoice");
    let mut config = OfflineRecognizerConfig::default();
    config.model_config.sense_voice = OfflineSenseVoiceModelConfig {
        model: Some(verify(&root, MODEL)?),
        language: Some("auto".into()),
        use_itn: true,
    };
    config.model_config.tokens = Some(verify(&root, TOKENS)?);
    config.model_config.num_threads = 3;
    let recognizer = OfflineRecognizer::create(&config).ok_or("speechModel")?;
    // The parent starts this worker on microphone activation so model loading
    // overlaps speech. Dropping the parent pipe cancels a pending request.
    let (rate, samples) = samples(io::stdin().lock())?;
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
}
