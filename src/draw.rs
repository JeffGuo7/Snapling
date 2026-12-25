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
pub const MUTED: u32 = color(0x657487);
pub const TEAL: u32 = color(0x087c71);
pub const WHITE: u32 = 0xffffff;

pub const MINT: u32 = color(0xe2f6f0);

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
            let bmp = CreateCompatibleBitmap(src, w, h);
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
        unsafe {
            let font = CreateFontW(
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
                wide("Microsoft YaHei UI").as_ptr(),
            );
            let old = SelectObject(self.dc, font);
            SetTextColor(self.dc, c);
            let n = DrawTextW(
                self.dc,
                wide(s).as_ptr(),
                -1,
                &mut r,
                flags | DT_NOPREFIX | DT_EDITCONTROL,
            );
            SelectObject(self.dc, old);
            DeleteObject(font);
            if flags & DT_CALCRECT != 0 {
                r.bottom - r.top
            } else {
                n
            }
        }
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
            let mut buf = vec![0u8; w as usize * h as usize * 4];
            SelectObject(tmp.dc, tmp.old);
            if GetDIBits(
                tmp.dc,
                tmp.bmp,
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
