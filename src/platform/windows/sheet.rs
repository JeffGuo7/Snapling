//! Small modal panels share the host window class, DPI scaling and exit handling.
use super::*;

pub(super) struct Sheet {
    pub hwnd: HWND,
    pub dpi: i32,
    host: HWND,
    work: RECT,
    _modal: input::Modal,
}

impl Sheet {
    pub unsafe fn new(host: HWND, title: &str, width: i32, height: i32) -> Option<Self> {
        let mut work = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        let mon = MonitorFromPoint(cursor(), MONITOR_DEFAULTTONEAREST);
        if GetMonitorInfoW(mon, &mut work) == 0 {
            return None;
        }
        let r = work.rcWork;
        let (mut x, mut y) = (96, 96);
        GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        let dpi = (x as i32)
            .min((r.right - r.left) * 96 / width)
            .min((r.bottom - r.top) * 96 / height)
            .max(1);
        let h = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            wide("Snapling.Light.1").as_ptr(),
            wide(title).as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            host,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if h.is_null() {
            return None;
        }
        let corner = 2i32;
        DwmSetWindowAttribute(
            h,
            DWMWA_WINDOW_CORNER_PREFERENCE as _,
            (&corner as *const i32).cast(),
            4,
        );
        Some(Self {
            hwnd: h,
            dpi,
            host,
            work: r,
            _modal: input::Modal::begin(),
        })
    }

    pub unsafe fn present(&self, surface: Surface) {
        let h = self.hwnd;
        let r = self.work;
        let (w, height) = (surface.w, surface.h);
        FRAME.set(Some(surface));
        if IsWindowVisible(h) == 0 {
            place(
                h,
                POINT {
                    x: (r.left + r.right - w) / 2,
                    y: (r.top + r.bottom - height) / 2,
                },
                w,
                height,
                0,
            );
            SetForegroundWindow(h);
            SetFocus(h);
        }
        InvalidateRect(h, null(), 0);
        UpdateWindow(h);
    }

    pub unsafe fn next(&self) -> Option<MSG> {
        let mut msg = MSG::default();
        while IsWindowVisible(self.hwnd) != 0 && GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            match msg.message {
                QUIT | TRAY | RESTORE | bar::OPEN if msg.hwnd == self.host => {
                    input::modal_message(self.host, msg.message, msg.lParam);
                    if input::exit_pending() {
                        return None;
                    }
                }
                HIDE | WM_CLOSE => return None,
                SHOW_PANEL | TRANSLATE => continue,
                _ => return Some(msg),
            }
        }
        None
    }
}

impl Drop for Sheet {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
        FRAME.set(None);
    }
}
