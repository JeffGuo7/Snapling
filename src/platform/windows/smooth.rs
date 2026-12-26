//! Use Windows' built-in antialiaser for small controls and labels.
use super::*;
use windows_sys::Win32::Graphics::GdiPlus::*;

type FontEntry = ((i32, bool, locale::Language), *mut GpFont);
struct Runtime {
    token: usize,
    fonts: RefCell<Vec<FontEntry>>,
}
impl Runtime {
    fn start() -> Self {
        let mut token = 0;
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        unsafe {
            if GdiplusStartup(&mut token, &input, null_mut()) != 0 {
                token = 0;
            }
        }
        Self {
            token,
            fonts: RefCell::new(Vec::new()),
        }
    }
    unsafe fn font(&self, dc: HDC, key: (i32, bool)) -> *mut GpFont {
        let key = (key.0, key.1, locale::ui());
        let mut fonts = self.fonts.borrow_mut();
        if let Some((_, font)) = fonts.iter().find(|(k, _)| *k == key) {
            return *font;
        }
        let mut font = null_mut();
        if GdipCreateFontFromDC(dc, &mut font) != 0 {
            return null_mut();
        }
        if fonts.len() >= 16 {
            GdipDeleteFont(fonts.remove(0).1);
        }
        fonts.push((key, font));
        font
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        if self.token != 0 {
            unsafe {
                for (_, font) in self.fonts.get_mut().drain(..) {
                    GdipDeleteFont(font);
                }
                GdiplusShutdown(self.token);
            }
        }
    }
}
// Complete GDI+ shutdown on the owning UI thread before its Windows
// thread-detach callbacks run, once all drawing objects are gone.
thread_local! {static RUNTIME: RefCell<Option<Runtime>> = const {RefCell::new(None)};}
#[must_use]
pub struct Session;
impl Session {
    pub fn start() -> Self {
        RUNTIME.set(Some(Runtime::start()));
        Self
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        drop(RUNTIME.take());
    }
}

struct Canvas(*mut GpGraphics);
impl Canvas {
    unsafe fn new(dc: HDC) -> Option<Self> {
        let mut g = null_mut();
        if !RUNTIME.with_borrow(|rt| rt.as_ref().is_some_and(|v| v.token != 0))
            || GdipCreateFromHDC(dc, &mut g) != 0
        {
            return None;
        }
        GdipSetSmoothingMode(g, SmoothingModeAntiAlias8x8);
        Some(Self(g))
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteGraphics(self.0);
        }
    }
}

pub fn rounded(dc: HDC, r: RECT, radius: i32, ink: u32) -> bool {
    let d = (2 * radius).min(r.right - r.left).min(r.bottom - r.top);
    if d < 2 {
        return false;
    }
    unsafe {
        let Some(g) = Canvas::new(dc) else {
            return false;
        };
        let mut path = null_mut();
        if GdipCreatePath(FillModeAlternate, &mut path) != 0 {
            return false;
        }
        GdipSetPixelOffsetMode(g.0, PixelOffsetModeHalf);
        for (x, y, a) in [
            (r.left, r.top, 180.),
            (r.right - d, r.top, 270.),
            (r.right - d, r.bottom - d, 0.),
            (r.left, r.bottom - d, 90.),
        ] {
            GdipAddPathArcI(path, x, y, d, d, a, 90.);
        }
        GdipClosePathFigure(path);
        let mut brush = null_mut();
        let ok = if GdipCreateSolidFill(0xff000000 | color(ink), &mut brush) == 0 {
            let done = GdipFillPath(g.0, brush.cast(), path) == 0;
            GdipDeleteBrush(brush.cast());
            done
        } else {
            false
        };
        GdipDeletePath(path);
        ok
    }
}

pub fn stroke(dc: HDC, points: &[(i32, i32)], width: i32, ink: u32) -> bool {
    unsafe {
        let Some(g) = Canvas::new(dc) else {
            return false;
        };
        let mut pen = null_mut();
        if GdipCreatePen1(0xff000000 | color(ink), width as f32, UnitPixel, &mut pen) != 0 {
            return false;
        }
        GdipSetPenLineCap197819(pen, LineCapRound, LineCapRound, DashCapRound);
        GdipSetPenLineJoin(pen, LineJoinRound);
        let pts: Vec<_> = points.iter().map(|&(x, y)| Point { X: x, Y: y }).collect();
        let ok = GdipDrawLinesI(g.0, pen, pts.as_ptr(), pts.len() as i32) == 0;
        GdipDeletePen(pen);
        ok
    }
}

// Small Chinese labels can fall back to non-antialiased bitmap strikes in GDI.
// Draw the outline with grayscale coverage; keep native text measurement for wrapping.
pub fn label(dc: HDC, text: &[u16], r: RECT, ink: u32, key: (i32, bool), center: bool) -> bool {
    unsafe {
        let Some(g) = Canvas::new(dc) else {
            return false;
        };
        let font = RUNTIME.with_borrow(|rt| rt.as_ref().map_or(null_mut(), |v| v.font(dc, key)));
        if font.is_null() {
            return false;
        }
        let mut format = null_mut();
        let mut brush = null_mut();
        let mut ok = false;
        if GdipCreateStringFormat(StringFormatFlagsNoWrap, 0, &mut format) == 0 {
            if GdipCreateSolidFill(0xff000000 | color(ink), &mut brush) == 0 {
                GdipSetTextRenderingHint(g.0, TextRenderingHintAntiAlias);
                GdipSetStringFormatLineAlign(format, StringAlignmentCenter);
                GdipSetStringFormatTrimming(format, StringTrimmingEllipsisCharacter);
                if center {
                    GdipSetStringFormatAlign(format, StringAlignmentCenter);
                }
                let layout = RectF {
                    X: r.left as f32,
                    Y: r.top as f32,
                    Width: (r.right - r.left) as f32,
                    Height: (r.bottom - r.top) as f32,
                };
                ok = GdipDrawString(g.0, text.as_ptr(), -1, font, &layout, format, brush.cast())
                    == 0;
                GdipDeleteBrush(brush.cast());
            }
            GdipDeleteStringFormat(format);
        }
        ok
    }
}
