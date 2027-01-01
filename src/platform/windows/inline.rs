//! The launcher is the task surface. The hub supplies data, never window handles.
use super::*;
use crate::assistant::{self, Session};

pub(crate) const EVENT: u32 = WM_APP + 58;
fn wake() {
    // SAFETY: no data or pointer crosses the window-message boundary.
    unsafe {
        PostMessageW(HOST.load(Ordering::Acquire) as HWND, EVENT, 0, 0);
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Voice {
    #[default]
    Off,
    Starting,
    Listening,
    Decoding,
    Retry,
}

impl Voice {
    fn recording(self) -> bool {
        matches!(self, Self::Starting | Self::Listening)
    }
}

#[derive(Default)]
pub(super) struct Task {
    session: Option<Session>,
    voice: Voice,
    selection: (usize, isize),
    bars: u8,
    seconds: u8,
    preview: bool,
    dialog: bool,
    label: String,
    pub(super) details: String,
    pub(super) expanded: bool,
    pub(super) tool: String,
    pub(super) progress: String,
    pub(super) reusable: bool,
}
impl Bar {
    pub(super) fn task_available(&self) -> bool {
        assistant::enabled() && !store::packaged() && !self.translating
    }
    pub(super) fn voice_available(&self) -> bool {
        self.task_available() && !self.managing && !self.shopping()
    }
    pub(in crate::platform) fn task_dialog(&self) -> bool {
        self.inline
            .as_ref()
            .is_some_and(|s| s.dialog && self.busy && s.label.is_empty())
    }
    pub(super) fn listening(&self) -> bool {
        self.inline
            .as_ref()
            .is_some_and(|task| task.voice.recording())
    }
    pub(super) fn retry_voice(&self) -> bool {
        self.inline
            .as_ref()
            .is_some_and(|task| task.voice == Voice::Retry)
    }
    pub(super) fn voice_panel(&self) -> bool {
        self.inline
            .as_ref()
            .is_some_and(|task| task.voice.recording() || task.voice == Voice::Decoding)
    }
    // Only redraw this strip for a meter tick. No layout, focus, window resize
    // or text measurement on the audio update path.
    pub(super) fn draw_meter(&self, s: &Surface) -> RECT {
        let task = self.inline.as_ref().unwrap();
        let z = |n: i32| (n * self.dpi + 48) / 96;
        let area = rect(z(18), z(68), s.w - 2 * z(18), z(28));
        s.rounded(area, z(9), MINT);
        let caption = match task.voice {
            Voice::Starting => "正在启动听写…",
            Voice::Listening => "正在听，请说普通话…",
            _ => "正在识别…",
        };
        s.text(
            t(caption),
            rect(z(28), area.top, s.w - z(225), z(28)),
            z(13),
            true,
            TEAL,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        );
        for i in 0..12 {
            let height = if i < i32::from(task.bars) { 14 } else { 6 };
            s.rounded(
                rect(s.w - z(183 - i * 6), z(82 - height / 2), z(4), z(height)),
                z(2),
                if i < i32::from(task.bars) {
                    TEAL
                } else {
                    color(0xb2d9d2)
                },
            );
        }
        s.label(
            &format!("0:{:02} / 0:30", task.seconds),
            rect(s.w - z(110), area.top, z(88), z(28)),
            z(12),
            if task.seconds >= 25 {
                color(0x994722)
            } else {
                TEAL
            },
            false,
        );
        area
    }
    pub(super) fn mic(&mut self, s: &Surface) {
        let dpi = self.dpi;
        let z = |n: i32| (n * dpi + 48) / 96;
        let x = self.width - z(if self.query.is_empty() { 146 } else { 111 });
        let r = rect(x, z(15), z(30), z(30));
        self.controls.add(r, Action::Dictate);
        if self.listening() {
            s.rounded(r, z(10), color(0xffeeed));
            s.rounded(rect(x + z(9), z(24), z(12), z(12)), z(3), color(0xab322c));
            return;
        }
        let hover = self.controls.hover == Action::Dictate;
        s.rounded(r, z(10), if hover { TEAL } else { MINT });
        let ink = if hover { WHITE } else { TEAL };
        s.rounded(rect(x + z(12), z(20), z(6), z(11)), z(3), ink);
        let points = [
            (8, 27),
            (8, 29),
            (9, 32),
            (11, 34),
            (15, 35),
            (19, 34),
            (21, 32),
            (22, 29),
            (22, 27),
        ];
        s.stroke(&points.map(|(u, v)| (x + z(u), z(v))), z(2), ink);
        s.stroke(&[(x + z(15), z(35)), (x + z(15), z(39))], z(2), ink);
    }
    unsafe fn decoding(&mut self) {
        if self.inline.as_ref().is_some_and(|task| !task.preview) {
            self.status(t("Esc 取消").into());
        } else {
            self.paint();
        }
    }
    unsafe fn status(&mut self, body: String) {
        self.body = body;
        self.scroll = 0;
        self.paragraph = Default::default();
        self.controls.hover = Action::None;
        self.paint()
    }
    // Keep the actual EDIT control intact so that typing, undo and a selected
    // replacement range survive recording and review.
    pub(super) unsafe fn leave_task(&mut self) {
        self.inline = None;
        self.translating = false;
        self.return_query.clear();
        self.reset();
        EDIT_TRANSLATION.store(false, Ordering::Relaxed);
        self.cue();
        InvalidateRect(self.edit, null(), 1);
        SetFocus(self.edit);
    }
}

impl App {
    pub(super) unsafe fn start_task(&mut self, voice: bool) {
        if !self.bar.voice_available() {
            return;
        }
        self.sync_query();
        let q = self.bar.query.clone();
        if !voice && (q.is_empty() || assistant::management(&q)) {
            match assistant::open_with(&q, Some(handoff)) {
                Ok(()) => {
                    self.waiting_hub = menu_preview();
                    self.dismiss_bar()
                }
                Err(e) => notice(e),
            }
            return;
        }
        self.start_request(if voice { "" } else { &q }, voice);
    }
    pub(super) unsafe fn start_request(&mut self, q: &str, voice: bool) {
        let session = match Session::start(q, voice, wake) {
            Ok(s) => s,
            Err(e) => return notice(e),
        };
        self.cancel_current();
        let b = &mut self.bar;
        b.reset();
        b.return_query = b.raw_input();
        b.translating = true;
        b.busy = true;
        b.inline = Some(Task {
            session: Some(session),
            voice: if voice { Voice::Starting } else { Voice::Off },
            selection: if voice {
                let range = SendMessageW(b.edit, EM_GETSEL, 0, 0);
                ((range & 0xffff) as usize, (range >> 16) & 0xffff)
            } else {
                (0, 0)
            },
            ..Default::default()
        });
        b.status(
            t(if voice {
                "按 Enter 结束，Esc 取消"
            } else {
                "处理中…"
            })
            .into(),
        );
    }

    pub(super) unsafe fn use_result(&mut self) {
        self.sync_query();
        let b = &mut self.bar;
        if !b.valid || !b.inline.as_ref().is_some_and(|task| task.reusable) {
            return;
        }
        let text = wide(&b.body);
        b.leave_task();
        SendMessageW(b.edit, EM_SETSEL, 0, -1);
        SendMessageW(b.edit, EM_REPLACESEL, 1, text.as_ptr() as _);
        b.update_query(b.read());
        b.paint();
    }

    pub(super) unsafe fn review_details(&mut self) {
        let b = &mut self.bar;
        if let Some(task) = b.inline.as_mut()
            && !task.details.is_empty()
        {
            std::mem::swap(&mut b.body, &mut task.details);
            task.expanded = !task.expanded;
            b.scroll = 0;
            b.paragraph = Default::default();
            b.paint();
        }
    }
    pub(super) unsafe fn advance_task(&mut self, confirm: bool) {
        // A mouse click can overtake a queued EN_CHANGE. Never authorize a
        // preview after its input was edited.
        self.sync_query();
        let b = &mut self.bar;
        let Some(task) = b.inline.as_mut() else {
            return;
        };
        if !task.voice.recording() && (!confirm || task.label.is_empty()) {
            return;
        }
        let action = if confirm {
            Session::approve
        } else {
            Session::finish_voice
        };
        if !task.session.as_mut().is_some_and(action) {
            return;
        }
        let voice = task.voice.recording();
        if voice {
            task.voice = Voice::Decoding;
            task.bars = 0;
        }
        task.label.clear();
        task.details.clear();
        task.expanded = false;
        b.busy = true;
        if voice {
            b.decoding();
        } else {
            b.status(t("处理中…").into());
        }
    }
    pub(in crate::platform) unsafe fn task_event(&mut self) {
        if !self.bar.visible {
            return;
        }
        let Some(v) = self
            .bar
            .inline
            .as_mut()
            .and_then(|task| task.session.as_mut())
            .and_then(Session::poll)
        else {
            return;
        };
        // Avoid reading and allocating a copy of the edit on each visual tick.
        // Synchronize before a review, result or handoff can possibly commit.
        if !v["type"].is_string() {
            self.sync_query();
        }
        let b = &mut self.bar;
        let Some(task) = b.inline.as_mut() else {
            return;
        };
        if let Some(kind) = v["type"].as_str() {
            // A queued preview may arrive after Stop. It can never edit the
            // query, submit an action or move the phase back to Listening.
            if !task.voice.recording() {
                return;
            }
            match kind {
                "recording" => {
                    task.voice = Voice::Listening;
                    b.paint();
                }
                "meter" => {
                    task.seconds = v["seconds"].as_u64().unwrap_or(0).min(30) as u8;
                    task.bars = v["bars"].as_u64().unwrap_or(0).min(12) as u8;
                    FRAME.with_borrow(|frame| {
                        if let Some(s) = frame {
                            let area = b.draw_meter(s);
                            InvalidateRect(b.hwnd, &area, 0);
                        }
                    });
                }
                "partial" => {
                    if let Some(text) = v["text"].as_str().filter(|s| !s.is_empty()) {
                        task.preview = true;
                        b.body = text.into();
                        b.scroll = i32::MAX / 2;
                        b.paint();
                    }
                }
                "decoding" => {
                    task.voice = Voice::Decoding;
                    task.bars = 0;
                    b.decoding();
                }
                _ => {}
            }
            return;
        }
        task.voice = if task.voice != Voice::Off && v["error"].is_string() {
            Voice::Retry
        } else {
            Voice::Off
        };
        b.busy = false;
        task.dialog = v["dialog"] == true;
        task.progress = v["progress"].as_str().unwrap_or_default().to_owned();
        if let Some(review) = v["review"].as_str() {
            task.details = v["details"].as_str().unwrap_or_default().to_owned();
            task.label = v["label"].as_str().unwrap_or_default().to_owned();
            b.status(review.into());
            return;
        }
        task.tool = v["toolName"].as_str().unwrap_or_default().to_owned();
        task.session = None;
        if let Some(text) = v["heard"].as_str() {
            let text = single_line(text);
            if !text.trim().is_empty() {
                let (from, to) = task.selection;
                b.leave_task();
                SendMessageW(b.edit, EM_SETSEL, from, to);
                SendMessageW(b.edit, EM_REPLACESEL, 1, wide(&text).as_ptr() as _);
                b.update_query(b.read());
                b.paint();
                return;
            }
        }
        if let Some(id) = v["handoff"].as_str() {
            self.dismiss_bar();
            self.receive_tool(id);
        } else if v["opened"].is_string() {
            self.dismiss_bar()
        } else {
            b.valid = v["output"].is_string();
            task.reusable = b.valid && v["reusable"] == true;
            let text = v["output"]
                .as_str()
                .or(v["notice"].as_str())
                .or(v["error"].as_str())
                .unwrap_or(t("没有识别到语音"));
            b.status(if text.is_empty() {
                t("结果为空").into()
            } else {
                text.to_owned()
            });
        }
    }
}

pub(super) fn footer(
    busy: bool,
    valid: bool,
    copied: bool,
    task: &Task,
) -> (&'static str, String, Action) {
    let back = if busy || !task.label.is_empty() {
        t("取消")
    } else {
        t("返回工具")
    };
    if task.voice.recording() {
        (back, t("停止听写").into(), Action::Dictate)
    } else if task.voice == Voice::Retry {
        (back, t("重试听写").into(), Action::Dictate)
    } else if !task.label.is_empty() {
        (back, task.label.clone(), Action::Approve)
    } else if valid {
        (
            back,
            t(if copied { "已复制" } else { "复制结果" }).into(),
            Action::Submit,
        )
    } else {
        (back, String::new(), Action::None)
    }
}
