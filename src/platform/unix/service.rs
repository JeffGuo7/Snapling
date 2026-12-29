//! Optional per-user shortcut process. No web view or model is kept resident.
use super::*;
use std::{
    fs,
    io::Write,
    os::unix::{
        fs::DirBuilderExt,
        net::{UnixListener, UnixStream},
    },
};

fn socket() -> Result<PathBuf> {
    Ok(config()?.with_file_name("shortcuts.sock"))
}
pub fn active() -> bool {
    socket().is_ok_and(|p| UnixStream::connect(p).is_ok())
}
pub fn serve() -> Result<()> {
    let path = socket()?;
    fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(path.parent().unwrap())
        .map_err(|e| e.to_string())?;
    let file = fs::File::create(path.with_extension("lock")).map_err(|e| e.to_string())?;
    if file.try_lock().is_err() {
        return Ok(());
    }
    let _ = fs::remove_file(&path);
    let listener = UnixListener::bind(&path).map_err(|e| e.to_string())?;
    std::thread::spawn(move || {
        for mut conn in listener.incoming().flatten() {
            let _ = conn.set_read_timeout(Some(std::time::Duration::from_secs(1)));
            let mut data = [0; 4];
            if conn.read_exact(&mut data).is_ok() && &data == b"stop" {
                let _ = fs::remove_file(&path);
                std::process::exit(0);
            }
        }
    });
    native::watch()
}
pub fn toggle() -> Result<()> {
    use std::process::Stdio;
    if let Ok(mut c) = UnixStream::connect(socket()?) {
        c.write_all(b"stop").map_err(|e| e.to_string())?;
        let _ = c.set_read_timeout(Some(std::time::Duration::from_secs(1)));
        let _ = c.read(&mut [0]);
        return Ok(());
    }
    check_session()?;
    let mut child = Command::new(std::env::current_exe().map_err(|e| e.to_string())?)
        .arg("--background")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(40));
        if child.try_wait().ok().flatten().is_some() {
            break;
        }
        if active() {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            return Ok(());
        }
    }
    Err("无法启用快捷键".into())
}
fn check_session() -> Result<()> {
    #[cfg(target_os = "linux")]
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return Err("请在系统快捷键中绑定 snapling --selection。".into());
    }
    Ok(())
}
fn autostart() -> Result<PathBuf> {
    #[cfg(target_os = "macos")]
    let path = PathBuf::from(std::env::var_os("HOME").ok_or("未找到用户目录")?)
        .join("Library/LaunchAgents/net.snapling.shortcuts.plist");
    #[cfg(target_os = "linux")]
    let path = config()?
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("autostart/net.snapling.shortcuts.desktop");
    Ok(path)
}
pub fn enabled() -> bool {
    autostart().is_ok_and(|p| p.is_file())
}
fn entry(exe: &str) -> Result<String> {
    if exe.chars().any(char::is_control) {
        return Err("未找到程序目录".into());
    }
    #[cfg(target_os = "macos")]
    let data = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>Label</key><string>net.snapling.shortcuts</string>
<key>ProgramArguments</key><array><string>{}</string><string>--background</string></array>
<key>RunAtLoad</key><true/></dict></plist>"#,
        exe.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    );
    #[cfg(target_os = "linux")]
    let data = format!(
        "[Desktop Entry]\nType=Application\nName=Snapling\nExec=\"{}\" --background\nTerminal=false\n",
        exe.replace('\\', r"\\\\").replace('%', "%%")
    );
    #[cfg(target_os = "linux")]
    if exe.contains(['\x60', '$', '"']) {
        return Err("未找到程序目录".into());
    }
    Ok(data)
}
pub fn toggle_startup() -> Result<()> {
    let path = autostart()?;
    if enabled() {
        return fs::remove_file(path).map_err(|e| e.to_string());
    }
    check_session()?;
    let exe = std::env::var_os("APPIMAGE")
        .filter(|_| cfg!(target_os = "linux"))
        .map(PathBuf::from)
        .unwrap_or(std::env::current_exe().map_err(|e| e.to_string())?);
    let data = entry(exe.to_str().ok_or("未找到程序目录")?)?;
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    snapling::ops::save(&path, data.as_bytes())?;
    Ok(())
}
