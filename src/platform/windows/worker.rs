use super::selection::Selection;
use super::{GEN, READY, provider};
use snapling::provider::Choice;
pub use snapling::translation::Reply;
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
    Screenshot(super::ocr::Crop, Option<Choice>),
    ConfirmedImage(super::ocr::Crop, Choice),
}
pub struct Job {
    pub id: usize,
    pub input: Source,
}
pub fn start(hwnd: usize, low_memory: bool) -> (Sender<Job>, Receiver<Reply>) {
    let (tx, rx) = channel::<Job>();
    let (back, out) = channel::<Reply>();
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
            let reply = match job.input {
                Source::ConfirmedImage(crop, confirmed) => {
                    translator.confirmed_image(id, crop, context(Some(confirmed)), stale)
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
                    let text = super::ocr::recognize(crop, mode);
                    translator.translate(id, text, context(choice), stale)
                }
            };
            if low_memory {
                translator.release();
            }
            let Some(reply) = reply else {
                continue;
            };
            let _ = back.send(reply);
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
