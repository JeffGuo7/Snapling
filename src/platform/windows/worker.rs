use super::selection::Selection;
use super::{GEN, READY, ocr, picture, provider};
use snapling::provider::Choice;
use snapling::translation::Reply;
use std::sync::Arc;
pub struct Completion {
    pub reply: Reply,
    pub pixels: Option<Vec<u8>>,
}
use snapling::translation::{Context, Translator};
use std::{
    sync::{atomic::Ordering, mpsc::*},
    time::Duration,
};
use windows::Win32::System::Com::*;
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

pub enum Source {
    Selection { x: i32, y: i32, owner: usize },
    Text(String),
    Screenshot(Arc<ocr::Crop>, Option<Choice>),
    ConfirmedImage(Arc<ocr::Crop>, Choice),
}
pub struct Job {
    pub id: usize,
    pub input: Source,
}
pub fn start(hwnd: usize, low_memory: bool) -> (Sender<Job>, Receiver<Completion>) {
    let (tx, rx) = channel::<Job>();
    let (back, out) = channel::<Completion>();
    std::thread::spawn(move || {
        let base = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_owned();
        let mut translator = Translator::default();
        let initialized = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };
        let mut selection = Selection::default();
        loop {
            let incoming = if !translator.loaded() && !selection.active() {
                rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else {
                rx.recv_timeout(Duration::from_secs(45))
            };
            let job = match incoming {
                Ok(j) => j,
                Err(RecvTimeoutError::Timeout) => {
                    translator.release();
                    selection = Selection::default();
                    continue;
                }
                Err(_) => break,
            };
            let id = job.id;
            let stale = || GEN.load(Ordering::Acquire) != id;
            if stale() {
                continue;
            }
            let context = |choice| Context {
                base: &base,
                choice,
                missing: provider::SETUP_TIP,
                key: provider::key,
            };
            let current = || Choice::read(&provider::config());
            let mut picture = None;
            let reply = match job.input {
                Source::ConfirmedImage(crop, confirmed) => {
                    let reply =
                        translator.confirmed_image(id, &crop, context(Some(confirmed)), stale);
                    // The visual service supplies text, never trusted screen coordinates.
                    if let Some(r) = &reply
                        && r.result.is_ok()
                        && !stale()
                        && let Ok(layout) = ocr::recognize(&crop, Default::default())
                        && picture::corresponds(&layout.text, &r.src)
                    {
                        picture = Some((crop, layout.boxes));
                    }
                    reply
                }
                Source::Text(text) => translator.translate(id, Ok(text), context(current()), stale),
                Source::Selection { x, y, owner } => {
                    let text = selection.read(owner, hwnd, x, y, stale);
                    let selected = if text.trim().is_empty() {
                        Err("未读到选区。请按 Ctrl + C 复制原文，再点下方「粘贴翻译」。")
                    } else {
                        Ok(text)
                    };
                    translator.translate(id, selected, context(current()), stale)
                }
                Source::Screenshot(crop, choice) => {
                    let mode = choice.as_ref().map(|c| c.ocr).unwrap_or_default();
                    let text = ocr::recognize(&crop, mode).map(|layout| {
                        picture = Some((crop, layout.boxes));
                        layout.text
                    });
                    translator.screenshot(id, text, context(choice), stale)
                }
            };
            if low_memory {
                translator.release();
            }
            let Some(reply) = reply else {
                continue;
            };
            if stale() {
                continue;
            }
            let pixels = picture.and_then(|(crop, boxes)| {
                picture::compose(
                    &crop,
                    &boxes,
                    &reply.src,
                    reply.result.as_ref().ok()?,
                    stale,
                )
            });
            if stale() {
                continue;
            }
            let _ = back.send(Completion { reply, pixels });
            unsafe {
                PostMessageW(hwnd as _, READY, 0, 0);
            }
        }
        drop(selection);
        if initialized {
            unsafe { CoUninitialize() }
        }
    });
    (tx, out)
}
