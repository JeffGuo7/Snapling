//! One foreground operation at a time. The wake channel carries no image data.
//! Replacing a pending job releases its crop without waiting for the worker.
use super::selection::{Miss, Selection};
use super::{GEN, READY, ocr, picture, provider};
use snapling::provider::Choice;
use snapling::translation::{Context, Reply, Translator};
use std::{
    sync::{Arc, Mutex, atomic::Ordering, mpsc::*},
    time::Duration,
};
use windows::Win32::System::Com::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, PostMessageW};

pub enum Source {
    Selection {
        x: i32,
        y: i32,
        owner: usize,
    },
    Text(String),
    Extract(ocr::Crop),
    ModelPlugin {
        choice: Choice,
        prompt: String,
        text: String,
    },
    Screenshot(Arc<ocr::Crop>, Option<Choice>),
    ConfirmedImage(Arc<ocr::Crop>, Choice),
}
pub struct Job {
    pub id: usize,
    pub input: Source,
}
pub struct Completion {
    pub reply: Reply,
    pub image: Option<Result<Vec<u8>, picture::Fallback>>,
    pub miss: Option<Miss>,
}
#[derive(Default)]
struct Slots {
    pending: Option<Job>,
    ready: Option<Completion>,
    release: bool,
    low_memory: bool,
}
pub struct Worker {
    slots: Arc<Mutex<Slots>>,
    wake: SyncSender<()>,
    stopped: Option<Receiver<()>>,
}

impl Worker {
    fn pair() -> (Self, Receiver<()>) {
        let (wake, rx) = sync_channel(1);
        (
            Self {
                slots: Arc::default(),
                wake,
                stopped: None,
            },
            rx,
        )
    }
    pub fn shutdown(self) {
        self.cancel();
        drop(self.wake);
        if let Some(stopped) = self.stopped {
            // The parent is exiting. Give active child processes time to
            // observe cancellation without hanging on a stalled UIA server.
            let _ = stopped.recv_timeout(Duration::from_millis(200));
        }
    }
    pub fn submit(&self, job: Job) {
        let old = self.slots.lock().unwrap().pending.replace(job);
        drop(old);
        // A full channel already guarantees a wake-up for the newest item.
        let _ = self.wake.try_send(());
    }
    pub fn cancel(&self) {
        let mut slots = self.slots.lock().unwrap();
        let old = (slots.pending.take(), slots.ready.take());
        drop(slots);
        drop(old);
    }
    // Release cached resources on their own thread. Reopening settings
    // repeatedly must not leave additional workers blocked inside UIA.
    pub fn reset(&self, low_memory: bool) {
        let mut slots = self.slots.lock().unwrap();
        slots.release = true;
        slots.low_memory = low_memory;
        drop(slots);
        let _ = self.wake.try_send(());
    }
    pub fn take_result(&self) -> Option<Completion> {
        self.slots.lock().unwrap().ready.take()
    }
}

pub fn start(hwnd: usize, low_memory: bool) -> Worker {
    let (mut worker, rx) = Worker::pair();
    worker.slots.lock().unwrap().low_memory = low_memory;
    let (done, stopped) = channel();
    worker.stopped = Some(stopped);
    let slots = worker.slots.clone();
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
            let incoming = if translator.loaded() || selection.active() {
                rx.recv_timeout(Duration::from_secs(45))
            } else {
                rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            match incoming {
                Ok(()) => {}
                Err(RecvTimeoutError::Timeout) => {
                    translator.release();
                    selection = Selection::default();
                    continue;
                }
                Err(_) => break,
            }
            // Drop the lock before any UIA, OCR, credential or model call.
            let (pending, release, low_memory) = {
                let mut slots = slots.lock().unwrap();
                (
                    slots.pending.take(),
                    std::mem::take(&mut slots.release),
                    slots.low_memory,
                )
            };
            if release {
                translator.release();
                selection = Selection::default();
            }
            let Some(job) = pending else { continue };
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
            let mut miss = None;
            let reply = match job.input {
                Source::ConfirmedImage(crop, confirmed) => {
                    let reply =
                        translator.confirmed_image(id, &crop, context(Some(confirmed)), stale);
                    if let Some(r) = &reply
                        && r.result.is_ok()
                        && !stale()
                    {
                        // A visual service may supply text but never screen coordinates.
                        picture = Some(
                            ocr::recognize_with(&crop, Default::default(), stale)
                                .map_err(|_| picture::Fallback::Position)
                                .and_then(|layout| {
                                    picture::corresponds(&layout.text, &r.src)
                                        .then_some((crop, layout.boxes))
                                        .ok_or(picture::Fallback::Alignment)
                                }),
                        );
                    }
                    reply
                }
                Source::Extract(crop) => {
                    let result = ocr::recognize_with(&crop, Default::default(), stale)
                        .map(|layout| layout.text)
                        .map_err(str::to_owned);
                    Some(Reply {
                        id,
                        src: String::new(),
                        dict: false,
                        result,
                    })
                }
                Source::ModelPlugin {
                    choice,
                    prompt,
                    text,
                } => {
                    translator.release();
                    if stale() {
                        continue;
                    }
                    let result = provider::key(&choice.provider)
                        .ok_or_else(|| snapling::provider::KEY_ERROR.to_owned())
                        .and_then(|secret| {
                            snapling::provider::plugin(
                                &base, &choice, secret, &prompt, &text, stale,
                            )
                        });
                    Some(Reply {
                        id,
                        src: String::new(),
                        dict: false,
                        result,
                    })
                }
                Source::Text(text) => translator.translate(id, Ok(text), context(current()), stale),
                Source::Selection { x, y, owner } => {
                    let moved = || unsafe { GetForegroundWindow() as usize != owner };
                    let selected = selection.read(owner, hwnd, x, y, stale);
                    let reason = selected.as_ref().err().copied().unwrap_or(Miss::Abandoned);
                    let reply = match selected {
                        Ok(text) if !moved() => {
                            translator
                                .translate(id, Ok(text), context(current()), || stale() || moved())
                        }
                        _ => None,
                    };
                    reply.or_else(|| {
                        miss = Some(if moved() { Miss::Abandoned } else { reason });
                        Some(Reply {
                            id,
                            src: String::new(),
                            dict: false,
                            result: Err(
                                "未读到选区。请按 Ctrl + C 复制原文，再点「粘贴翻译」。".into()
                            ),
                        })
                    })
                }
                Source::Screenshot(crop, choice) => {
                    let mode = choice.as_ref().map(|c| c.ocr).unwrap_or_default();
                    let text = ocr::recognize_with(&crop, mode, stale).map(|layout| {
                        picture = Some(Ok((crop, layout.boxes)));
                        layout.text
                    });
                    translator.screenshot(id, text, context(choice), stale)
                }
            };
            if low_memory {
                translator.release();
            }
            let Some(reply) = reply else { continue };
            if stale() {
                continue;
            }
            let image = reply.result.as_ref().ok().and_then(|text| {
                picture.map(|layout| {
                    layout.and_then(|(crop, boxes)| {
                        picture::compose(&crop, &boxes, &reply.src, text, stale)
                    })
                })
            });
            let mut guard = slots.lock().unwrap();
            if stale() {
                continue;
            }
            guard.ready = Some(Completion { reply, image, miss });
            drop(guard);
            unsafe {
                PostMessageW(hwnd as _, READY, 0, 0);
            }
        }
        drop(translator);
        drop(selection);
        if initialized {
            unsafe { CoUninitialize() }
        }
        let _ = done.send(());
    });
    worker
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancel_does_not_lose_a_requested_cache_reset() {
        let (worker, rx) = Worker::pair();
        worker.reset(true);
        worker.cancel();
        worker.submit(Job {
            id: 9,
            input: Source::Text("example".into()),
        });
        rx.try_recv().unwrap();
        assert!(rx.try_recv().is_err());
        let slots = worker.slots.lock().unwrap();
        assert!(slots.release && slots.low_memory);
        assert_eq!(slots.pending.as_ref().unwrap().id, 9);
    }

    #[test]
    fn only_latest_waiting_image_survives_a_busy_worker() {
        let (worker, rx) = Worker::pair();
        let crop = || {
            Arc::new(ocr::Crop {
                width: 2,
                height: 2,
                pixels: vec![0; 16],
            })
        };
        let a = crop();
        let b = crop();
        let c = crop();
        let submit = |id, pic| {
            worker.submit(Job {
                id,
                input: Source::Screenshot(pic, None),
            })
        };
        submit(1, a.clone());
        rx.try_recv().unwrap();
        let running = worker.slots.lock().unwrap().pending.take().unwrap();
        submit(2, b.clone());
        submit(3, c.clone());
        assert_eq!(Arc::strong_count(&a), 2);
        assert_eq!(Arc::strong_count(&b), 1);
        assert_eq!(Arc::strong_count(&c), 2);
        assert_eq!(worker.slots.lock().unwrap().pending.as_ref().unwrap().id, 3);
        rx.try_recv().unwrap();
        assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));
        worker.cancel();
        assert_eq!(Arc::strong_count(&c), 1);
        drop(running);
        assert_eq!(Arc::strong_count(&a), 1);
    }
}
