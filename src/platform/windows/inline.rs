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

#[derive(Default)]
pub(super) struct Task {
    session: Option<Session>,
    recording: bool,
    dialog: bool,
    label: String,
    pub(super) details: String,
    pub(super) expanded: bool,
    pub(super) tool: String,
}
impl Bar {
    pub(super) fn voice_available(&self) -> bool {
        assistant::enabled()
            && !store::packaged()
            && !self.managing
            && !self.shopping()
            && !self.translating
    }
    pub(in crate::platform) fn task_dialog(&self) -> bool {
        self.inline
            .as_ref()
            .is_some_and(|s| s.dialog && self.busy && s.label.is_empty())
    }
    pub(super) fn listening(&self) -> bool {
        self.inline.as_ref().is_some_and(|task| task.recording)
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
        let session = match Session::start(if voice { "" } else { &q }, voice, wake) {
            Ok(s) => s,
            Err(e) => return notice(e),
        };
        self.cancel_current();
        let b = &mut self.bar;
        b.reset();
        b.return_query = q;
        b.translating = true;
        b.busy = true;
        b.inline = Some(Task {
            session: Some(session),
            recording: voice,
            ..Default::default()
        });
        b.status(
            t(if voice {
                "正在启动听写…"
            } else {
                "处理中…"
            })
            .into(),
        );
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
        if !task.recording && (!confirm || task.label.is_empty()) {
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
        let voice = std::mem::take(&mut task.recording);
        task.label.clear();
        task.details.clear();
        task.expanded = false;
        b.busy = true;
        b.status(
            t(if voice {
                "正在识别…"
            } else {
                "处理中…"
            })
            .into(),
        )
    }
    pub(in crate::platform) unsafe fn task_event(&mut self) {
        if !self.bar.visible {
            return;
        }
        self.sync_query();
        let b = &mut self.bar;
        let Some(task) = b.inline.as_mut() else {
            return;
        };
        let Some(v) = task.session.as_mut().and_then(Session::poll) else {
            return;
        };
        if v["type"] == "recording" {
            if task.recording {
                b.status(t("正在听，请说普通话…").into())
            }
            return;
        }
        task.recording = false;
        if v["type"] == "decoding" {
            b.status(t("正在识别…").into());
            return;
        }
        b.busy = false;
        task.dialog = v["dialog"] == true;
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
                b.leave_task();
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
    if task.recording {
        (back, t("停止听写").into(), Action::Dictate)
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
