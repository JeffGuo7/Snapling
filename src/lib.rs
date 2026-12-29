//! Platform-independent translation and tool selection.
pub mod about;
pub mod companion;
pub mod engine;
pub mod inventory;
pub mod locale;
pub mod ocr;
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
pub mod ops;
pub mod plugins;
pub mod provider;
pub mod tesseract;
pub mod tools;
pub mod translation;

fn quiet(command: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
}
