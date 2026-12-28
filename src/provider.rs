use crate::{engine, translation::process::run_pi};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::ErrorKind,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};
pub struct Provider {
    pub id: String,
    pub name: String,
    search: String,
}

impl Provider {
    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        self.search.contains(&query) || crate::locale::t(&self.name).to_lowercase().contains(&query)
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
const SETUP_ERROR: &str = "请在「模型设置」选择可用的在线模型。";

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
        if !self.configured() {
            return Err(std::io::Error::new(ErrorKind::InvalidInput, SETUP_ERROR));
        }
        let mut names = Self::preferences(path);
        names.insert(self.provider.clone(), self.model.clone());
        let document = json!({"provider":self.provider,"model":self.model,"ocr":self.ocr.id(),"lastModels":names});
        fs::write(path, document.to_string())
    }
    fn parse(data: &[u8]) -> Option<Self> {
        let v: Value = serde_json::from_slice(data).ok()?;
        // Previous selections may reference removed providers. Remembered
        // models are suggestions for the picker, never an automatic fallback.
        let choice = Self {
            provider: v["provider"].as_str()?.into(),
            model: v["model"].as_str()?.into(),
            ocr: OcrMode::ALL
                .into_iter()
                .find(|m| Some(m.id()) == v["ocr"].as_str())
                .unwrap_or_default(),
        };
        choice.configured().then_some(choice)
    }
    pub(crate) fn configured(&self) -> bool {
        !self.model.trim().is_empty() && PROVIDERS.iter().any(|p| p.id == self.provider)
    }
    pub fn supports_image(&self, base: &Path) -> bool {
        self.configured() && ModelCatalog::load(base).supports_image(&self.provider, &self.model)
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
        if !PROVIDERS.iter().any(|p| p.id == provider) {
            return Vec::new();
        }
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

pub fn models(base: &Path, provider: &str) -> Vec<String> {
    ModelCatalog::load(base).models(provider)
}
fn plugin_text(text: &str, max: usize) -> bool {
    !text.trim().is_empty()
        && text.chars().count() <= max
        && text.chars().all(|c| {
            matches!(c, '\t' | '\n' | '\r')
                || (!c.is_control()
                    && !matches!(c, '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}'
                        | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}'))
        })
}

fn response(line: &str, plugin: bool) -> Result<String, String> {
    const BAD_OUTPUT: &str = "模型结果过长或含不可显示的字符，请缩短输入后重试。";
    let v: Value = serde_json::from_str(line).map_err(|_| KERNEL_ERROR)?;
    if let Some(text) = v["result"].as_str().filter(|t| !t.trim().is_empty()) {
        if plugin && !plugin_text(text, 16384) {
            return Err(BAD_OUTPUT.into());
        }
        return Ok(text.to_owned());
    }
    Err(match v["error"].as_str() {
        Some("401" | "403") => "密钥无效或无权限，请检查模型设置和服务商权限。",
        Some("402" | "429") => "服务额度不足或请求频繁，请检查余额或稍后再试。",
        Some("model" | "404" | "400") => "该模型不可用，请点「模型设置」切换。",
        Some("timeout") => "请求超时，请重试。",
        Some("length" | "output") if plugin => BAD_OUTPUT,
        _ if plugin => "插件请求失败，请检查网络、模型和服务状态。",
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
    if stale() {
        return Err("已取消".into());
    }
    if !choice.configured() {
        return Err(SETUP_ERROR.into());
    }
    let folder = base.join("kernel");
    let mut request = json!({"provider":choice.provider,"model":choice.model,"key":secret,"text":text,
        "target":engine::direction(text).1.prompt()});
    if layout && text.contains('\n') {
        request["task"] = json!("layout");
    }
    invoke(&folder, request, Vec::new(), stale)
}

/// The host must bind confirmation, model selection and credentials to the
/// same action. Plugins provide only an instruction and the submitted text.
pub fn plugin(
    base: &Path,
    choice: &Choice,
    secret: String,
    instruction: &str,
    text: &str,
    stale: impl Fn() -> bool,
) -> Result<String, String> {
    if stale() {
        return Err("已取消".into());
    }
    if !plugin_text(instruction, 2048) || !plugin_text(text, 4096) {
        return Err(
            "请检查插件指令和输入文字。指令限 2048 字，输入限 4096 字，请移除控制字符。".into(),
        );
    }
    if !choice.configured() || !models(base, &choice.provider).contains(&choice.model) {
        return Err(SETUP_ERROR.into());
    }
    if secret.is_empty() || secret.len() > 4096 || !secret.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(KEY_ERROR.into());
    }
    let request = json!({
        "task": "plugin", "provider": choice.provider, "model": choice.model,
        "key": secret, "instruction": instruction, "text": text,
    });
    invoke(&base.join("kernel"), request, Vec::new(), stale)
}

// Called only for a per-capture confirmation bound to a specific provider and model.
pub(crate) fn vision(
    base: &Path,
    choice: &Choice,
    crop: &crate::ocr::Crop,
    key: fn(&str) -> Option<String>,
    stale: impl Fn() -> bool,
) -> Result<(String, String), String> {
    if stale() {
        return Err("已取消".into());
    }
    if choice.ocr != OcrMode::Vision || !choice.supports_image(base) {
        return Err("该模型不支持图片，请更换模型或使用本机识别。".into());
    }
    if stale() {
        return Err("已取消".into());
    }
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
    if stale() {
        return Err("已取消".into());
    }
    let secret = key(&choice.provider).ok_or(KEY_ERROR)?;
    let prefs = crate::locale::prefs();
    let mut request = json!({"task":"vision","imageBytes":bytes.len(),"provider":choice.provider,"model":choice.model,"key":secret});
    if let Some(lang) = prefs.target {
        request["target"] = json!(lang.prompt());
    } else {
        request["auto"] = json!(prefs.display().prompt());
    }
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
/// Verify the packaged runtime and pipe without loading user settings or contacting a service.
#[cfg(windows)]
pub fn check_runtime(base: &Path) -> bool {
    invoke(
        &base.join("kernel"),
        json!({"task":"health"}),
        Vec::new(),
        || false,
    )
    .is_ok_and(|reply| reply == "ready")
}

fn invoke(
    folder: &Path,
    request: Value,
    bytes: Vec<u8>,
    stale: impl Fn() -> bool,
) -> Result<String, String> {
    let mut command = Command::new(folder.join(format!("node{}", std::env::consts::EXE_SUFFIX)));
    command
        .arg("--no-addons")
        .arg(folder.join("pi.cjs"))
        .current_dir(folder)
        .env_remove("NODE_OPTIONS")
        .env_remove("NODE_PATH")
        .env_remove("NODE_TLS_REJECT_UNAUTHORIZED");
    if stale() {
        return Err("已取消".into());
    }
    let plugin = request["task"] == "plugin";
    let header = serde_json::to_vec(&request).map_err(|_| KERNEL_ERROR)?;
    drop(request);
    // Pi itself allows 28 seconds for the provider. Account for startup and pipe I/O.
    let deadline = Instant::now() + Duration::from_secs(31);
    let answer =
        run_pi(&mut command, header, bytes, deadline, &stale).map_err(|e| match e.kind() {
            ErrorKind::TimedOut if plugin => "插件请求超时，请重试。",
            ErrorKind::TimedOut => "翻译请求超时，请重试。",
            ErrorKind::Interrupted => "已取消",
            _ => KERNEL_ERROR,
        })?;
    response(&answer, plugin)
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
    fn superseded_request_never_starts_pi() {
        let choice = Choice {
            provider: "deepseek".into(),
            model: "test".into(),
            ocr: OcrMode::Vision,
        };
        let missing = Path::new("nonexistent-mock-kernel");
        assert_eq!(
            translate(missing, &choice, "dummy".into(), "sample", false, || true),
            Err("已取消".into())
        );
        assert_eq!(
            vision(
                missing,
                &choice,
                &crate::ocr::Crop {
                    width: 1,
                    height: 1,
                    pixels: vec![0; 4]
                },
                |_| panic!("unexpected credential access"),
                || true,
            ),
            Err("已取消".into())
        );
        assert_eq!(
            invoke(missing, json!({}), Vec::new(), || true),
            Err("已取消".into())
        );
    }

    #[test]
    fn plugin_validates_input_before_starting_pi() {
        let dir = std::env::current_exe()
            .unwrap()
            .with_file_name(format!("snapling-plugin-check-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let kernel = dir.join("kernel");
        fs::create_dir(&kernel).unwrap();
        let catalog = kernel.join("models.json");
        fs::write(&catalog, br#"{"deepseek":["demo"],"unknown":["demo"]}"#).unwrap();
        let run =
            |provider: &str, model: &str, key: &str, instruction: &str, text: &str, cancel| {
                let choice = Choice {
                    provider: provider.into(),
                    model: model.into(),
                    ocr: OcrMode::Vision,
                };
                plugin(&dir, &choice, key.into(), instruction, text, || cancel).unwrap_err()
            };
        let cancelled = run("deepseek", "demo", "dummy", "重写", "文本", true);
        assert_eq!(cancelled, "已取消");
        for (provider, model) in [
            ("unknown", "demo"),
            ("deepseek", "missing"),
            ("offline", "demo"),
        ] {
            assert!(run(provider, model, "dummy", "重写", "文本", false).contains("在线模型"));
        }
        for (instruction, text) in [
            (" ", "内容"),
            ("重写", ""),
            ("重写\0", "内容"),
            ("重写", "内容\u{202e}"),
            (&"啊".repeat(2049), "内容"),
            ("重写", &"字".repeat(4097)),
        ] {
            assert!(run("deepseek", "demo", "dummy", instruction, text, false).contains("指令"));
        }
        assert_eq!(
            run("deepseek", "demo", "x\n", "重写", "内容", false),
            KEY_ERROR
        );
        assert!(plugin_text("a\tb\r\nc", 6));
        assert!(plugin_text(&"🌍".repeat(4096), 4096));
        fs::remove_file(catalog).unwrap();
        fs::remove_dir(kernel).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn plugin_rejects_unsafe_output_and_redacts_errors() {
        for text in [
            "abc\0def".to_owned(),
            "x\u{2069}".to_owned(),
            "x".repeat(16385),
        ] {
            let line = json!({"result":text}).to_string();
            assert!(response(&line, true).is_err());
        }
        assert_eq!(
            response(r#"{"result":"第一行\n第二行"}"#, true).unwrap(),
            "第一行\n第二行"
        );
        let err = response(r#"{"error":"private","detail":"secret"}"#, true).unwrap_err();
        assert!(!err.contains("private") && !err.contains("secret"));
    }

    #[test]
    fn retired_provider_does_not_promote_a_remembered_online_model() {
        let path = std::env::current_exe()
            .unwrap()
            .with_file_name(format!("snapling-legacy-{}.json", std::process::id()));
        let document = br#"{"provider":"offline","model":"OPUS-MT","ocr":"vision","lastModels":{"deepseek":"my-choice","offline":"OPUS-MT"}}"#;
        fs::write(&path, document).unwrap();
        assert!(Choice::read(&path).is_none());
        assert_eq!(
            Choice::preferences(&path),
            BTreeMap::from([("deepseek".into(), "my-choice".into())])
        );
        assert_eq!(fs::read(&path).unwrap(), document);
        let old = Choice {
            provider: "offline".into(),
            model: "OPUS-MT".into(),
            ocr: OcrMode::Vision,
        };
        assert!(old.save(&path).is_err());
        assert_eq!(
            translate(
                Path::new("."),
                &old,
                "dummy".into(),
                "sample",
                false,
                || false
            )
            .unwrap_err(),
            SETUP_ERROR
        );
        assert!(Choice::parse(br#"{"provider":"deepseek","model":"  "}"#).is_none());
        assert!(Choice::parse(br#"{"lastModels":{"deepseek":"my-choice"}}"#).is_none());
        fs::remove_file(&path).unwrap();
        assert!(Choice::read(&path).is_none());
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
    }

    #[test]
    fn existing_config_and_errors() {
        let old = Choice::parse(br#"{"provider":"deepseek","model":"demo"}"#).unwrap();
        assert_eq!(old.ocr, OcrMode::Auto);
        assert!(parse_vision("not JSON").is_err());
        assert_eq!(
            parse_vision(r#"{"source":"File","translation":"文件"}"#).unwrap(),
            ("File".into(), "文件".into())
        );
        assert!(Choice::parse(br#"{"provider":"other","model":"fake"}"#).is_none());
        assert_eq!(response(r#"{"result":"译文"}"#, false).unwrap(), "译文");
        assert!(
            !response(r#"{"error":"401","detail":"private"}"#, false)
                .unwrap_err()
                .contains("private")
        );
    }
}
