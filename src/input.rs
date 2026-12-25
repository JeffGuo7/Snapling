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
pub static TOOLBAR: AtomicBool = AtomicBool::new(false);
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
            if SHOT.load(Ordering::Relaxed) {
                g.recent = None;
                return false;
            }
            let launch = bar::BAR.load(Ordering::Relaxed) as HWND;
            if IsWindowVisible(launch) != 0 {
                g.recent = None;
                let mut bounds = RECT::default();
                GetWindowRect(launch, &mut bounds);
                if !contains(bounds, p)
                    && matches!(event, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN)
                {
                    PostMessageW(launch, bar::BLUR, 1, 0);
                }
                return false;
            }
            if IsWindowVisible(card) != 0 {
                let mut r = RECT::default();
                GetWindowRect(card, &mut r);
                if contains(r, p) {
                    if event == WM_MOUSEWHEEL {
                        PostMessageW(
                            host,
                            SCROLL,
                            (*(data as *const MSLLHOOKSTRUCT)).mouseData as usize,
                            0,
                        );
                        return true;
                    }
                    return false;
                }
                if matches!(event, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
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
                WM_MBUTTONDOWN => {
                    if [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN]
                        .iter()
                        .any(|&k| GetAsyncKeyState(k as i32) < 0)
                    {
                        return false;
                    }
                    let owner = GetForegroundWindow() as usize;
                    // Default to preserving the browser's link and tab actions.
                    let likely = g.recent.take().is_some_and(|(t, w, a, b)| {
                        t.elapsed().as_secs() < 15 && w == owner && selection_hit(a, b, p)
                    });
                    if !likely && !TOOLBAR.load(Ordering::Relaxed) {
                        return false;
                    }
                    g.eat_up = PostMessageW(host, TRANSLATE, likely as usize, owner as isize) != 0;
                    return g.eat_up;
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
fn selected_region_only() {
    let a = POINT { x: -300, y: 80 };
    let b = POINT { x: -685, y: 110 };
    assert!(selection_hit(a, b, POINT { x: -500, y: 100 }));
    assert!(selection_hit(a, a, POINT { x: -298, y: 76 }));
    assert!(!selection_hit(a, b, POINT { x: -500, y: 5 }));
    assert!(!selection_hit(a, b, POINT { x: 12, y: 95 }));
}
