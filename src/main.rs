#![cfg_attr(windows, windows_subsystem = "windows")]
mod assistant;
#[cfg(windows)]
#[path = "platform/windows/mod.rs"]
mod platform;

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[path = "platform/unix/mod.rs"]
mod platform;

fn main() {
    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    platform::main();
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    eprintln!("当前平台没有可用的桌面入口。");
}
