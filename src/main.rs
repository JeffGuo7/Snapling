#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
#[path = "platform/windows/mod.rs"]
mod platform;

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[path = "platform/unix/mod.rs"]
mod platform;

fn main() {
    if std::env::args_os().nth(1).is_some_and(|a| a == "--model") {
        if snapling::translation::model_process().is_err() {
            std::process::exit(1);
        }
        return;
    }
    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    platform::main();
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    eprintln!("当前平台没有可用的桌面入口。");
}
