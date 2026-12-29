//! Private in-process WebView IPC. No loopback port, browser tab, external
//! navigation, remote scripts, or untrusted executable paths.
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
    Message(String),
    File(PathBuf),
    Out(Value),
    Reply {
        body: Value,
        dirty: bool,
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

struct Dispatcher {
    send: mpsc::SyncSender<Job>,
    stop: Arc<AtomicBool>,
    busy: bool,
    speech: Option<speech::Control>,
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
    fn listen(&mut self, proxy: EventLoopProxy<Ui>) {
        if self.busy || self.speech.is_some() {
            let _ = proxy.send_event(Ui::Event("busy"));
            return;
        }
        let signal = Arc::new(AtomicU8::new(speech::RECORDING));
        self.speech = Some(signal.clone());
        thread::spawn(move || {
            let result = speech::listen(&signal, |v| {
                let _ = proxy.send_event(Ui::Out(v));
            });
            let _ = proxy.send_event(Ui::Heard(result));
        });
    }
    fn cancel(&self) {
        self.stop.store(true, Ordering::Release);
        if let Some(voice) = &self.speech {
            voice.store(speech::CANCEL, Ordering::Release)
        }
    }
}
impl Drop for Dispatcher {
    fn drop(&mut self) {
        self.cancel()
    }
}

/// A minimized top-level Win32 window does not hide Wry's child
/// controller. WebView2 only accepts suspension while that child is hidden.
/// Never block the event loop waiting for suspend to succeed.
#[cfg(windows)]
fn minimize(view: &WebView, hidden: bool) {
    use webview2_com::{
        Microsoft::Web::WebView2::Win32::ICoreWebView2_3, TrySuspendCompletedHandler,
    };
    use windows::core::Interface;
    use wry::{MemoryUsageLevel, WebViewExtWindows};
    let core = view.webview().cast::<ICoreWebView2_3>();
    if hidden {
        let _ = view.set_memory_usage_level(MemoryUsageLevel::Low);
        if view.set_visible(false).is_ok()
            && let Ok(core) = core
        {
            let complete = TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())));
            // SAFETY: COM calls run on the UI thread owning this controller.
            // The callback owns no window references and cannot outlive any borrows.
            let _ = unsafe { core.TrySuspend(&complete) };
        }
    } else {
        if let Ok(core) = core {
            // SAFETY: the original controller and apartment are still alive here.
            let _ = unsafe { core.Resume() };
        }
        // Visibility also auto-resumes if the asynchronous request raced a restore.
        let _ = view.set_visible(true);
        let _ = view.set_memory_usage_level(MemoryUsageLevel::Normal);
    }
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
    let ipc = proxy.clone();
    let drag = proxy.clone();
    let mut dispatcher = Dispatcher::start(app, proxy.clone());
    let profile = tempfile::Builder::new()
        .prefix("Snapling-View-")
        .tempdir()?;
    let mut context = wry::WebContext::new(Some(profile.path().to_path_buf()));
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
                let _ = ipc.send_event(Ui::Message(raw));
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
                        let _ = drag.send_event(Ui::File(paths.remove(0)));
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
    let view = builder.build(&window)?;
    #[cfg(target_os = "linux")]
    let view = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(window.default_vbox().ok_or("gtk")?)?
    };
    let (mut ready, mut dirty, mut pinned) = (false, false, false);
    #[cfg(windows)]
    let mut sleeping = false;
    let mut editing = false;
    let mut modal = false;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
    event_loop.run_return(|event, _, flow| {
        if !ready && std::time::Instant::now() >= deadline {
            *flow = ControlFlow::Exit;
            return;
        }
        *flow = if ready {
            ControlFlow::Wait
        } else {
            ControlFlow::WaitUntil(deadline)
        };
        match event {
            #[cfg(windows)]
            Event::WindowEvent {
                event: WindowEvent::Resized(size),
                ..
            } if ready => {
                let hidden = size.width == 0 && size.height == 0 || window.is_minimized();
                if hidden != sleeping
                    && (!hidden
                        || (!dispatcher.busy && dispatcher.speech.is_none() && !modal && !editing))
                {
                    minimize(&view, hidden);
                    sleeping = hidden;
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if dispatcher.busy {
                    dispatcher.cancel();
                    emit(&view, json!({"type":"notice","error":"busy"}));
                } else if (!dirty && !editing) || host::confirm(language, host::DISCARD[language]) {
                    dispatcher.cancel();
                    *flow = ControlFlow::Exit
                }
            }
            Event::UserEvent(Ui::Message(raw)) => {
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
                        window.set_visible(true);
                        window.set_focus();
                        let _ = view.focus();
                        dispatcher.post(&view, Job::Input(value));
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
                        emit(&view, json!({"type":"pin","on":pinned}))
                    }
                    "listen" => dispatcher.listen(proxy.clone()),
                    "finish" => {
                        if let Some(signal) = &dispatcher.speech {
                            let _ = signal.compare_exchange(
                                speech::RECORDING,
                                speech::FINISH,
                                Ordering::AcqRel,
                                Ordering::Relaxed,
                            );
                        }
                    }
                    _ => dispatcher.post(&view, Job::Input(value)),
                }
            }
            Event::UserEvent(Ui::File(_)) if modal => {
                emit(&view, json!({"type":"notice","error":"busy"}))
            }
            Event::UserEvent(Ui::File(_)) if editing => {
                emit(&view, json!({"type":"notice","error":"editFirst"}))
            }
            Event::UserEvent(Ui::File(path)) => {
                if !dispatcher.busy && dispatcher.speech.is_none() {
                    emit(&view, json!({"type":"dropping"}))
                }
                dispatcher.post(&view, Job::File(path));
            }
            Event::UserEvent(Ui::Reply {
                body,
                dirty: changed,
                language: l,
            }) => {
                dispatcher.busy = false;
                dirty = changed;
                if language != l {
                    language = l;
                    window.set_title(TITLE[language])
                }
                emit(&view, body)
            }
            Event::UserEvent(Ui::Heard(result)) => {
                let cancelled = dispatcher
                    .speech
                    .take()
                    .is_some_and(|s| s.load(Ordering::Acquire) == speech::CANCEL);
                let value = match result {
                    _ if cancelled => json!({"type":"voice","error":"cancelled"}),
                    Ok(text) => json!({"type":"voice","text":text}),
                    Err(code) => json!({"type":"voice","error":code}),
                };
                emit(&view, value)
            }
            Event::UserEvent(Ui::Out(v)) => emit(&view, v),
            Event::UserEvent(Ui::Event("drag")) => emit(&view, json!({"type":"drag","over":true})),
            Event::UserEvent(Ui::Event("leave")) => {
                emit(&view, json!({"type":"drag","over":false}))
            }
            Event::UserEvent(Ui::Event(code)) => emit(&view, json!({"type":"notice","error":code})),
            _ => (),
        }
    });
    window.set_visible(false);
    drop(view);
    drop(context);
    drop(window);
    // WebView2 releases handles asynchronously. Retry only this private
    // process-created profile, never a user directory or a shared profile.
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
