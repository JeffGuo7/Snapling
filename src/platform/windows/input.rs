use super::*;
use std::time::Instant;
#[derive(Default)]
struct Gesture {
    down: Option<(POINT, Instant)>,
    double: bool,
    recent: Option<(Instant, usize, POINT, POINT)>,
    eat_up: bool,
}
thread_local! {static MOUSE:RefCell<Gesture>=RefCell::new(Gesture::default());}
pub static ENABLED: AtomicBool = AtomicBool::new(true);
pub static TOOLBAR: AtomicBool = AtomicBool::new(true);
static IN_SETTINGS: AtomicBool = AtomicBool::new(false);
static RESTORE_PENDING: AtomicBool = AtomicBool::new(false);
static EXIT_PENDING: AtomicBool = AtomicBool::new(false);
pub fn exit_pending() -> bool {
    EXIT_PENDING.load(Ordering::Relaxed)
}
// A native modal dialog pumps messages outside the launcher's event loop.
// Keep the tray and explicit shutdown available without reentering App.
pub unsafe fn modal_message(host: HWND, message: u32, event: isize) {
    if message == RESTORE {
        RESTORE_PENDING.store(true, Ordering::Relaxed);
        return;
    }
    let active = GetLastActivePopup(host);
    if active.is_null() || active == host {
        return;
    }
    if message != QUIT {
        if message == TRAY && !matches!(event as u32, WM_RBUTTONUP | WM_LBUTTONUP) {
            return;
        }
        SetForegroundWindow(active);
        if message != TRAY || event as u32 != WM_RBUTTONUP {
            return;
        }
        let menu = CreatePopupMenu();
        AppendMenuW(menu, MF_STRING, 1, wide(t("返回设置")).as_ptr());
        AppendMenuW(menu, MF_STRING, 2, wide(t("退出轻划")).as_ptr());
        let p = cursor();
        let chosen = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            p.x,
            p.y,
            0,
            active,
            null(),
        );
        DestroyMenu(menu);
        if chosen != 2 {
            return;
        }
    }
    EXIT_PENDING.store(true, Ordering::Relaxed);
    PostMessageW(active, WM_CLOSE, 0, 0);
}
pub fn in_settings() -> bool {
    IN_SETTINGS.load(Ordering::Relaxed)
}
pub struct Modal;
impl Modal {
    pub fn begin() -> Self {
        IN_SETTINGS.store(true, Ordering::Relaxed);
        MOUSE.with_borrow_mut(|g| {
            g.recent = None;
            g.down = None;
        });
        Self
    }
}
impl Drop for Modal {
    fn drop(&mut self) {
        IN_SETTINGS.store(false, Ordering::Relaxed);
        let host = HOST.load(Ordering::Relaxed) as HWND;
        if exit_pending() {
            unsafe {
                PostMessageW(host, QUIT, 0, 0);
            }
        } else if RESTORE_PENDING.swap(false, Ordering::Relaxed) {
            unsafe {
                PostMessageW(host, RESTORE, 0, 0);
            }
        }
    }
}
pub static HAS_CARD: AtomicBool = AtomicBool::new(false);
pub static SHOT: AtomicBool = AtomicBool::new(false);
pub static HOST: AtomicUsize = AtomicUsize::new(0);
pub static POPUP: AtomicUsize = AtomicUsize::new(0);
fn near(a: POINT, b: POINT, limit: i32) -> bool {
    a.x.abs_diff(b.x) <= limit as u32 && a.y.abs_diff(b.y) <= limit as u32
}

fn selection_hit(a: POINT, b: POINT, p: POINT) -> bool {
    (a.x.min(b.x) - 64..=a.x.max(b.x) + 64).contains(&p.x)
        && (a.y.min(b.y) - 40..=a.y.max(b.y) + 40).contains(&p.y)
}

use tools::{MiddleAction, middle_action};
pub unsafe extern "system" fn hook(code: i32, msg: usize, data: isize) -> isize {
    unsafe {
        let event = msg as u32;
        if code < 0
            || !matches!(
                event,
                WM_LBUTTONDOWN
                    | WM_LBUTTONUP
                    | WM_MBUTTONDOWN
                    | WM_MBUTTONUP
                    | WM_RBUTTONDOWN
                    | WM_MOUSEWHEEL
            )
        {
            return CallNextHookEx(null_mut(), code, msg, data);
        }
        let p = (*(data as *const MSLLHOOKSTRUCT)).pt;
        let host = HOST.load(Ordering::Relaxed) as HWND;
        let card = POPUP.load(Ordering::Relaxed) as HWND;
        let eat = MOUSE.with_borrow_mut(|g| {
            if event == WM_MBUTTONUP && g.eat_up {
                g.eat_up = false;
                return true;
            }
            if SHOT.load(Ordering::Relaxed) || IN_SETTINGS.load(Ordering::Relaxed) {
                g.recent = None;
                return false;
            }
            let launch = bar::BAR.load(Ordering::Relaxed) as HWND;
            // Decide before the input bar or popup handles outside clicks. This
            // also lets the first middle click work immediately after launch.
            if event == WM_MBUTTONDOWN {
                let modified = [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN]
                    .iter()
                    .any(|&k| GetAsyncKeyState(k as i32) < 0);
                let owner = GetForegroundWindow() as usize;
                let selected = g.recent.take().is_some_and(|(t, w, a, b)| {
                    t.elapsed().as_secs() < 15 && w == owner && selection_hit(a, b, p)
                });
                let action = middle_action(
                    ENABLED.load(Ordering::Relaxed),
                    TOOLBAR.load(Ordering::Relaxed),
                    modified,
                    selected,
                );
                g.eat_up = match action {
                    MiddleAction::Pass => false,
                    MiddleAction::Translate => {
                        PostMessageW(host, TRANSLATE, 1, owner as isize) != 0
                    }
                    MiddleAction::Panel => {
                        PostMessageW(host, SHOW_PANEL, p.x as usize, p.y as isize) != 0
                    }
                };
                return g.eat_up;
            }
            if IsWindowVisible(launch) != 0 {
                g.recent = None;
                let mut bounds = RECT::default();
                GetWindowRect(launch, &mut bounds);
                if !contains(bounds, p) && matches!(event, WM_LBUTTONDOWN | WM_RBUTTONDOWN) {
                    PostMessageW(launch, bar::BLUR, 1, 0);
                }
                return false;
            }
            if HAS_CARD.load(Ordering::Relaxed) {
                let mut r = RECT::default();
                if IsWindowVisible(card) != 0 && GetWindowRect(card, &mut r) != 0 && contains(r, p)
                {
                    if event == WM_MOUSEWHEEL {
                        PostMessageW(
                            host,
                            SCROLL,
                            (*(data as *const MSLLHOOKSTRUCT)).mouseData as usize,
                            (GetAsyncKeyState(VK_CONTROL as i32) < 0) as isize,
                        );
                        return true;
                    }
                    return false;
                }
                if matches!(event, WM_LBUTTONDOWN | WM_RBUTTONDOWN) {
                    // Also cancel the short interval before the card is painted.
                    GEN.fetch_add(1, Ordering::AcqRel);
                    PostMessageW(host, HIDE, 0, 0);
                }
            }
            if !ENABLED.load(Ordering::Relaxed) {
                g.recent = None;
                return false;
            }
            match event {
                WM_LBUTTONDOWN => {
                    g.double = g.down.is_some_and(|(a, t)| {
                        near(a, p, 5) && t.elapsed().as_millis() <= GetDoubleClickTime() as u128
                    });
                    g.down = Some((p, Instant::now()));
                    g.recent = None;
                }
                WM_LBUTTONUP => {
                    if let Some((a, _)) = g.down
                        && (g.double || !near(a, p, 3))
                    {
                        g.recent = Some((Instant::now(), GetForegroundWindow() as usize, a, p));
                    }
                }
                WM_RBUTTONDOWN | WM_MOUSEWHEEL => g.recent = None,
                _ => (),
            }
            false
        });
        if eat {
            1
        } else {
            CallNextHookEx(null_mut(), code, msg, data)
        }
    }
}

#[test]
fn default_middle_click_and_overrides() {
    use MiddleAction::*;
    assert_eq!(
        middle_action(
            ENABLED.load(Ordering::Relaxed),
            TOOLBAR.load(Ordering::Relaxed),
            false,
            false
        ),
        Panel
    );
    assert_eq!(middle_action(true, true, false, true), Translate);
    assert_eq!(middle_action(true, false, false, true), Translate);
    assert_eq!(middle_action(true, false, false, false), Pass);
    assert_eq!(middle_action(false, true, false, true), Pass);
    assert_eq!(middle_action(true, true, true, true), Pass);
    assert_eq!(middle_action(true, true, true, false), Pass);
}

#[test]
fn selected_region_only() {
    let a = POINT { x: -300, y: 80 };
    let b = POINT { x: -685, y: 110 };
    assert!(selection_hit(a, b, POINT { x: -500, y: 100 }));
    assert!(selection_hit(a, a, POINT { x: -298, y: 76 }));
    assert!(!selection_hit(a, b, POINT { x: -500, y: 5 }));
    assert!(!selection_hit(a, b, POINT { x: 12, y: 95 }));
}

// Subscribe only while a selection card is alive. This releases its Esc
// shortcut on Alt+Tab without polling the foreground window while idle.
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
pub struct ForegroundWatch(HWINEVENTHOOK);
impl ForegroundWatch {
    pub fn start() -> Option<Self> {
        unsafe extern "system" fn changed(
            _: HWINEVENTHOOK,
            _: u32,
            _: HWND,
            _: i32,
            _: i32,
            _: u32,
            _: u32,
        ) {
            PostMessageW(HOST.load(Ordering::Relaxed) as _, FOREGROUND, 0, 0);
        }
        let hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                null_mut(),
                Some(changed),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        (!hook.is_null()).then_some(Self(hook))
    }
}
impl Drop for ForegroundWatch {
    fn drop(&mut self) {
        unsafe {
            UnhookWinEvent(self.0);
        }
    }
}
