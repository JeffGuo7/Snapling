//! Shared, private WebView. No remote navigation, network bridge or persistent storage.
use super::Ui;
use serde_json::{Value, json};
use tao::{event_loop::EventLoopProxy, window::Icon};
use wry::{WebView, WebViewBuilder};

pub(super) fn icon() -> Option<Icon> {
    let mut image = png::Decoder::new(std::io::Cursor::new(include_bytes!(
        "../../../assets/swift.png"
    )))
    .read_info()
    .ok()?;
    let mut raw = vec![0; image.output_buffer_size()?];
    let f = image.next_frame(&mut raw).ok()?;
    Icon::from_rgba(raw, f.width, f.height).ok()
}

pub(super) fn emit(view: &WebView, v: Value) {
    // JSON.parse avoids object-literal handling of __proto__. The workbook
    // and model output are always passed as strings/data, never source code.
    if let Ok(s) = serde_json::to_string(&v.to_string()) {
        let _ = view.evaluate_script(&format!("window.receive?.(JSON.parse({s}))"));
    }
}

// Drop the WebView before its context. A parked window keeps the document
// on the Rust worker and only a small input/cursor snapshot on the UI thread.
pub(super) struct Surface {
    pub(super) view: WebView,
    _context: wry::WebContext,
}

// WebView2 may keep writing crash/cache metadata after the visible window
// closes. Retain only a wait handle to this one profile's browser. It keeps
// neither the process nor the WebView alive when the view is parked.
#[cfg(windows)]
pub(super) fn browser_process(view: &WebView) -> Option<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};
    use wry::WebViewExtWindows;
    let mut pid = 0;
    // SAFETY: on the WebView UI thread with a live view and writable out value.
    unsafe { view.webview().BrowserProcessId(&mut pid) }.ok()?;
    if pid == 0 {
        return None;
    }
    // SAFETY: request only the right to wait, with no handle inheritance.
    // A successful OpenProcess handle is non-null and owned exactly once.
    let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    (!handle.is_null()).then(|| unsafe { OwnedHandle::from_raw_handle(handle) })
}

pub(super) fn build_surface(
    window: &tao::window::Window,
    profile: &std::path::Path,
    proxy: &EventLoopProxy<Ui>,
    html: &str,
    epoch: u64,
) -> std::result::Result<Surface, Box<dyn std::error::Error>> {
    let ipc = proxy.clone();
    let drag = proxy.clone();
    let mut context = wry::WebContext::new(Some(profile.to_path_buf()));
    let first = std::cell::Cell::new(true);
    let builder = WebViewBuilder::new_with_web_context(&mut context)
        .with_html(html)
        .with_focused(true)
        .with_incognito(true)
        .with_background_color((251, 253, 251, 255))
        .with_devtools(cfg!(debug_assertions))
        .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
        .with_navigation_handler(move |u| {
            let local = u == "about:blank" || u.starts_with("data:text/html") || u.is_empty();
            local && first.replace(false)
        })
        .with_permission_handler(|_| wry::PermissionResponse::Deny)
        .with_ipc_handler(move |message| {
            let raw = message.into_body();
            if raw.len() <= 1_048_576 {
                let _ = ipc.send_event(Ui::Message(epoch, raw));
            } else {
                let _ = ipc.send_event(Ui::Out(json!({"type":"reply","error":"tooBig"})));
            }
        })
        .with_drag_drop_handler(move |ev| {
            use wry::DragDropEvent;
            match ev {
                DragDropEvent::Enter { .. } => {
                    let _ = drag.send_event(Ui::Event("drag"));
                }
                DragDropEvent::Leave => {
                    let _ = drag.send_event(Ui::Event("leave"));
                }
                DragDropEvent::Drop { mut paths, .. } => {
                    let _ = drag.send_event(Ui::Event("leave"));
                    if paths.len() == 1 {
                        let _ = drag.send_event(Ui::File(epoch, paths.remove(0)));
                    } else {
                        let _ = drag.send_event(Ui::Event("oneFile"));
                    }
                }
                _ => (),
            }
            true
        });
    #[cfg(windows)]
    let builder = {
        use wry::WebViewBuilderExtWindows;
        builder
            .with_default_context_menus(false)
            .with_browser_accelerator_keys(false)
    };
    #[cfg(any(windows, target_os = "macos"))]
    let view = builder.build(window)?;
    #[cfg(target_os = "linux")]
    let view = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(window.default_vbox().ok_or("gtk")?)?
    };
    Ok(Surface {
        view,
        _context: context,
    })
}

pub(super) fn cleanup(
    profile: tempfile::TempDir,
    #[cfg(windows)] browser: Option<std::os::windows::io::OwnedHandle>,
) {
    #[cfg(not(windows))]
    let _ = &profile;
    // The window is already hidden and all COM references have been released.
    // Delay only process teardown, not parking or restoring. A stuck browser
    // cannot keep the host alive indefinitely. Never terminate a browser.
    #[cfg(windows)]
    if let Some(handle) = browser {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::Threading::WaitForSingleObject;
        // SAFETY: the owned wait handle remains live for this bounded call.
        unsafe { WaitForSingleObject(handle.as_raw_handle(), 2500) };
    }
    // Retry only this private process-created profile if a handle is still in use.
    #[cfg(windows)]
    for _ in 0..15 {
        if std::fs::remove_dir_all(profile.path()).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}
