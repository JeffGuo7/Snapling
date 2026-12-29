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
    if wayland()
        && std::path::Path::new("/usr/bin/slurp").exists()
        && std::path::Path::new("/usr/bin/grim").exists()
    {
        let region = Command::new("/usr/bin/slurp")
            .output()
            .map_err(|_| ocr::FAILED)?;
        if !region.status.success() {
            return Ok(None);
        }
        return capture_file(
            "/usr/bin/grim",
            &["-g", String::from_utf8_lossy(&region.stdout).trim()],
        );
    }
    if std::path::Path::new("/usr/bin/spectacle").exists()
        && (std::env::var_os("KDE_FULL_SESSION").is_some()
            || !std::path::Path::new("/usr/bin/gnome-screenshot").exists())
    {
        return capture_file("/usr/bin/spectacle", &["-b", "-r", "-n", "-o"]);
    }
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
    if let Ok(data) = dialog_bridge(
        serde_json::json!({"title":title,"choices":names,"cancel":t("取消"),"ok":t("确定")}),
    ) {
        return serde_json::from_slice::<Option<usize>>(&data)
            .map(|index| index.filter(|&i| i < names.len()))
            .map_err(|_| NO_UI.into());
    }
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

fn wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
}
pub(super) fn layout(image: &GrayImage) -> Result<ocr::Layout> {
    let result = Tesseract::find()
        .ok_or("请安装 Tesseract 和所选语言的识别数据。")?
        .layout(image)?;
    if result.text.is_empty() {
        return Err(ocr::EMPTY.into());
    }
    Ok(result)
}
pub(super) fn view() -> Result<Command> {
    let mut cmd = Command::new("/usr/bin/python3");
    cmd.args(["-I", "-c", include_str!("gtk.py")]);
    Ok(cmd)
}
pub(super) fn folder() -> Result<Option<PathBuf>> {
    let result = dialog_bridge(
        serde_json::json!({"folder":true,"save":"","many":false,"title":t("选择文件夹")}),
    )?;
    let mut paths: Vec<PathBuf> = serde_json::from_slice(&result).map_err(|_| NO_UI)?;
    Ok(paths.pop())
}
pub(super) fn files(save: &str, many: bool) -> Result<Vec<PathBuf>> {
    let result = dialog_bridge(serde_json::json!({"save":save,"many":many,"title":t("轻划")}))?;
    serde_json::from_slice(&result).map_err(|_| NO_UI.into())
}
pub(super) fn confirm(message: &str, action: &str) -> Result<bool> {
    let result = dialog_bridge(
        serde_json::json!({"title":t("轻划"),"message":message,"action":action,"cancel":t("取消")}),
    )?;
    serde_json::from_slice(&result).map_err(|_| NO_UI.into())
}
fn dialog_bridge(req: serde_json::Value) -> Result<Vec<u8>> {
    let mut child = Command::new("/usr/bin/python3")
        .args(["-I", "-c", include_str!("dialog.py")])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| NO_UI)?;
    let written = child
        .stdin
        .take()
        .unwrap()
        .write_all(req.to_string().as_bytes());
    let result = child.wait_with_output().map_err(|_| NO_UI)?;
    if !result.status.success() || written.is_err() {
        return Err(NO_UI.into());
    }
    Ok(result.stdout)
}
pub(super) fn clear_key(id: &str) -> Result<()> {
    if Command::new("/usr/bin/secret-tool")
        .args(["clear", "application", "Snapling", "provider", id])
        .status()
        .is_ok_and(|s| s.success())
    {
        Ok(())
    } else {
        Err("无法保存到系统密钥环。".into())
    }
}
pub(super) fn selection() -> Option<String> {
    let mut cmd = Command::new("/usr/bin/timeout");
    cmd.arg("0.6");
    if wayland() {
        cmd.args([
            "/usr/bin/wl-paste",
            "--primary",
            "--no-newline",
            "--type",
            "text",
        ]);
    } else {
        cmd.args([
            "/usr/bin/xclip",
            "-selection",
            "primary",
            "-o",
            "-t",
            "UTF8_STRING",
        ]);
    }
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut s = String::new();
    let ok = child
        .stdout
        .take()?
        .take(16385)
        .read_to_string(&mut s)
        .is_ok();
    (child.wait().ok()?.success() && ok && s.len() <= 16384).then_some(s)
}
pub(super) fn copy(bytes: &[u8], png: bool) -> Result<()> {
    let typ = if png {
        "image/png"
    } else {
        "text/plain;charset=utf-8"
    };
    let mut cmd = if wayland() {
        Command::new("/usr/bin/wl-copy")
    } else {
        Command::new("/usr/bin/xclip")
    };
    if wayland() {
        cmd.args(["--type", typ]);
    } else {
        cmd.args([
            "-selection",
            "clipboard",
            "-t",
            if png { typ } else { "UTF8_STRING" },
        ]);
    }
    let err = "无法写入剪贴板";
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .map_err(|_| err)?;
    let ok = child.stdin.take().unwrap().write_all(bytes).is_ok();
    if child.wait().is_ok_and(|s| s.success()) && ok {
        Ok(())
    } else {
        Err(err.into())
    }
}
pub(super) fn watch() -> Result<()> {
    if wayland() {
        return Err("请在系统快捷键中绑定 snapling --selection。".into());
    }
    let status = Command::new("/usr/bin/python3")
        .args(["-I", "-c", include_str!("watch.py")])
        .arg(std::env::current_exe().map_err(|e| e.to_string())?)
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("无法启用快捷键".into())
    }
}
