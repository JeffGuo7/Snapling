//! Private in-process WebView IPC. No loopback port, browser tab, external
//! navigation, remote scripts, or untrusted executable paths.
mod examples;
#[cfg(windows)]
pub(crate) mod excel;
mod host;
mod mcp_client;
mod pi;
mod sources;
mod speech;

use host::{Host, Job, TITLE};
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    platform::run_return::EventLoopExtRunReturn,
    window::{Icon, WindowBuilder},
};
use wry::{WebView, WebViewBuilder};

enum Ui {
    Message(u64, String),
    File(u64, PathBuf),
    Out(Value),
    Reply {
        body: Value,
        dirty: bool,
        revision: u64,
        language: usize,
    },
    Event(&'static str),
    Heard(snapling_assistant::Result<String>),
}

fn page() -> String {
    include_str!("../../ui/index.html")
        .replace("/*STYLE*/", include_str!("../../ui/interface.css"))
        .replace("<!--BRAND-->", include_str!("../../../assets/swift.svg"))
        .replace("/*LOCALES*/", include_str!("../../ui/locales.js"))
        .replace("/*ICONS*/", include_str!("../../ui/icons.js"))
        .replace("/*ANSWERS*/", include_str!("../../ui/answers.js"))
        .replace("/*APP*/", include_str!("../../ui/app.js"))
}
fn icon() -> Option<Icon> {
    let mut image = png::Decoder::new(std::io::Cursor::new(include_bytes!(
        "../../../assets/swift.png"
    )))
    .read_info()
    .ok()?;
    let mut raw = vec![0; image.output_buffer_size()?];
    let f = image.next_frame(&mut raw).ok()?;
    Icon::from_rgba(raw, f.width, f.height).ok()
}

fn emit(view: &WebView, v: Value) {
    // JSON.parse avoids object-literal handling of __proto__. The workbook
    // and model output are always passed as strings/data, never source code.
    if let Ok(s) = serde_json::to_string(&v.to_string()) {
        let _ = view.evaluate_script(&format!("window.receive?.(JSON.parse({s}))"));
    }
}

struct ActiveSpeech {
    signal: speech::Control,
    capture: thread::Thread,
}

struct Dispatcher {
    send: mpsc::SyncSender<Job>,
    stop: Arc<AtomicBool>,
    busy: bool,
    speech: Option<ActiveSpeech>,
}
impl Dispatcher {
    fn start(mut app: Host, proxy: EventLoopProxy<Ui>) -> Self {
        let (send, rx) = mpsc::sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        thread::spawn(move || {
            while let Ok(job) = rx.recv() {
                let body = app.dispatch(job, || cancel.load(Ordering::Acquire));
                if proxy
                    .send_event(Ui::Reply {
                        body,
                        dirty: app.session.unsaved(),
                        revision: app.session.revision,
                        language: app.session.language,
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        Self {
            send,
            stop,
            busy: false,
            speech: None,
        }
    }
    fn post(&mut self, view: &WebView, job: Job) {
        if self.busy || self.speech.is_some() {
            emit(view, json!({"type":"notice","error":"busy"}));
            return;
        }
        self.stop.store(false, Ordering::Release);
        self.busy = self.send.try_send(job).is_ok();
        if !self.busy {
            emit(view, json!({"type":"reply","error":"invalid"}))
        }
    }
    fn listen(&mut self, proxy: EventLoopProxy<Ui>, model: String) {
        if self.busy || self.speech.is_some() {
            let _ = proxy.send_event(Ui::Event("busy"));
            return;
        }
        let signal = Arc::new(AtomicU8::new(speech::RECORDING));
        let receiver = signal.clone();
        let handle = thread::spawn(move || {
            let result = speech::listen(&receiver, &model, |v| {
                let _ = proxy.send_event(Ui::Out(v));
            });
            let _ = proxy.send_event(Ui::Heard(result));
        });
        self.speech = Some(ActiveSpeech {
            signal,
            capture: handle.thread().clone(),
        });
    }
    fn cancel(&self) {
        self.stop.store(true, Ordering::Release);
        if let Some(voice) = &self.speech {
            voice.signal.store(speech::CANCEL, Ordering::Release);
            voice.capture.unpark();
        }
    }
}
impl Drop for Dispatcher {
    fn drop(&mut self) {
        self.cancel()
    }
}

// Drop the WebView before its context. A parked window keeps the document
// on the Rust worker and only a small input/cursor snapshot on the UI thread.
struct Surface {
    view: WebView,
    _context: wry::WebContext,
}

// WebView2 may keep writing crash/cache metadata after the visible window
// closes. Retain only a wait handle to this one profile's browser. It keeps
// neither the process nor the WebView alive when the view is parked.
#[cfg(windows)]
fn browser_process(view: &WebView) -> Option<std::os::windows::io::OwnedHandle> {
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

fn build_surface(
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

const LOAD_LIMIT: Duration = Duration::from_secs(12);
fn idle_delay() -> Duration {
    #[cfg(debug_assertions)]
    if std::env::var_os("SNAPLING_QA_EARLY_PARK").is_some() {
        return Duration::from_millis(420);
    }
    Duration::from_secs(45)
}

fn failed_restore(window: &tao::window::Window, lang: usize) {
    // Never discard the Rust session on a temporary WebView startup error.
    window.set_minimized(true);
    let retry = [
        "窗口暂时无法恢复。草稿仍保留在内存中，请从任务栏重新打开窗口。",
        "The view could not reload. The draft is still in memory. Restore this window to try again.",
        "画面を復元できませんでした。下書きはメモリ内に残っています。タスクバーからもう一度開いてください。",
        "화면을 다시 열 수 없습니다. 초안은 메모리에 남아 있습니다. 작업 표시줄에서 다시 열어 주세요.",
    ];
    rfd::MessageDialog::new()
        .set_title(TITLE[lang])
        .set_description(retry[lang])
        .show();
}

pub fn run() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut event_loop = EventLoopBuilder::<Ui>::with_user_event().build();
    let app = Host::new();
    let mut language = app.session.language;
    let html = page();
    #[cfg(debug_assertions)]
    let probe = app.demo
        && app.initial.is_none()
        && app.draft.is_empty()
        && std::env::var_os("SNAPLING_QA_PROBE").as_deref() == Some(std::ffi::OsStr::new("1"));
    #[cfg(debug_assertions)]
    let mut probe_passed = false;
    #[cfg(debug_assertions)]
    let html = if probe {
        html.replace(
            "</body>",
            concat!(
                "<script nonce=\"snapling\">\n",
                include_str!("../../qa/probe.js"),
                "\n</script></body>"
            ),
        )
    } else {
        html
    };
    let bounds = event_loop
        .primary_monitor()
        .map(|m| m.size().to_logical::<f64>(m.scale_factor()))
        .unwrap_or(LogicalSize::new(1280., 850.));
    let size = LogicalSize::new(
        (bounds.width - 56.).clamp(432., 884.),
        (bounds.height - 108.).clamp(448., 676.),
    );
    let window = WindowBuilder::new()
        .with_title(TITLE[language])
        .with_inner_size(size)
        .with_min_inner_size(LogicalSize::new(405., 432.))
        .with_window_icon(icon())
        .with_visible(false)
        .build(&event_loop)?;
    let proxy = event_loop.create_proxy();
    let mut dispatcher = Dispatcher::start(app, proxy.clone());
    let profile = tempfile::Builder::new()
        .prefix("Snapling-View-")
        .tempdir()?;
    let mut epoch = 0;
    let mut surface = Some(build_surface(
        &window,
        profile.path(),
        &proxy,
        &html,
        epoch,
    )?);
    #[cfg(windows)]
    let mut browser = surface.as_ref().and_then(|s| browser_process(&s.view));
    let mut checkpoint = None;
    let mut revision = 0;
    let (mut ready, mut dirty, mut pinned) = (false, false, false);
    let mut editing = false;
    let mut modal = false;
    let mut load_by = Instant::now() + LOAD_LIMIT;
    let mut park_at = None;
    event_loop.run_return(|event, _, flow| {
        *flow = ControlFlow::Wait;
        if matches!(
            event,
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            }
        ) {
            if dispatcher.busy {
                dispatcher.cancel();
                if let Some(s) = &surface {
                    emit(&s.view, json!({"type":"notice","error":"busy"}));
                }
            } else if (!dirty && !editing) || host::confirm(language, host::DISCARD[language]) {
                dispatcher.cancel();
                *flow = ControlFlow::Exit;
                // On Windows Tao finishes the event batch on WM_PAINT.
                // A nested native discard dialog can consume that paint.
                // Schedule another after the modal loop returns so exit
                // never depends on the next mouse move or window resize.
                #[cfg(windows)]
                window.request_redraw();
            }
            return;
        }
        let Some(content) = &surface else {
            // Rebuild only after a real restore, never on idle polling or a
            // queued focus event from the previous browser generation.
            let restored = matches!(
                event,
                Event::WindowEvent { event:WindowEvent::Resized(d), .. }
                if d.width > 0 && d.height > 0
            );
            if restored && !window.is_minimized() {
                epoch += 1;
                match build_surface(&window, profile.path(), &proxy, &html, epoch) {
                    Ok(s) => {
                        #[cfg(windows)]
                        {
                            browser = browser_process(&s.view);
                        }
                        surface = Some(s);
                        ready = false;
                        load_by = Instant::now() + LOAD_LIMIT;
                        *flow = ControlFlow::WaitUntil(load_by);
                    }
                    Err(_) => failed_restore(&window, language),
                }
            }
            return;
        };
        let view = &content.view;
        if !ready {
            if Instant::now() >= load_by {
                if checkpoint.is_some() {
                    surface = None;
                    failed_restore(&window, language);
                } else {
                    *flow = ControlFlow::Exit;
                }
                return;
            }
            *flow = ControlFlow::WaitUntil(load_by);
        }
        let idle = !dispatcher.busy && dispatcher.speech.is_none() && !modal && !editing;
        if cfg!(windows) && ready {
            if let Event::WindowEvent {
                event: WindowEvent::Resized(d),
                ..
            } = &event
            {
                park_at = if d.width == 0 && d.height == 0 || window.is_minimized() {
                    Some(Instant::now() + idle_delay())
                } else {
                    None
                };
            }
            if let Some(at) = park_at {
                if Instant::now() < at {
                    *flow = ControlFlow::WaitUntil(at);
                } else {
                    park_at = None;
                    if window.is_minimized() && idle {
                        emit(view, json!({"type":"checkpoint"}));
                    }
                }
            }
        }
        match event {
            Event::UserEvent(Ui::Message(source, raw)) if source == epoch => {
                let Ok(value) = serde_json::from_str::<Value>(&raw) else {
                    return;
                };
                let kind = value["kind"].as_str().unwrap_or("");
                match kind {
                    #[cfg(debug_assertions)]
                    "qaPass" | "qaFail" if probe => {
                        probe_passed = kind == "qaPass"
                            && !dirty
                            && value["lang"].as_u64() == Some(language as u64);
                        if !probe_passed {
                            eprintln!("Native probe failed at {:?}", value["phase"]);
                        }
                        *flow = ControlFlow::Exit;
                    }
                    "checkpoint" => {
                        // Both sides must agree on the revision. No disk writes,
                        // active recordings or incomplete inline edits can be parked.
                        if cfg!(windows)
                            && ready
                            && idle
                            && checkpoint.is_none()
                            && window.is_minimized()
                            && raw.len() <= 65536
                            && value["snapshot"]["revision"].as_u64() == Some(revision)
                        {
                            checkpoint = Some(value["snapshot"].clone());
                            surface = None;
                            park_at = None;
                            *flow = ControlFlow::Wait;
                        }
                    }
                    "init" if !ready => {
                        ready = true;
                        *flow = ControlFlow::Wait;
                        if cfg!(debug_assertions)
                            && std::env::var_os("SNAPLING_QA_OFFSCREEN").is_some()
                        {
                            window.set_outer_position(tao::dpi::PhysicalPosition::new(
                                -12000, -12000,
                            ));
                        }
                        if let Some(saved) = checkpoint.take() {
                            dispatcher.post(view, Job::Resume(saved));
                            emit(view, json!({"type":"pin","on":pinned}));
                        } else {
                            window.set_visible(true);
                            window.set_focus();
                            dispatcher.post(view, Job::Input(value));
                        }
                        let _ = view.focus();
                    }
                    "init" => (),
                    "active" => {
                        // Only advise the OS on inactive views. Never suspend
                        // a pending save or record session on a focus change.
                        #[cfg(windows)]
                        {
                            use wry::{MemoryUsageLevel, WebViewExtWindows};
                            let level = if value["focused"].as_bool() == Some(false) {
                                MemoryUsageLevel::Low
                            } else {
                                MemoryUsageLevel::Normal
                            };
                            let _ = view.set_memory_usage_level(level);
                        }
                    }
                    "modal" => modal = value["open"].as_bool().unwrap_or(false),
                    "editing" => editing = value["dirty"].as_bool().unwrap_or(false),
                    "cancel" => dispatcher.cancel(),
                    "pin" => {
                        pinned = !pinned;
                        window.set_always_on_top(pinned);
                        emit(view, json!({"type":"pin","on":pinned}))
                    }
                    "listen" => dispatcher.listen(
                        proxy.clone(),
                        value["model"].as_str().unwrap_or("multi").to_owned(),
                    ),
                    "finish" => {
                        if let Some(active) = &dispatcher.speech {
                            let _ = active.signal.compare_exchange(
                                speech::RECORDING,
                                speech::FINISH,
                                Ordering::AcqRel,
                                Ordering::Relaxed,
                            );
                            active.capture.unpark();
                        }
                    }
                    _ => dispatcher.post(view, Job::Input(value)),
                }
            }
            Event::UserEvent(Ui::File(source, _)) if source == epoch && modal => {
                emit(view, json!({"type":"notice","error":"busy"}))
            }
            Event::UserEvent(Ui::File(source, _)) if source == epoch && editing => {
                emit(view, json!({"type":"notice","error":"editFirst"}))
            }
            Event::UserEvent(Ui::File(source, path)) if source == epoch => {
                if !dispatcher.busy && dispatcher.speech.is_none() {
                    emit(view, json!({"type":"dropping"}))
                }
                dispatcher.post(view, Job::File(path));
            }
            Event::UserEvent(Ui::Reply {
                body,
                dirty: changed,
                revision: current,
                language: l,
            }) => {
                dispatcher.busy = false;
                dirty = changed;
                revision = current;
                if language != l {
                    language = l;
                    window.set_title(TITLE[language])
                }
                emit(view, body)
            }
            Event::UserEvent(Ui::Heard(result)) => {
                let cancelled = dispatcher
                    .speech
                    .take()
                    .is_some_and(|s| s.signal.load(Ordering::Acquire) == speech::CANCEL);
                let value = match result {
                    _ if cancelled => json!({"type":"voice","error":"cancelled"}),
                    Ok(text) => json!({"type":"voice","text":text}),
                    Err(code) => json!({"type":"voice","error":code}),
                };
                emit(view, value)
            }
            Event::UserEvent(Ui::Out(v)) => emit(view, v),
            Event::UserEvent(Ui::Event("drag")) => emit(view, json!({"type":"drag","over":true})),
            Event::UserEvent(Ui::Event("leave")) => emit(view, json!({"type":"drag","over":false})),
            Event::UserEvent(Ui::Event(code)) => emit(view, json!({"type":"notice","error":code})),
            _ => (),
        }
    });
    window.set_visible(false);
    drop(surface);
    drop(window);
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
        thread::sleep(std::time::Duration::from_millis(50));
    }
    drop(profile);
    #[cfg(debug_assertions)]
    if probe {
        // Dedicated success sentinel: a normal close or missing probe must fail CI.
        std::process::exit(if probe_passed { 73 } else { 1 });
    }
    if !ready {
        return Err("WebView initialization timed out".into());
    }
    Ok(())
}
