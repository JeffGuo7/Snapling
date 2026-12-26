use super::*;
use snapling::{
    ocr::{self, Recognizer},
    tesseract::Tesseract,
};
use std::{io::Write, process::Stdio};

pub(super) fn recognize(image: &GrayImage) -> Result<String> {
    let local = Tesseract::find().ok_or("请安装 Tesseract 和所选语言的识别数据。")?;
    let text = local.read(image)?;
    if text.is_empty() {
        return Err(ocr::EMPTY.into());
    }
    Ok(text)
}

pub(super) fn key(provider: &str) -> Option<String> {
    read_secret(
        "/usr/bin/secret-tool",
        &["lookup", "application", "Snapling", "provider", provider],
    )
}

pub(super) fn capture() -> Result<Option<Vec<u8>>> {
    capture_file("/usr/bin/gnome-screenshot", &["-a", "-f"])
}
const ZENITY: &str = "/usr/bin/zenity";
const NO_UI: &str = "图形窗口需要 Zenity。也可以使用 snapling --help 查看终端用法。";
fn dialog(args: &[&str]) -> Result<Option<String>> {
    let output = Command::new(ZENITY)
        .args([&format!("--title={}", t("轻划")), "--width=420"])
        .args(args)
        .output()
        .map_err(|_| NO_UI)?;
    if !output.status.success() {
        return Ok(None);
    }
    Ok(Some(
        String::from_utf8_lossy(&output.stdout)
            .trim_end()
            .to_owned(),
    ))
}
pub(super) fn choose(title: &str, names: &[&str]) -> Result<Option<usize>> {
    let column = format!("--column={title}");
    let mut args = vec!["--list", &column];
    args.extend_from_slice(names);
    let selected = dialog(&args)?;
    Ok(names.iter().position(|t| Some(*t) == selected.as_deref()))
}

pub(super) fn store_key(provider: &str) -> Result<bool> {
    let Some(key) = dialog(&[
        "--entry",
        "--hide-text",
        &format!("--text={}", t("输入 API 密钥，留空沿用已保存的密钥")),
    ])?
    else {
        return Ok(false);
    };
    if key.is_empty() {
        return Ok(true);
    }
    let mut process = Command::new("/usr/bin/secret-tool")
        .args([
            "store",
            &format!("--label={}", t("轻划")),
            "application",
            "Snapling",
            "provider",
            provider,
        ])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|_| "请安装 libsecret 工具并启用系统密钥环。")?;
    let sent = process.stdin.take().unwrap().write_all(key.as_bytes());
    if !process.wait().is_ok_and(|s| s.success()) || sent.is_err() {
        return Err("无法保存到系统密钥环。".into());
    }
    Ok(true)
}
pub(super) fn prompt(title: &str, hint: &str, action: &str) -> Result<Option<String>> {
    // Plugin labels are plain text. Keep them out of Zenity option names
    // and escape any Pango markup in this prompt.
    let text = format!("{title}\n{hint}")
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    dialog(&[
        "--entry",
        &format!("--text={text}"),
        &format!("--ok-label={action}"),
    ])
}
pub(super) fn plugin_file() -> Result<Option<PathBuf>> {
    Ok(dialog(&[
        "--file-selection",
        &format!("--file-filter={} | *.snapling", t("轻划插件")),
        &format!("--file-filter={} | *", t("所有文件")),
    ])?
    .map(PathBuf::from))
}
pub(super) fn show(text: &str) -> Result<()> {
    let mut child = Command::new(ZENITY)
        .args([
            "--text-info",
            &format!("--title={}", t("轻划")),
            "--width=490",
            "--height=240",
        ])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|_| NO_UI)?;
    let written = child.stdin.take().unwrap().write_all(text.as_bytes());
    child.wait().map_err(|e| e.to_string())?;
    written.map_err(|e| e.to_string())
}
