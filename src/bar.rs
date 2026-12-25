use super::*;
use windows_sys::Win32::UI::{
    Controls::{EM_EMPTYUNDOBUFFER, EM_REPLACESEL, EM_SETLIMITTEXT, EM_SETSEL},
    Input::Ime::*,
};

pub static BAR: AtomicUsize = AtomicUsize::new(0);
pub const OPEN: u32 = WM_APP + 8;
pub const CHANGED: u32 = WM_APP + 9;
pub const BLUR: u32 = WM_APP + 10;

pub fn draw_exit(s: &Surface, bounds: RECT, dpi: i32, hover: bool) {
    let z = |n: i32| (n * dpi + 48) / 96;
    let divider = bounds.left - z(5);
    s.fill(
        rect(
            divider,
            (bounds.top + bounds.bottom) / 2 - z(9),
            z(1),
            z(18),
        ),
        color(0xe2e9e9),
    );
    if hover {
        s.rounded(bounds, z(7), color(0xffefed));
    }
    s.label(
        "退出",
        bounds,
        z(13),
        if hover { color(0xba3836) } else { MUTED },
        false,
    );
}

pub unsafe fn logo(s: &Surface, x: i32, y: i32, size: i32) {
    let icon = LoadImageW(
        GetModuleHandleW(null()),
        1 as _,
        IMAGE_ICON,
        size,
        size,
        LR_DEFAULTCOLOR,
    );
    if !icon.is_null() {
        DrawIconEx(s.dc, x, y, icon, size, size, 0, null_mut(), DI_NORMAL);
        DestroyIcon(icon);
    }
}

fn single_line(s: &str) -> String {
    s.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

unsafe extern "system" fn edit_proc(
    h: HWND,
    m: u32,
    w: usize,
    l: isize,
    _sub: usize,
    _data: usize,
) -> isize {
    if m == WM_PASTE {
        if let Some(text) = clip_read(h) {
            let value = wide(&single_line(&text));
            SendMessageW(h, EM_REPLACESEL, 1, value.as_ptr() as _);
        }
        return 0;
    }
    if m == WM_CHAR && w == 1 {
        SendMessageW(h, EM_SETSEL, 0, -1);
        return 0;
    }
    let result = DefSubclassProc(h, m, w, l);
    if matches!(m, WM_SETFOCUS | WM_KILLFOCUS | WM_IME_ENDCOMPOSITION) {
        InvalidateRect(h, null(), 1);
    }
    if m == WM_PAINT && GetWindowTextLengthW(h) == 0 && !composing(h) {
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        r.left = 4;
        let dc = GetDC(h);
        let old = SelectObject(dc, SendMessageW(h, WM_GETFONT, 0, 0) as _);
        SetTextColor(dc, color(0x8a959f));
        SetBkMode(dc, TRANSPARENT as _);
        DrawTextW(
            dc,
            wide("输入或粘贴文字").as_ptr(),
            -1,
            &mut r,
            DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
        );
        SelectObject(dc, old);
        ReleaseDC(h, dc);
    }
    result
}
pub unsafe fn composing(h: HWND) -> bool {
    let ctx = ImmGetContext(h);
    if ctx.is_null() {
        return false;
    }
    let active = ImmGetCompositionStringW(ctx, GCS_COMPSTR, null_mut(), 0) > 0;
    ImmReleaseContext(h, ctx);
    active
}

#[derive(Default)]
pub struct Bar {
    pub hwnd: HWND,
    pub edit: HWND,
    pub visible: bool,
    font: HFONT,
    origin: POINT,
    width: i32,
    dpi: i32,
    pub action: RECT,
    pub shot: RECT,
    exit: RECT,
    models: RECT,
    pub busy: bool,
    pub valid: bool,
    pub body: String,
    pub copied: bool,
    pub scroll: i32,
    max_scroll: i32,
    pub hover: u8,
}
impl Bar {
    pub unsafe fn create(hwnd: HWND) -> Option<Self> {
        if hwnd.is_null() {
            return None;
        }
        BAR.store(hwnd as usize, Ordering::Relaxed);
        let edit = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            null(),
            WS_VISIBLE | WS_CHILD | ES_AUTOHSCROLL as u32,
            0,
            0,
            1,
            1,
            hwnd,
            11 as _,
            GetModuleHandleW(null()),
            null_mut(),
        );
        if edit.is_null() || SetWindowSubclass(edit, Some(edit_proc), 1, 0) == 0 {
            return None;
        }
        SendMessageW(edit, EM_SETLIMITTEXT, 8194, 0);
        Some(Self {
            hwnd,
            edit,
            ..Self::default()
        })
    }
    pub unsafe fn read(&self) -> String {
        let mut text = vec![0; 8195];
        let len = GetWindowTextW(self.edit, text.as_mut_ptr(), text.len() as _);
        String::from_utf16_lossy(&text[..len as usize])
            .trim()
            .to_owned()
    }
    pub fn reset(&mut self) {
        self.busy = false;
        self.body.clear();
        self.valid = false;
        self.copied = false;
        self.scroll = 0;
        self.max_scroll = 0;
    }
    pub unsafe fn close(&mut self) {
        if !self.visible {
            return;
        }
        self.visible = false;
        ShowWindow(self.hwnd, SW_HIDE);
        SetWindowTextW(self.edit, wide("").as_ptr());
        SendMessageW(self.edit, EM_EMPTYUNDOBUFFER, 0, 0);
        self.reset();
        self.hover = 0;
    }
    pub unsafe fn open(&mut self) {
        let monitor = MonitorFromPoint(cursor(), MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        GetMonitorInfoW(monitor, &mut info);
        let (mut dx, mut dy) = (96, 96);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        self.dpi = (dx as i32).clamp(96, 288);
        let scale = self.dpi;
        let z = |n: i32| (n * scale + 48) / 96;
        let a = info.rcWork;
        self.width = z(584).min(a.right - a.left - z(20));
        self.origin = POINT {
            x: (a.right + a.left - self.width) / 2,
            y: a.top + (a.bottom - a.top - z(66)) / 3,
        };
        self.action = rect(self.width - z(271), z(14), z(73), z(38));
        self.shot = rect(self.width - z(192), z(14), z(74), z(38));
        self.models = rect(self.width - z(115), z(15), z(48), z(36));
        self.exit = rect(self.width - z(55), z(15), z(46), z(36));
        let newfont = CreateFontW(
            -z(18),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET as _,
            0,
            0,
            CLEARTYPE_QUALITY as _,
            0,
            wide("Microsoft YaHei UI").as_ptr(),
        );
        SendMessageW(self.edit, WM_SETFONT, newfont as usize, 0);
        if !self.font.is_null() {
            DeleteObject(self.font);
        }
        self.font = newfont;
        SetWindowPos(
            self.edit,
            null_mut(),
            z(62),
            z(21),
            (self.action.left - z(74)).max(1),
            z(27),
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        self.visible = true;
        self.paint();
        SetForegroundWindow(self.hwnd);
        SetFocus(self.edit);
        InvalidateRect(self.edit, null(), 1);
        UpdateWindow(self.edit);
    }
    pub fn hit(&self, p: POINT) -> u8 {
        if contains(self.action, p) {
            1
        } else if contains(self.shot, p) {
            2
        } else if contains(self.exit, p) {
            3
        } else if contains(self.models, p) {
            4
        } else {
            0
        }
    }
    pub unsafe fn paint(&mut self) {
        if !self.visible {
            return;
        }
        let dpi = self.dpi;
        let z = |n: i32| (n * dpi + 48) / 96;
        let w = self.width;
        let row = z(66);
        let pad = z(22);
        let textw = w - 2 * pad;
        let flags = DT_WORDBREAK | DT_EXTERNALLEADING;
        let mut height = 0;
        if !self.body.is_empty() {
            let Some(tmp) = Surface::new(1, 1, None) else {
                return;
            };
            height = tmp
                .text(
                    &self.body,
                    rect(0, 0, textw, 0),
                    z(17),
                    false,
                    DARK,
                    flags | DT_CALCRECT,
                )
                .max(z(24));
        }
        let show = height.min(z(220));
        self.max_scroll = height - show;
        self.scroll = self.scroll.clamp(0, self.max_scroll);
        let h = row + if show > 0 { show + z(34) } else { 0 };
        let Some(s) = Surface::new(w, h, None) else {
            return;
        };
        s.fill(rect(0, 0, w, h), WHITE);
        logo(&s, z(16), z(15), z(36));
        draw_exit(&s, self.exit, dpi, self.hover == 3);
        if self.hover == 4 {
            s.rounded(self.models, z(7), MINT);
        }
        s.label(
            "模型",
            self.models,
            z(14),
            if self.hover == 4 { TEAL } else { DARK },
            false,
        );
        let primary = if self.busy {
            "翻译中"
        } else if self.copied {
            "已复制"
        } else if self.valid {
            "复制"
        } else {
            "翻译"
        };
        s.rounded(
            self.action,
            z(9),
            if self.hover == 1 {
                color(0xbdece4)
            } else {
                color(0xe3f6f2)
            },
        );
        let mut label = self.action;
        if !self.busy && !self.copied {
            label.right -= z(18);
            let x = self.action.left + z(48);
            let y = z(35);
            let pen = CreatePen(PS_SOLID, z(1).max(2), TEAL);
            let prev = SelectObject(s.dc, pen);
            let points = [
                POINT {
                    x: x + z(10),
                    y: y - z(6),
                },
                POINT { x: x + z(10), y },
                POINT { x, y },
            ];
            Polyline(s.dc, points.as_ptr(), 3);
            let arrow = [
                POINT {
                    x: x + z(4),
                    y: y - z(4),
                },
                POINT { x, y },
                POINT {
                    x: x + z(4),
                    y: y + z(4),
                },
            ];
            Polyline(s.dc, arrow.as_ptr(), 3);
            SelectObject(s.dc, prev);
            DeleteObject(pen);
        }
        s.label(primary, label, z(14), TEAL, true);
        if self.hover == 2 {
            s.rounded(self.shot, z(9), color(0xf1f5f6))
        }
        let x = self.shot.left;
        let line = z(2);
        let ink = if self.hover == 2 { TEAL } else { DARK };
        for (dx, dy, sx, sy) in [
            (10, 25, 1, 1),
            (26, 25, -1, 1),
            (10, 41, 1, -1),
            (26, 41, -1, -1),
        ] {
            let left = x + z(dx) - if sx < 0 { line } else { 0 };
            let top = z(dy) - if sy < 0 { line } else { 0 };
            s.fill(
                rect(left.min(left + sx * z(4)), top, z(4) + line, line),
                ink,
            );
            s.fill(rect(left, top.min(top + sy * z(4)), line, z(4) + line), ink);
        }
        s.rounded(rect(x + z(16), z(31), z(4), z(4)), z(2), ink);
        s.label(
            "截图",
            rect(x + z(30), z(14), z(39), z(38)),
            z(14),
            ink,
            false,
        );
        if show > 0 {
            s.fill(rect(pad, row, textw, 1), color(0xe4ecec));
            let top = row + z(16);
            let old = SaveDC(s.dc);
            IntersectClipRect(s.dc, pad, top, pad + textw, top + show);
            s.text(
                &self.body,
                rect(pad, top - self.scroll, textw, height + z(4)),
                z(17),
                false,
                if self.valid { DARK } else { MUTED },
                flags,
            );
            RestoreDC(s.dc, old);
            if self.max_scroll > 0 {
                let thumb = (show * show / height).max(z(15));
                s.rounded(
                    rect(
                        w - z(10),
                        top + self.scroll * (show - thumb) / self.max_scroll,
                        z(3),
                        thumb,
                    ),
                    z(2),
                    color(0xb7c7ca),
                );
            }
        }
        FRAME.set(Some(s));
        SetWindowPos(
            self.hwnd,
            HWND_TOPMOST,
            self.origin.x,
            self.origin.y,
            w,
            h,
            SWP_SHOWWINDOW
                | if IsWindowVisible(self.hwnd) == 0 {
                    0
                } else {
                    SWP_NOACTIVATE
                },
        );
        InvalidateRect(self.hwnd, null(), 0);
        UpdateWindow(self.hwnd);
    }
}

impl App {
    pub unsafe fn open_bar(&mut self) {
        self.hide();
        self.bar.open();
    }
    pub unsafe fn submit(&mut self) {
        let b = &mut self.bar;
        if !b.visible || b.busy {
            return;
        }
        if b.valid {
            b.copied = copy_text(self.host, &b.body);
            if !b.copied {
                notice("剪贴板被占用，请重试。")
            }
            b.paint();
            return;
        }
        let src = b.read();
        if src.is_empty() {
            SetFocus(b.edit);
            return;
        }
        b.reset();
        b.busy = true;
        b.paint();
        let id = GEN.fetch_add(1, Ordering::AcqRel) + 1;
        self.queue(Job {
            id,
            x: 0,
            y: 0,
            owner: 0,
            given: Some(src),
            allow_copy: false,
        });
        SetTimer(self.host, 2, 35000, None);
    }
}

#[test]
fn paste_lines() {
    assert_eq!(single_line("  Hello\r\nworld!\n\n"), "Hello world!");
}
