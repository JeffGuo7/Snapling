//! Windows accessibility objects are created and released on the worker thread.
use std::time::Duration;
use windows::core::Interface;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Miss {
    Empty,
    Unavailable,
    Abandoned,
}
impl Miss {
    pub fn show_panel(self, middle: bool, enabled: bool) -> bool {
        self == Self::Empty && middle && enabled
    }
}

use windows::Win32::{Foundation::POINT, System::Com::*, UI::Accessibility::*};
use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
// Some classic Edit controls expose no UIA TextPattern. Use only the
// documented selection and text messages on this control type.
unsafe fn classic_edit(elem: &IUIAutomationElement) -> Option<String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let h = elem.CurrentNativeWindowHandle().ok()?.0;
    if h.is_null() {
        return None;
    }
    let mut name = [0u16; 32];
    let n = GetClassNameW(h, name.as_mut_ptr(), 32);
    if n != 4
        || !String::from_utf16_lossy(&name[..4]).eq_ignore_ascii_case("Edit")
        || GetWindowLongW(h, GWL_STYLE) & ES_PASSWORD != 0
    {
        return None;
    }
    let send = |msg, w, l| {
        let mut value = 0usize;
        (SendMessageTimeoutW(h, msg, w, l, SMTO_ABORTIFHUNG | SMTO_BLOCK, 120, &mut value) != 0)
            .then_some(value)
    };
    if send(0xd2, 0, 0)? != 0 {
        return None;
    } // EM_GETPASSWORDCHAR
    let sel = send(0xb0, 0, 0)?;
    if sel as u32 == u32::MAX {
        return None;
    }
    let (start, end) = (sel & 65535, (sel >> 16) & 65535);
    if end <= start {
        return Some(String::new());
    }
    let mut buf = vec![0u16; end + 1];
    if send(WM_GETTEXT, buf.len(), buf.as_mut_ptr() as isize)? < end || send(0xb0, 0, 0)? != sel {
        return None;
    }
    let value = String::from_utf16_lossy(&buf[start..end]).trim().to_owned();
    Some(value)
}

unsafe fn read_range(elem: &IUIAutomationElement) -> Option<String> {
    unsafe {
        if elem.CurrentIsPassword().ok()?.as_bool() {
            return None;
        }
        let Ok(p) = elem.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) else {
            return classic_edit(elem);
        };
        let ranges = p.GetSelection().ok()?;
        if ranges.Length().ok()? < 1 {
            return Some(String::new());
        }
        let s = ranges.GetElement(0).ok()?.GetText(4097).ok()?.to_string();
        let s = s.trim();
        Some(s.to_owned())
    }
}
unsafe fn wake_browser(h: windows_sys::Win32::Foundation::HWND) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let render = FindWindowExW(
        h,
        std::ptr::null_mut(),
        crate::platform::draw::wide("Chrome_RenderWidgetHostHWND").as_ptr(),
        std::ptr::null(),
    );
    if render.is_null() {
        return false;
    }
    let mut result = 0usize;
    SendMessageTimeoutW(
        render,
        WM_GETOBJECT,
        0,
        -4,
        SMTO_ABORTIFHUNG | SMTO_BLOCK,
        120,
        &mut result,
    );
    true
}
// Empty is positive evidence from a text control. A failed accessibility
// call, password control or unsupported format must not open an active window.
enum Probe {
    Text(String),
    Empty,
    Unknown,
    Protected,
}

unsafe fn selection(u: &IUIAutomation, pt: POINT, owner: usize, stop: impl Fn() -> bool) -> Probe {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, WindowFromPoint};
    if stop() {
        return Probe::Unknown;
    }
    let mut found = Probe::Unknown;
    let mut probe = |elem: &IUIAutomationElement| {
        if stop() {
            return Some(Probe::Unknown);
        }
        if elem.CurrentIsPassword().is_ok_and(|b| b.as_bool()) {
            return Some(Probe::Protected);
        }
        if let Some(s) = read_range(elem) {
            if !s.is_empty() {
                return Some(Probe::Text(s));
            }
            found = Probe::Empty;
        }
        None
    };
    if let Ok(f) = u.GetFocusedElement()
        && let Some(hit) = probe(&f)
    {
        return hit;
    }
    // The keyboard shortcut can be pressed while the pointer hovers a
    // completely different application. Never translate its old selection.
    let under = WindowFromPoint(windows_sys::Win32::Foundation::POINT { x: pt.x, y: pt.y });
    if under.is_null() || GetAncestor(under, GA_ROOT) as usize != owner {
        return found;
    }
    if let (Ok(mut cur), Ok(walker)) = (u.ElementFromPoint(pt), u.ControlViewWalker()) {
        for _ in 0..8 {
            if stop() {
                break;
            }
            if let Ok(h) = cur.CurrentNativeWindowHandle()
                && !h.0.is_null()
                && GetAncestor(h.0, GA_ROOT) as usize != owner
            {
                break;
            }
            if let Some(hit) = probe(&cur) {
                return hit;
            }
            let Ok(parent) = walker.GetParentElement(&cur) else {
                break;
            };
            cur = parent;
        }
    }
    found
}

#[derive(Default)]
pub struct Selection(Option<IUIAutomation>);
impl Selection {
    pub fn active(&self) -> bool {
        self.0.is_some()
    }
    pub fn read(
        &mut self,
        owner: usize,
        hwnd: usize,
        x: i32,
        y: i32,
        stale: impl Fn() -> bool,
    ) -> Result<String, Miss> {
        let pt = POINT { x, y };
        unsafe {
            let abandoned = || stale() || owner == 0 || GetForegroundWindow() as usize != owner;
            if abandoned() {
                return Err(Miss::Abandoned);
            }
            if self.0.is_none() {
                self.0 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok();
                if let Some(ui) = &self.0
                    && let Ok(limits) = ui.cast::<IUIAutomation2>()
                {
                    let _ = limits.SetConnectionTimeout(750);
                    let _ = limits.SetTransactionTimeout(1000);
                }
            }
            let ui = &self.0;
            let chromium = wake_browser(owner as _);
            let inspect = || {
                ui.as_ref()
                    .map_or(Probe::Unknown, |u| selection(u, pt, owner, abandoned))
            };
            let mut hit = inspect();
            if chromium && matches!(hit, Probe::Unknown | Probe::Empty) && !abandoned() {
                std::thread::sleep(Duration::from_millis(80));
                if abandoned() {
                    return Err(Miss::Abandoned);
                }
                hit = inspect();
            }
            if abandoned() {
                return Err(Miss::Abandoned);
            }
            let result = match hit {
                Probe::Text(s) => Ok(s),
                Probe::Protected => Err(Miss::Unavailable),
                other => crate::platform::compat::selected(owner, hwnd, abandoned).ok_or(
                    if matches!(other, Probe::Empty) {
                        Miss::Empty
                    } else {
                        Miss::Unavailable
                    },
                ),
            };
            if abandoned() {
                Err(Miss::Abandoned)
            } else {
                result
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::draw::wide;
    use std::ptr::null_mut;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    #[test]
    fn only_an_empty_selection_can_open_a_panel() {
        assert!(Miss::Empty.show_panel(true, true));
        assert!(!Miss::Empty.show_panel(true, false));
        assert!(!Miss::Empty.show_panel(false, true));
        for reason in [Miss::Abandoned, Miss::Unavailable] {
            assert!(!reason.show_panel(true, true));
        }
    }

    #[test]
    fn native_selection() {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let ui: IUIAutomation =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).unwrap();
            for pass in [false, true] {
                let h = CreateWindowExW(
                    0,
                    wide("EDIT").as_ptr(),
                    wide("Copy Settings").as_ptr(),
                    WS_POPUP | ES_NOHIDESEL as u32 | if pass { ES_PASSWORD as u32 } else { 0 },
                    0,
                    0,
                    300,
                    40,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                );
                assert!(!h.is_null());
                SendMessageW(h, 0xb1, 5, 13);
                let elem = ui
                    .ElementFromHandle(windows::Win32::Foundation::HWND(h))
                    .unwrap();
                assert_eq!(
                    read_range(&elem).as_deref(),
                    if pass { None } else { Some("Settings") }
                );
                SendMessageW(h, 0xb1, 0, 0);
                assert_eq!(
                    read_range(&elem).as_deref(),
                    if pass { None } else { Some("") }
                );
                DestroyWindow(h);
            }
            drop(ui);
            CoUninitialize();
        }
    }
}

#[cfg(test)]
#[test]
#[ignore = "optional browser UIA diagnostic with a dedicated fixture window"]
fn browser_selection() {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let h = std::env::var("SNAPLING_FIXTURE")
            .unwrap()
            .parse::<usize>()
            .unwrap() as *mut std::ffi::c_void;
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
        let u: IUIAutomation =
            CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).unwrap();
        let mut title = [0u16; 256];
        let len = GetWindowTextW(h, title.as_mut_ptr(), 256);
        assert!(String::from_utf16_lossy(&title[..len as usize]).contains("SnaplingFixture"));
        wake_browser(h);
        std::thread::sleep(Duration::from_millis(300));
        let elem = u
            .ElementFromHandle(windows::Win32::Foundation::HWND(h))
            .unwrap();
        let mut result = None;
        for _ in 0..5 {
            let items = elem
                .FindAll(TreeScope_Descendants, &u.CreateTrueCondition().unwrap())
                .unwrap();

            for i in 0..items.Length().unwrap() {
                let item = items.GetElement(i).unwrap();
                if item.CurrentControlType().ok() == Some(UIA_DocumentControlTypeId) {
                    result = read_range(&item);
                    if result.is_some() {
                        break;
                    }
                }
            }
            if result.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(130));
        }
        if result.as_deref() == Some("Selected sample text") {
            std::fs::write("target/edge-selection-ok", "passed").unwrap();
        } else {
            assert!(crate::platform::compat::is_browser(h));
            eprintln!("UIA unavailable, desktop application uses browser compatibility mode");
        }
        drop(elem);
        drop(u);
        CoUninitialize()
    }
}
