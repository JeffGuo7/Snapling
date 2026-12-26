use ort::{
    session::{Session, SessionInputValue},
    value::{DynValue, Tensor},
};
use sentencepiece_rs::SentencePieceProcessor;
use std::{collections::HashMap, fs, path::Path};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn direction(s: &str) -> &'static str {
    let han = s
        .chars()
        .filter(|c| matches!(c, '\u{3400}'..='\u{9fff}'))
        .count();
    let latin = s.chars().filter(|c| c.is_ascii_alphabetic()).count();
    if han > 0 && han * 5 >= latin {
        "zh-en"
    } else {
        "en-zh"
    }
}

pub const RUNTIME: &str = if cfg!(windows) {
    "onnxruntime.dll"
} else if cfg!(target_os = "macos") {
    "libonnxruntime.dylib"
} else {
    "libonnxruntime.so"
};

pub fn init(base: &Path) -> Result<()> {
    let lib = base.join(RUNTIME);
    if !lib.is_file() {
        return Err(format!("缺少 {RUNTIME}").into());
    }
    ort::init_from(lib.to_string_lossy())
        .with_telemetry(false)
        .commit()?;
    Ok(())
}

pub struct Engine {
    pub pair: &'static str,
    encoder: Session,
    decoder: Session,
    sp: SentencePieceProcessor,
    ids: HashMap<String, i64>,
    words: Vec<String>,
}

impl Engine {
    pub fn load(base: &Path, pair: &'static str) -> Result<Self> {
        let p = base.join("models").join(pair);
        let load = |name: &str| {
            Session::builder()?
                .with_execution_providers([
                    ort::execution_providers::CPUExecutionProvider::default()
                        .with_arena_allocator(false)
                        .build(),
                ])?
                .with_intra_threads(3)?
                .with_inter_threads(1)?
                .with_intra_op_spinning(false)?
                .with_inter_op_spinning(false)?
                .commit_from_file(p.join(name))
        };
        let encoder = load("encoder_model_quantized.onnx")?;
        let decoder = load("decoder_model_merged_quantized.onnx")?;
        let sp = SentencePieceProcessor::open(p.join("source.spm"))?;
        let ids: HashMap<String, i64> = serde_json::from_slice(&fs::read(p.join("vocab.json"))?)?;
        let mut words = vec![String::new(); 65001];
        for (word, &id) in &ids {
            if let Some(slot) = words.get_mut(id as usize) {
                *slot = word.replace('▁', " ")
            }
        }
        Ok(Self {
            pair,
            encoder,
            decoder,
            sp,
            ids,
            words,
        })
    }
    pub fn translate(&mut self, text: &str, cancel: impl Fn() -> bool) -> Result<String> {
        let pieces = self.sp.encode(text)?;
        if pieces.len() > 510 {
            return Err("文字较长，请分段划选".into());
        }
        let mut ids = pieces
            .iter()
            .map(|w| self.ids.get(w).copied().unwrap_or(1))
            .collect::<Vec<_>>();
        ids.push(0);
        let n = ids.len();
        let mask = Tensor::from_array(([1, n], vec![1i64; n]))?;
        let src = Tensor::from_array(([1, n], ids))?;
        let hidden = self
            .encoder
            .run(ort::inputs![src, &mask])?
            .remove("last_hidden_state")
            .ok_or("模型输出异常")?;
        let names = self
            .decoder
            .inputs
            .iter()
            .map(|v| v.name.clone())
            .collect::<Vec<_>>();
        let mut kv = Vec::<DynValue>::new();
        for _ in 0..24 {
            kv.push(
                Tensor::<f32>::new(&ort::memory::Allocator::default(), [1usize, 8, 0, 64])?
                    .into_dyn(),
            );
        }
        let mut prev = 65000i64;
        let mut output = String::new();
        let mut history = Vec::new();
        for step in 0..(n * 3 + 16).min(511) {
            if cancel() {
                return Err("已取消".into());
            }
            let mut args: Vec<(&str, SessionInputValue)> = vec![
                ("encoder_attention_mask", (&mask).into()),
                (
                    "input_ids",
                    Tensor::from_array(([1, 1], vec![prev]))?.into(),
                ),
                ("encoder_hidden_states", (&hidden).into()),
            ];
            for (i, val) in kv.iter().enumerate() {
                args.push((&names[i + 3], val.into()))
            }
            args.push((
                "use_cache_branch",
                Tensor::from_array(([1], vec![step != 0]))?.into(),
            ));
            let mut out = self.decoder.run(args)?;
            let (_, scores) = out["logits"].try_extract_tensor::<f32>()?;
            let mut best = f32::NEG_INFINITY;
            let mut next = 0;
            for (id, &v) in scores.iter().take(65000).enumerate() {
                if v > best && id != 1 {
                    best = v;
                    next = id;
                }
            }
            if next == 0 {
                break;
            }
            history.push(next);
            let len = history.len();
            if (1..=8)
                .any(|k| len >= k * 4 && history[len - k * 4..len - k] == history[len - k * 3..])
            {
                return Err("译文重复，请缩短选区重试".into());
            }
            output.push_str(&self.words[next]);
            prev = next as i64;
            // After step zero, the merged decoder returns empty encoder caches.
            for (i, slot) in kv.iter_mut().enumerate() {
                if step == 0 || i % 4 < 2 {
                    let name = names[i + 3].replace("past_key_values.", "present.");
                    *slot = out.remove(name).ok_or("缺少缓存")?;
                }
            }
        }
        let s = output.trim();
        if s.is_empty() {
            return Err("没有译文，请重新选择文字".into());
        }
        Ok(if self.pair == "en-zh" {
            s.replace(" 。", "。")
                .replace(" ,", ",")
                .replace(" ，", "，")
                .replace(" ！", "！")
                .replace(" ？", "？")
        } else {
            s.to_owned()
        })
    }
}

pub fn lookup(base: &Path, text: &str) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let key = text
        .trim_matches(|c: char| c.is_ascii_punctuation() || "。，！？“”‘’（）".contains(c))
        .to_ascii_lowercase();
    let b = key.as_bytes();
    if !b.first()?.is_ascii_lowercase()
        || !b
            .iter()
            .all(|c| c.is_ascii_lowercase() || *c == 39 || *c == 45)
    {
        return None;
    }
    let i = (b[0] - 97) as u64 * 27
        + b.get(1)
            .filter(|c| c.is_ascii_lowercase())
            .map_or(0, |c| (c - 96) as u64);
    let mut f = fs::File::open(base.join("models/words.bin")).ok()?;
    f.seek(SeekFrom::Start(i * 4)).ok()?;
    let mut bytes = [0u8; 4];
    f.read_exact(&mut bytes).ok()?;
    let start = u32::from_le_bytes(bytes);
    f.read_exact(&mut bytes).ok()?;
    let len = u32::from_le_bytes(bytes).checked_sub(start)?;
    if len > 4_000_000 {
        return None;
    }
    let mut buf = String::new();
    f.seek(SeekFrom::Start(start as u64)).ok()?;
    f.take(len as u64).read_to_string(&mut buf).ok()?;
    buf.lines().find_map(|line| {
        let (word, def) = line.split_once('\t')?;
        (word == key).then(|| def.to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn language() {
        assert_eq!(direction("便携版 Windows 软件"), "zh-en");
        assert_eq!(direction("Middle mouse button"), "en-zh");
    }
    #[test]
    #[cfg_attr(
        not(windows),
        ignore = "requires a native ONNX runtime and restored portable models"
    )]
    fn offline() -> Result<()> {
        let base = Path::new("portable");
        init(base)?;
        for values in [
            [
                "Hello, how are you?",
                "Select text and click the middle mouse button.",
                "Settings",
                "download",
                "translation",
                "The file has been saved to your computer.",
            ],
            [
                "今天天气很好。",
                "请把文件发给我。",
                "你好",
                "翻译",
                "截图",
                "我想做一个小软件。",
            ],
        ] {
            let t = std::time::Instant::now();
            let mut eng = Engine::load(base, direction(values[0]))?;
            eprintln!("load {:?}", t.elapsed());
            for s in values {
                let t = std::time::Instant::now();
                let r = match lookup(base, s) {
                    Some(r) => r,
                    None => eng.translate(s, || false)?,
                };
                eprintln!("{s} => {r} {:?}", t.elapsed());
                assert!(!r.is_empty());
            }
        }
        Ok(())
    }
}
