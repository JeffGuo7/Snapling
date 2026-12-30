#![cfg_attr(windows, windows_subsystem = "windows")]
mod agent;
#[path = "../desktop/pi.rs"]
mod pi;
mod registry;
#[path = "../desktop/speech.rs"]
mod speech;
#[path = "../desktop/surface.rs"]
mod surface;
use serde_json::{Value, json};
use snapling::locale::{Language, Preferences};
use std::{
    io::Read,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use surface::{build_surface, emit, icon};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    platform::run_return::EventLoopExtRunReturn,
    window::WindowBuilder,
};

enum Ui {
    Message(u64, String),
    File(u64, PathBuf),
    Event(&'static str),
    Out(Value),
    Done(Value),
    Heard(snapling_assistant::Result<String>),
}
fn main() {
    if run().is_err() {
        rfd::MessageDialog::new().set_title("Snapling").set_description("无法启动轻划助手，请检查系统 WebView 组件。\nCannot open Snapling Assistant. Check the system WebView runtime.").set_level(rfd::MessageLevel::Error).show();
    }
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().collect();
    let lang = args
        .windows(2)
        .find(|a| a[0] == "--lang")
        .and_then(|a| Language::from_tag(a[1].to_str()?))
        .unwrap_or_default();
    Preferences {
        ui: Some(lang),
        ..Default::default()
    }
    .apply();
    let mut draft = String::new();
    if args.iter().any(|s| s == "--draft-stdin")
        && std::io::stdin().take(2049).read_to_string(&mut draft)? > 2048
    {
        draft.clear()
    }
    let submit = args.iter().any(|s| s == "--submit-draft");
    let preload = (submit && !draft.is_empty()).then(registry::Registry::load);
    let mut initial_error = None;
    if let Some(r) = preload.as_ref()
        && let Some(outcome) = agent::direct_window(r, &draft)
    {
        match outcome {
            Ok(value) => {
                if let Some(id) = value["handoff"].as_str() {
                    use std::io::Write;
                    std::io::stdout().write_all(id.as_bytes())?;
                }
                return Ok(());
            }
            Err(e) => initial_error = Some(e),
        }
    }
    let html = include_str!("../../ui/hub/index.html")
        .replace("/*STYLE*/", include_str!("../../ui/hub/style.css"))
        .replace("<!--BRAND-->", include_str!("../../../assets/swift.svg"))
        .replace("/*SCRIPT*/", include_str!("../../ui/hub/app.js"));
    #[cfg(debug_assertions)]
    let probe = std::env::var_os("SNAPLING_QA_HUB").as_deref() == Some(std::ffi::OsStr::new("1"));
    #[cfg(debug_assertions)]
    let mut passed = false;
    #[cfg(debug_assertions)]
    let html = if probe {
        html.replace(
            "</body>",
            concat!(
                "<script nonce=\"snapling\">\n",
                include_str!("../../qa/hub-probe.js"),
                "\n</script></body>"
            ),
        )
    } else {
        html
    };
    let mut event_loop = EventLoopBuilder::<Ui>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title(snapling::locale::t("轻划助手"))
        .with_inner_size(LogicalSize::new(584., 486.))
        .with_min_inner_size(LogicalSize::new(358., 334.))
        .with_window_icon(icon())
        .with_visible(false)
        .build(&event_loop)?;
    let proxy = event_loop.create_proxy();
    let profile = tempfile::Builder::new().prefix("Snapling-Hub-").tempdir()?;
    let surface = build_surface(&window, profile.path(), &proxy, &html, 0)?;
    #[cfg(windows)]
    let browser = surface::browser_process(&surface.view);
    let view = &surface.view;
    let mut ready = false;
    let mut handoff = None;
    let timeout = Instant::now() + Duration::from_secs(12);
    let mut busy = false;
    let mut voice: Option<(speech::Control, thread::JoinHandle<()>)> = None;
    let (tx, rx) = mpsc::sync_channel::<Value>(2);
    let stop = Arc::new(AtomicBool::new(false));
    let signal = stop.clone();
    let worker = proxy.clone();
    let agent = thread::spawn(move || {
        let mut assistant = agent::Agent::default();
        let mut registry = preload.unwrap_or_else(registry::Registry::load);
        while let Ok(req) = rx.recv() {
            if req["op"] == "dismiss" {
                assistant.dismiss();
                continue;
            }
            let v = if req["op"] == "init" || req["op"] == "refresh" {
                if req["op"] == "refresh" {
                    registry = registry::Registry::load();
                    assistant.dismiss()
                }
                json!({
                  "lang":lang.tag(), "draft":std::mem::take(&mut draft), "submit":submit,
                  "initialError":initial_error.take(),
                  "catalog":registry.tools.iter().map(|t|t.card()).collect::<Vec<_>>(),
                  "invalid":registry.invalid, "voice":speech::installed().first(),
                  "provider":pi::Selected::active().map(|p|p.name())
                })
            } else {
                assistant
                    .run(&registry, req, || signal.load(Ordering::Acquire))
                    .unwrap_or_else(|e| json!({"error":e}))
            };
            if worker.send_event(Ui::Done(v)).is_err() {
                break;
            }
        }
    });
    event_loop.run_return(|event, _, flow| {
        *flow = if ready {
            ControlFlow::Wait
        } else {
            ControlFlow::WaitUntil(timeout)
        };
        if !ready && Instant::now() >= timeout {
            *flow = ControlFlow::Exit;
            return;
        }
        match event {
            #[cfg(windows)]
            Event::WindowEvent {
                event: WindowEvent::Focused(focused),
                ..
            } => {
                use wry::{MemoryUsageLevel, WebViewExtWindows};
                let _ = view.set_memory_usage_level(if focused {
                    MemoryUsageLevel::Normal
                } else {
                    MemoryUsageLevel::Low
                });
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *flow = ControlFlow::Exit,
            Event::UserEvent(Ui::Message(0, raw)) => {
                let Ok(v) = serde_json::from_str::<Value>(&raw) else {
                    return;
                };
                let op = v["op"].as_str().unwrap_or_default();
                match op {
                    #[cfg(debug_assertions)]
                    "qaDone" if probe => {
                        passed = v["ok"] == true && v["language"] == lang.tag();
                        *flow = ControlFlow::Exit;
                    }
                    "close" => *flow = ControlFlow::Exit,
                    "cancel" | "finish" => {
                        if let Some((control, h)) = &voice {
                            control.store(
                                if op == "finish" {
                                    speech::FINISH
                                } else {
                                    speech::CANCEL
                                },
                                Ordering::Release,
                            );
                            h.thread().unpark()
                        } else if busy {
                            stop.store(true, Ordering::Release)
                        }
                    }
                    _ if busy || voice.is_some() => (),
                    "listen" if ready => {
                        let receiver = Arc::new(AtomicU8::new(speech::RECORDING));
                        let control = receiver.clone();
                        let p = proxy.clone();
                        let h = thread::spawn(move || {
                            let result =
                                speech::installed()
                                    .first()
                                    .ok_or("speechModel")
                                    .and_then(|m| {
                                        speech::listen(&receiver, m, |v| {
                                            let _ = p.send_event(Ui::Out(v));
                                        })
                                    });
                            let _ = p.send_event(Ui::Heard(result));
                        });
                        voice = Some((control, h));
                    }
                    "dismiss" if ready => {
                        let _ = tx.try_send(v);
                    }
                    "init" | "refresh" | "run" | "approve" if (op == "init") != ready => {
                        stop.store(false, Ordering::Release);
                        busy = tx.try_send(v).is_ok();
                        if !busy {
                            emit(view, json!({"error":"invalid"}))
                        }
                    }
                    _ => (),
                }
            }
            Event::UserEvent(Ui::Done(v)) => {
                busy = false;
                if !ready {
                    ready = true;
                    if cfg!(debug_assertions) && std::env::var_os("SNAPLING_QA_OFFSCREEN").is_some()
                    {
                        window.set_outer_position(tao::dpi::PhysicalPosition::new(-12000, -12000))
                    }
                    window.set_visible(true);
                    window.set_focus();
                    let _ = view.focus();
                }
                if stop.load(Ordering::Acquire) {
                    emit(view, json!({"error":"cancelled"}))
                } else if let Some(id) = v["handoff"].as_str() {
                    handoff = Some(id.to_owned());
                    *flow = ControlFlow::Exit;
                } else {
                    emit(view, v)
                }
            }
            Event::UserEvent(Ui::Heard(v)) => {
                let cancelled = voice
                    .take()
                    .is_some_and(|(s, _)| s.load(Ordering::Acquire) == speech::CANCEL);
                emit(
                    view,
                    match v {
                        _ if cancelled => json!({"error":"cancelled"}),
                        Ok(text) => json!({"heard":text}),
                        Err(e) => json!({"error":e}),
                    },
                )
            }
            Event::UserEvent(Ui::Out(v)) => emit(view, v),
            Event::UserEvent(Ui::File(0, path)) => {
                drop(path);
                emit(view, json!({"notice":"file"}))
            }
            Event::UserEvent(Ui::Event("oneFile")) => emit(view, json!({"notice":"file"})),
            _ => (),
        }
    });
    stop.store(true, Ordering::Release);
    drop(tx);
    window.set_visible(false);
    drop(surface);
    drop(window);
    if let Some((control, h)) = voice {
        control.store(speech::CANCEL, Ordering::Release);
        h.thread().unpark();
        let _ = h.join();
    }
    let _ = agent.join();
    surface::cleanup(
        profile,
        #[cfg(windows)]
        browser,
    );
    #[cfg(debug_assertions)]
    if probe {
        std::process::exit(if passed { 73 } else { 1 })
    }
    if let Some(id) = handoff {
        use std::io::Write;
        std::io::stdout().write_all(id.as_bytes())?;
    }
    if !ready {
        return Err("WebView startup timeout".into());
    }
    Ok(())
}
