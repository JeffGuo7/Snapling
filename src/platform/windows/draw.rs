use super::*;
use windows_sys::Win32::System::{DataExchange::*, Memory::*};
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
pub fn contains(r: RECT, p: POINT) -> bool {
    p.x >= r.left && p.y >= r.top && p.x < r.right && p.y < r.bottom
}
pub const fn color(hex: u32) -> u32 {
    (hex & 255) << 16 | hex & 0xff00 | (hex >> 16) & 255
}
pub const DARK: u32 = color(0x172739);
pub const MUTED: u32 = color(0x586c7d);
pub const HAIRLINE: u32 = color(0xe1e9ec);
pub const SOFT: u32 = color(0xf6f9fa);

#[derive(Default)]
pub struct Controls {
    zones: Vec<(RECT, Action)>,
    pub hover: Action,
}
impl Controls {
    pub fn clear(&mut self) {
        self.zones.clear()
    }
    pub fn add(&mut self, r: RECT, a: Action) {
        self.zones.push((r, a));
    }
    pub unsafe fn track(&mut self, h: HWND, hit: Action) -> bool {
        if hit == self.hover {
            return false;
        }
        if self.hover == Action::None {
            TrackMouseEvent(&mut TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                dwFlags: TME_LEAVE,
                hwndTrack: h,
                dwHoverTime: 0,
            });
        }
        self.hover = hit;
        true
    }
    pub fn hit(&self, p: POINT) -> Action {
        self.zones
            .iter()
            .find(|(r, _)| contains(*r, p))
            .map(|(_, a)| *a)
            .unwrap_or_default()
    }
    pub fn button(&mut self, s: &Surface, r: RECT, a: Action, text: &str, px: i32) {
        self.add(r, a);
        let on = self.hover == a;
        let primary = matches!(
            a,
            Action::Copy
                | Action::Submit
                | Action::Approve
                | Action::Dictate
                | Action::Paste
                | Action::Retry
                | Action::Install
        );
        let (bg, fg) = match (primary, on, a) {
            (true, true, _) => (Some(color(0x06645d)), WHITE),
            (true, _, _) => (Some(TEAL), WHITE),
            (_, true, Action::Exit) => (Some(color(0xffeeed)), color(0xab322c)),
            (_, true, _) => (Some(MINT), TEAL),
            _ => (None, MUTED),
        };
        if let Some(c) = bg {
            s.rounded(r, px / 2, c)
        }
        s.label(text, r, px, fg, primary);
    }
}
pub fn near_cursor(work: RECT, p: POINT, w: i32, h: i32, margin: i32) -> POINT {
    let left = work.left + margin;
    let top = work.top + margin;
    let bottom = work.bottom - h - margin;
    let below = p.y + 2 * margin;
    let above = p.y - h - 2 * margin;
    let y = if below <= bottom { below } else { above };
    POINT {
        x: (p.x - 3 * margin).clamp(left, (work.right - w - margin).max(left)),
        y: y.clamp(top, bottom.max(top)),
    }
}

pub const TEAL: u32 = color(0x087c71);
pub const WHITE: u32 = 0xffffff;

pub const MINT: u32 = color(0xe2f6f0);

// The UI thread exclusively owns the cache. 0 is a font, positive IDs are ICON resources.
struct Resource((u16, i32, bool, locale::Language), HGDIOBJ);
impl Drop for Resource {
    fn drop(&mut self) {
        unsafe {
            if self.0.0 == 0 {
                DeleteObject(self.1);
            } else {
                DestroyIcon(self.1);
            }
        }
    }
}
thread_local! {
    static CACHE:RefCell<Vec<Resource>>=const{RefCell::new(Vec::new())};
}
fn cached(key: (u16, i32, bool), load: impl FnOnce() -> HGDIOBJ) -> HGDIOBJ {
    let key = (
        key.0,
        key.1,
        key.2,
        if key.0 == 0 {
            locale::ui()
        } else {
            locale::Language::Zh
        },
    );
    CACHE.with_borrow_mut(|cache| {
        if let Some(found) = cache.iter().find(|v| v.0 == key) {
            return found.1;
        }
        let handle = load();
        if !handle.is_null() {
            if cache.len() >= 40 {
                cache.remove(0);
            }
            cache.push(Resource(key, handle));
        }
        handle
    })
}

#[derive(Default)]
pub struct Wheel(i32);
impl Wheel {
    // Accumulate precision-wheel fractions. One detent is 120 units on Windows.
    pub fn delta(&mut self, raw: i32, units: i32) -> i32 {
        self.0 -= raw * units;
        let steps = self.0 / 120;
        self.0 %= 120;
        steps
    }
}

pub unsafe fn place(hwnd: HWND, p: POINT, w: i32, h: i32, flags: u32) {
    let mut old = RECT::default();
    if IsWindowVisible(hwnd) != 0
        && GetWindowRect(hwnd, &mut old) != 0
        && old.left == p.x
        && old.top == p.y
        && old.right == p.x + w
        && old.bottom == p.y + h
    {
        return;
    }
    SetWindowPos(hwnd, HWND_TOPMOST, p.x, p.y, w, h, SWP_SHOWWINDOW | flags);
}

pub struct Surface {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    pub w: i32,
    pub h: i32,
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}
impl Surface {
    pub fn new(w: i32, h: i32, screen: Option<POINT>) -> Option<Self> {
        unsafe {
            if w < 1 || h < 1 {
                return None;
            }
            let src = GetDC(null_mut());
            let dc = CreateCompatibleDC(src);
            // Draw directly into 32-bit pixels to avoid per-control format conversions.
            let mut bmp = null_mut();
            if screen.is_none() {
                let info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: 40,
                        biWidth: w,
                        biHeight: -h,
                        biPlanes: 1,
                        biBitCount: 32,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut data = null_mut();
                bmp = CreateDIBSection(src, &info, DIB_RGB_COLORS, &mut data, null_mut(), 0);
            }
            if bmp.is_null() {
                bmp = CreateCompatibleBitmap(src, w, h);
            }
            let old = SelectObject(dc, bmp);
            let mut ok = !old.is_null() && !bmp.is_null() && !dc.is_null();
            if let Some(p) = screen {
                ok = ok && BitBlt(dc, 0, 0, w, h, src, p.x, p.y, SRCCOPY | CAPTUREBLT) != 0
            }
            ReleaseDC(null_mut(), src);
            SetBkMode(dc, TRANSPARENT as _);
            let s = Self { dc, bmp, old, w, h };
            ok.then_some(s)
        }
    }
    pub fn frame(w: i32, h: i32) -> Option<Self> {
        FRAME
            .with_borrow_mut(|f| {
                if f.as_ref().is_some_and(|s| s.w == w && s.h == h) {
                    f.take()
                } else {
                    None
                }
            })
            .or_else(|| Self::new(w, h, None))
    }
    pub fn icon(&self, id: u16, x: i32, y: i32, size: i32) {
        unsafe {
            let icon = cached((id, size, false), || {
                LoadImageW(
                    GetModuleHandleW(null()),
                    id as usize as _,
                    IMAGE_ICON,
                    size,
                    size,
                    LR_DEFAULTCOLOR,
                )
            });
            if !icon.is_null() {
                DrawIconEx(self.dc, x, y, icon, size, size, 0, null_mut(), DI_NORMAL);
            }
        }
    }
    pub fn blit(&self, other: &Surface, r: RECT) {
        unsafe {
            BitBlt(
                self.dc,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                other.dc,
                r.left,
                r.top,
                SRCCOPY,
            );
        }
    }
    pub fn fill(&self, r: RECT, c: u32) {
        unsafe {
            let b = CreateSolidBrush(c);
            FillRect(self.dc, &r, b);
            DeleteObject(b);
        }
    }
    pub fn rounded(&self, r: RECT, rad: i32, c: u32) {
        if smooth::rounded(self.dc, r, rad, c) {
            return;
        }
        unsafe {
            let b = CreateSolidBrush(c);
            let prev = SelectObject(self.dc, b);
            let pen = SelectObject(self.dc, GetStockObject(NULL_PEN));
            RoundRect(
                self.dc,
                r.left,
                r.top,
                r.right + 1,
                r.bottom + 1,
                rad * 2,
                rad * 2,
            );
            SelectObject(self.dc, pen);
            SelectObject(self.dc, prev);
            DeleteObject(b);
        }
    }
    pub fn border(&self, r: RECT, c: u32) {
        unsafe {
            let b = CreateSolidBrush(c);
            FrameRect(self.dc, &r, b);
            DeleteObject(b);
        }
    }
    pub fn text(&self, s: &str, mut r: RECT, px: i32, bold: bool, c: u32, flags: u32) -> i32 {
        self.draw_text(s, &mut r, px, bold, c, flags)
    }
    pub fn measure(&self, s: &str, px: i32, bold: bool, width: i32, flags: u32) -> RECT {
        let mut r = rect(0, 0, width, 0);
        self.draw_text(s, &mut r, px, bold, 0, flags | DT_CALCRECT);
        r
    }
    fn draw_text(&self, s: &str, r: &mut RECT, px: i32, bold: bool, c: u32, flags: u32) -> i32 {
        unsafe {
            let font = cached((0, px, bold), || {
                CreateFontW(
                    -px,
                    0,
                    0,
                    0,
                    if bold { 600 } else { 400 },
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET as _,
                    0,
                    0,
                    CLEARTYPE_QUALITY as _,
                    0,
                    wide(locale::ui().font()).as_ptr(),
                )
            });
            let old = SelectObject(self.dc, font);
            let text = wide(s);
            if flags & DT_SINGLELINE != 0
                && flags & DT_VCENTER != 0
                && flags & DT_CALCRECT == 0
                && smooth::label(self.dc, &text, *r, c, (px, bold), flags & DT_CENTER != 0)
            {
                SelectObject(self.dc, old);
                return r.bottom - r.top;
            }
            SetTextColor(self.dc, c);
            let n = DrawTextW(
                self.dc,
                text.as_ptr(),
                -1,
                r,
                flags | DT_NOPREFIX | DT_EDITCONTROL,
            );
            SelectObject(self.dc, old);
            if flags & DT_CALCRECT != 0 {
                r.bottom - r.top
            } else {
                n
            }
        }
    }
    pub fn stroke(&self, points: &[(i32, i32)], width: i32, ink: u32) {
        if smooth::stroke(self.dc, points, width, ink) {
            return;
        }
        let data: Vec<_> = points.iter().map(|&(x, y)| POINT { x, y }).collect();
        unsafe {
            let pen = CreatePen(PS_SOLID, width, ink);
            let old = SelectObject(self.dc, pen);
            Polyline(self.dc, data.as_ptr(), data.len() as i32);
            SelectObject(self.dc, old);
            DeleteObject(pen);
        }
    }
    pub fn close_button(&self, buttons: &mut Controls, r: RECT) {
        buttons.add(r, Action::Dismiss);
        let k = (r.right - r.left) / 6;
        let x = (r.left + r.right) / 2;
        let y = (r.top + r.bottom) / 2;
        if buttons.hover == Action::Dismiss {
            self.rounded(r, k, SOFT)
        }
        for d in [k, -k] {
            self.stroke(&[(x - d, y - k), (x + d, y + k)], (k / 3).max(2), MUTED)
        }
    }
    pub fn paragraph(&self, text: &str, r: RECT, size: i32, full: i32, scroll: &mut i32) -> i32 {
        let flags = DT_WORDBREAK | DT_EXTERNALLEADING;
        let full = full.max(size * 3 / 2);
        let shown = full.min(r.bottom - r.top).max(1);
        let max = (full - shown).max(0);
        *scroll = (*scroll).clamp(0, max);
        unsafe {
            let saved = SaveDC(self.dc);
            IntersectClipRect(self.dc, r.left, r.top, r.right, r.top + shown);
            self.text(
                text,
                rect(r.left, r.top - *scroll, r.right - r.left, full + size),
                size,
                false,
                DARK,
                flags,
            );
            RestoreDC(self.dc, saved);
        }
        if max > 0 {
            let thumb = (shown * shown / full).max(size).min(shown);
            self.rounded(
                rect(
                    self.w - size / 2,
                    r.top + *scroll * (shown - thumb) / max,
                    (size / 5).max(2),
                    thumb,
                ),
                size / 8,
                color(0x9fb3b5),
            )
        }
        max
    }
    pub fn label(&self, s: &str, r: RECT, size: i32, c: u32, bold: bool) {
        self.text(s, r, size, bold, c, DT_SINGLELINE | DT_VCENTER | DT_CENTER);
    }
    pub fn pixels(&self, r: RECT) -> Option<Vec<u8>> {
        unsafe {
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let tmp = Self::new(w, h, None)?;
            if BitBlt(tmp.dc, 0, 0, w, h, self.dc, r.left, r.top, SRCCOPY) == 0 {
                return None;
            }
            tmp.read_pixels(vec![0u8; w as usize * h as usize * 4])
        }
    }
    // Consume this temporary surface so GetDIBits can safely deselect it.
    pub fn read_pixels(self, mut buf: Vec<u8>) -> Option<Vec<u8>> {
        let (w, h) = (self.w, self.h);
        if buf.len() != w as usize * h as usize * 4 {
            return None;
        }
        unsafe {
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: 40,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            SelectObject(self.dc, self.old);
            if GetDIBits(
                self.dc,
                self.bmp,
                0,
                h as _,
                buf.as_mut_ptr().cast(),
                &mut info,
                DIB_RGB_COLORS,
            ) != h
            {
                return None;
            }
            for p in buf.as_chunks_mut::<4>().0 {
                p[3] = 255;
            }
            Some(buf)
        }
    }
}
pub fn save_png(path: &std::path::Path, w: i32, h: i32, mut data: Vec<u8>) -> std::io::Result<()> {
    for p in data.as_chunks_mut::<4>().0 {
        p.swap(0, 2)
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, w as _, h as _);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&data)?;
    writer.finish()?;
    std::fs::write(path, bytes)
}
pub fn clip_read(hwnd: HWND) -> Option<String> {
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return None;
        }
        let m = GetClipboardData(13);
        let p = GlobalLock(m) as *const u16;
        let v = if !p.is_null() {
            let data = std::slice::from_raw_parts(p, (GlobalSize(m) / 2).min(8194));
            let s = String::from_utf16_lossy(
                &data[..data.iter().position(|&v| v == 0).unwrap_or(data.len())],
            );
            GlobalUnlock(m);
            Some(s.trim().to_string())
        } else {
            None
        };
        CloseClipboard();
        v
    }
}
pub fn clip_write(hwnd: HWND, format: u32, buf: &[u8]) -> bool {
    unsafe {
        let m = GlobalAlloc(GMEM_MOVEABLE, buf.len());
        if m.is_null() {
            return false;
        }
        let p = GlobalLock(m);
        if p.is_null() {
            GlobalFree(m);
            return false;
        }
        std::ptr::copy_nonoverlapping(buf.as_ptr(), p.cast(), buf.len());
        GlobalUnlock(m);
        if OpenClipboard(hwnd) == 0 {
            GlobalFree(m);
            return false;
        }
        let ok = EmptyClipboard() != 0 && !SetClipboardData(format, m).is_null();
        if !ok {
            GlobalFree(m);
        }
        CloseClipboard();
        ok
    }
}
pub fn copy_text(hwnd: HWND, s: &str) -> bool {
    let buf = wide(s);
    clip_write(hwnd, 13, unsafe {
        std::slice::from_raw_parts(buf.as_ptr().cast(), buf.len() * 2)
    })
}
pub fn copy_pixels(hwnd: HWND, w: i32, h: i32, buf: &[u8]) -> bool {
    let mut data = Vec::with_capacity(40 + buf.len());
    for n in [40i32, w, -h, 0x200001, 0, w * h * 4, 0, 0, 0, 0] {
        data.extend(n.to_le_bytes())
    }
    data.extend(buf);
    clip_write(hwnd, 8, &data)
}

pub(super) trait PaintIcon {
    fn paint(self, s: &Surface, x: i32, y: i32, size: i32);
}
impl PaintIcon for tools::Icon {
    fn paint(self, s: &Surface, x: i32, y: i32, size: i32) {
        match self {
            Self::Plugin(id) => s.icon(id, x, y, size),
            Self::Translate => s.icon(2, x, y, size),
            Self::Capture => s.icon(3, x, y, size),
            Self::Keyboard | Self::Sliders => {
                let z = |n: i32| (n * size + 16) / 32;
                let area = |a, b, w, h| rect(x + z(a), y + z(b), z(w), z(h));
                let keyboard = matches!(self, Self::Keyboard);
                let tint = if keyboard { color(0x365da2) } else { TEAL };
                s.rounded(rect(x, y, size, size), z(8), tint);
                if keyboard {
                    s.rounded(area(4, 8, 24, 16), z(3), WHITE);
                    for row in [11, 15] {
                        for col in [7, 11, 15, 19, 23] {
                            s.fill(area(col, row, 2, 2), tint);
                        }
                    }
                    s.rounded(area(10, 19, 12, 2), z(1), tint);
                } else {
                    for (col, row) in [(11, 9), (21, 16), (14, 23)] {
                        s.rounded(area(6, row - 1, 20, 2), z(1), WHITE);
                        s.rounded(area(col - 3, row - 3, 6, 6), z(3), WHITE);
                        s.rounded(area(col - 1, row - 1, 2, 2), z(1), tint);
                    }
                }
            }
        }
    }
}
