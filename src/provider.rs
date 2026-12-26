use crate::engine;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
pub struct Provider {
    pub id: String,
    pub name: String,
    search: String,
}

impl Provider {
    pub fn matches(&self, query: &str) -> bool {
        self.search.contains(&query.trim().to_lowercase())
    }
}

// The Pi build, desktop pickers and Windows uninstaller share this allowlist.
pub static PROVIDERS: std::sync::LazyLock<Vec<Provider>> = std::sync::LazyLock::new(|| {
    let data: Vec<Value> = serde_json::from_str(include_str!("../kernel/providers.json")).unwrap();
    data.iter()
        .map(|row| {
            let id = row["id"].as_str().unwrap().to_owned();
            let name = row["name"].as_str().unwrap().to_owned();
            let alias = row["alias"].as_str().unwrap_or("");
            let search = format!("{name} {id} {alias}").to_lowercase();
            Provider { id, name, search }
        })
        .collect()
});
pub const KEY_ERROR: &str = "请在「模型设置」中填写此服务的 API 密钥。";
pub const KERNEL_ERROR: &str = "无法启动内置 Pi，请重新安装轻划。";
pub fn offline_ready(b: &Path) -> bool {
    b.join(engine::RUNTIME).is_file()
        && ["en-zh", "zh-en"].iter().all(|pair| {
            let dir = b.join("models").join(pair);
            [
                "shared.bin",
                "encoder_model_quantized.onnx",
                "decoder_model_merged_quantized.onnx",
                "source.spm",
                "vocab.json",
            ]
            .iter()
            .all(|f| dir.join(f).is_file())
        })
}

#[derive(Default, Clone, Copy, Debug, Eq, PartialEq)]
pub enum OcrMode {
    #[default]
    Auto,
    System,
    Tesseract,
    Vision,
}
impl OcrMode {
    pub const ALL: [Self; 4] = [Self::Auto, Self::System, Self::Tesseract, Self::Vision];
    pub fn id(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::System => "system",
            Self::Tesseract => "tesseract",
            Self::Vision => "vision",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub provider: String,
    pub model: String,
    pub ocr: OcrMode,
}
impl Choice {
    pub fn read(path: &Path) -> Option<Self> {
        Self::parse(&fs::read(path).ok()?)
    }
    // Keep preferences separate from secrets. Also migrate the active pair in legacy files.
    pub fn preferences(path: &Path) -> BTreeMap<String, String> {
        let bytes = fs::read(path).unwrap_or_default();
        let saved: Value = serde_json::from_slice(&bytes).unwrap_or_default();
        let mut names = BTreeMap::new();
        for service in PROVIDERS.iter() {
            if let Some(model) = saved["lastModels"][&service.id].as_str() {
                names.insert(service.id.clone(), model.to_owned());
            }
        }
        if let Some(active) = Self::parse(&bytes) {
            names.insert(active.provider, active.model);
        }
        names
    }
    pub fn preferred(path: &Path, provider: &str, models: &[String]) -> usize {
        Self::preferences(path)
            .get(provider)
            .and_then(|last| models.iter().position(|name| name == last))
            .unwrap_or_default()
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let mut names = Self::preferences(path);
        names.insert(self.provider.clone(), self.model.clone());
        let document = json!({"provider":self.provider,"model":self.model,"ocr":self.ocr.id(),"lastModels":names});
        fs::write(path, document.to_string())
    }
    fn parse(data: &[u8]) -> Option<Self> {
        let v: Value = serde_json::from_slice(data).ok()?;
        let provider = v["provider"].as_str()?;
        let model = v["model"].as_str()?;
        PROVIDERS.iter().any(|p| p.id == provider).then(|| Self {
            provider: provider.into(),
            model: model.into(),
            ocr: OcrMode::ALL
                .into_iter()
                .find(|m| Some(m.id()) == v["ocr"].as_str())
                .unwrap_or_default(),
        })
    }
    pub fn supports_image(&self, base: &Path) -> bool {
        !self.offline() && ModelCatalog::load(base).supports_image(&self.provider, &self.model)
    }
    pub fn offline(&self) -> bool {
        self.provider == "offline"
    }
}

/// One snapshot per settings session. Saving and dispatch still check the on-disk catalog.
#[derive(Default)]
pub struct ModelCatalog(Value);

impl ModelCatalog {
    pub fn load(base: &Path) -> Self {
        let data = fs::read(base.join("kernel/models.json")).unwrap_or_default();
        Self(serde_json::from_slice(&data).unwrap_or_default())
    }

    pub fn supports_image(&self, provider: &str, model: &str) -> bool {
        self.0["vision"][provider]
            .as_array()
            .is_some_and(|list| list.iter().any(|m| m.as_str() == Some(model)))
    }

    pub fn models(&self, provider: &str) -> Vec<String> {
        if provider == "offline" {
            vec!["OPUS-MT  ·  中英双向".into()]
        } else {
            self.0[provider]
                .as_array()
                .and_then(|names| {
                    names
                        .iter()
                        .map(|name| name.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default()
        }
    }
}

pub fn models(base: &Path, provider: &str) -> Vec<String> {
    ModelCatalog::load(base).models(provider)
}
fn response(line: &str) -> Result<String, String> {
    let v: Value = serde_json::from_str(line).map_err(|_| KERNEL_ERROR)?;
    if let Some(text) = v["result"].as_str().filter(|t| !t.trim().is_empty()) {
        return Ok(text.to_owned());
    }
    Err(match v["error"].as_str() {
        Some("401" | "403") => "密钥无效或无权限，请检查模型设置和服务商权限。",
        Some("402" | "429") => "服务额度不足或请求频繁，请检查余额或稍后再试。",
        Some("model" | "404" | "400") => "该模型不可用，请点「模型设置」切换。",
        Some("timeout") => "请求超时，请重试。",
        Some("length") => "译文过长，请分段翻译。",
        _ => "翻译失败，请检查网络、模型和服务状态。",
    }
    .into())
}

pub fn translate(
    base: &Path,
    choice: &Choice,
    secret: String,
    text: &str,
    layout: bool,
    stale: impl Fn() -> bool,
) -> Result<String, String> {
    let folder = base.join("kernel");
    let mut request = json!({"provider":choice.provider,"model":choice.model,"key":secret,"text":text,
        "target":if engine::direction(text)=="zh-en"{"English"}else{"Chinese"}});
    if layout && text.contains('\n') {
        request["task"] = json!("layout");
    }
    invoke(&folder, request, Vec::new(), stale)
}

// Called only for a per-capture confirmation bound to a specific provider and model.
pub(crate) fn vision(
    base: &Path,
    choice: &Choice,
    crop: &crate::ocr::Crop,
    key: fn(&str) -> Option<String>,
    stale: impl Fn() -> bool,
) -> Result<(String, String), String> {
    if choice.ocr != OcrMode::Vision || !choice.supports_image(base) {
        return Err("该模型不支持图片，请更换模型或使用本机识别。".into());
    }
    if stale() {
        return Err("已取消".into());
    }
    let secret = key(&choice.provider).ok_or(KEY_ERROR)?;
    let image = crop.gray()?;
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, image.width as u32, image.height as u32);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header().map_err(|_| crate::ocr::FAILED)?;
        writer
            .write_image_data(&image.pixels)
            .map_err(|_| crate::ocr::FAILED)?;
        writer.finish().map_err(|_| crate::ocr::FAILED)?;
    }
    if bytes.len() > 8 * 1024 * 1024 {
        return Err(crate::ocr::TOO_LARGE.into());
    }
    let request = json!({"task":"vision","imageBytes":bytes.len(),"provider":choice.provider,"model":choice.model,"key":secret});
    let answer = invoke(&base.join("kernel"), request, bytes, stale)?;
    parse_vision(&answer)
}

fn parse_vision(answer: &str) -> Result<(String, String), String> {
    const BAD: &str = "视觉模型未返回可用译文，请重选或改用本机识别。";
    let raw = answer
        .trim()
        .trim_start_matches("```json")
        .trim_matches('`');
    let data: Value = serde_json::from_str(raw).map_err(|_| BAD)?;
    let source = data["source"].as_str().ok_or(BAD)?.trim();
    let text = data["translation"].as_str().ok_or(BAD)?.trim();
    if source.is_empty() {
        return Err(crate::ocr::EMPTY.into());
    }
    if text.is_empty() {
        return Err(BAD.into());
    }
    Ok((source.into(), text.into()))
}
fn invoke(
    folder: &Path,
    request: Value,
    bytes: Vec<u8>,
    stale: impl Fn() -> bool,
) -> Result<String, String> {
    let mut command = Command::new(folder.join(format!("node{}", std::env::consts::EXE_SUFFIX)));
    let mut process = crate::quiet(&mut command)
        .arg("--no-addons")
        .arg(folder.join("pi.cjs"))
        .current_dir(folder)
        .env_remove("NODE_OPTIONS")
        .env_remove("NODE_PATH")
        .env_remove("NODE_TLS_REJECT_UNAUTHORIZED")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| KERNEL_ERROR)?;
    if stale() {
        let _ = process.kill();
        let _ = process.wait();
        return Err("已取消".into());
    }
    let mut input = process.stdin.take().unwrap();
    let output = process.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut line = String::new();
        if writeln!(input, "{request}").is_ok() && input.write_all(&bytes).is_ok() {
            drop(bytes);
            let _ = BufReader::new(output).read_line(&mut line);
        }
        let _ = tx.send(line);
    });
    let t = Instant::now();
    let result = loop {
        if stale() || t.elapsed() > Duration::from_secs(31) {
            break Err("翻译已取消或超时。".into());
        }
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(s) => break response(&s),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break Err(KERNEL_ERROR.into()),
            Err(_) => (),
        }
    };
    let _ = process.kill();
    let _ = process.wait();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn services_are_unique_and_searchable() {
        let mut ids = std::collections::HashSet::new();
        for item in PROVIDERS.iter() {
            assert!(ids.insert(&item.id));
            assert!(item.matches(&item.id));
            assert!(item.matches(&item.name));
            let data = json!({"provider":item.id, "model":"example"});
            assert_eq!(
                Choice::parse(data.to_string().as_bytes()).unwrap().provider,
                item.id
            );
        }
        for query in ["gPt", "谷歌", "智谱", "Kimi", "glm", "通义", "deepseek"] {
            assert!(PROVIDERS.iter().any(|p| p.matches(query)));
        }
    }
    #[test]
    fn saved_model_per_provider_and_legacy_migration() {
        let dir = std::env::current_exe()
            .unwrap()
            .with_file_name(format!("snapling-prefs-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("provider.json");
        fs::write(&path, br#"{"provider":"deepseek","model":"old"}"#).unwrap();
        let current = Choice {
            provider: "openai".into(),
            model: "new".into(),
            ocr: OcrMode::Auto,
        };
        current.save(&path).unwrap();
        assert_eq!(Choice::read(&path), Some(current));
        let list = ["default".into(), "old".into(), "new".into()];
        assert_eq!(Choice::preferred(&path, "deepseek", &list), 1);
        assert_eq!(Choice::preferred(&path, "openai", &list), 2);
        assert_eq!(Choice::preferred(&path, "deepseek", &list[..1]), 0);
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn existing_config_and_errors() {
        let old = Choice::parse(br#"{"provider":"offline","model":"OPUS-MT"}"#).unwrap();
        assert!(old.offline());
        assert_eq!(old.ocr, OcrMode::Auto);
        assert!(
            vision(
                Path::new("."),
                &old,
                &crate::ocr::Crop {
                    width: 2,
                    height: 2,
                    pixels: vec![0; 16]
                },
                |_| panic!(),
                || false
            )
            .is_err()
        );
        assert!(parse_vision("not JSON").is_err());
        assert_eq!(
            parse_vision(r#"{"source":"File","translation":"文件"}"#).unwrap(),
            ("File".into(), "文件".into())
        );
        assert!(Choice::parse(br#"{"provider":"other","model":"fake"}"#).is_none());
        assert_eq!(response(r#"{"result":"译文"}"#).unwrap(), "译文");
        assert!(
            !response(r#"{"error":"401","detail":"private"}"#)
                .unwrap_err()
                .contains("private")
        );
    }
}
