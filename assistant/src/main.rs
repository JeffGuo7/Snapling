#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(feature = "desktop")]
mod desktop;
fn main() {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--inspect-rows-v1")
    {
        if snapling_assistant::inspect::serve(std::io::stdin().lock(), std::io::stdout().lock())
            .is_err()
        {
            std::process::exit(2)
        }
        return;
    }
    #[cfg(all(feature = "desktop", windows))]
    if desktop::excel::probe_mode() {
        return;
    }
    if std::env::args_os().nth(1).is_some_and(|s| s == "--mcp") {
        let _ = snapling_assistant::mcp::serve(std::io::stdin().lock(), std::io::stdout().lock());
        return;
    }
    #[cfg(feature = "desktop")]
    if let Err(err) = desktop::run() {
        #[cfg(debug_assertions)]
        eprintln!("Assistant startup error: {err}");
        let _ = err;
        rfd::MessageDialog::new().set_title("Snapling").set_description("无法启动轻划助手，请检查系统 WebView 组件。\nCannot open Snapling Assistant. Check the system WebView runtime.").set_level(rfd::MessageLevel::Error).show();
    }
}
