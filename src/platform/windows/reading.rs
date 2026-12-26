//! DirectWrite lays out the actual text once per visible result. Only draw
//! the viewport, with grayscale antialiasing on a compatible opaque DC.
//! Releasing the view drops the layout and text. No global text cache.
use super::*;
use snapling::locale::{Language, MAX_FONT, MIN_FONT};
use windows::{
    Win32::{
        Foundation::RECT as Bounds,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::HDC as Dc,
        },
    },
    core::{PCWSTR, Result},
};
use windows_numerics::Vector2;

struct Factory {
    write: IDWriteFactory,
    d2d: ID2D1Factory,
}
impl Factory {
    unsafe fn new() -> Result<Self> {
        Ok(Self {
            write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
            d2d: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?,
        })
    }
}
thread_local! {
    static FACTORY:Option<Factory>=unsafe{Factory::new().ok()};
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Style {
    Body,
    Preview,
    Message,
    Code,
}
struct Native {
    layout: IDWriteTextLayout,
    target: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    height: i32,
}

impl Native {
    unsafe fn make(
        factory: &Factory,
        text: &str,
        size: i32,
        width: i32,
        style: Style,
    ) -> Result<Self> {
        let detected = snapling::engine::detect(text);
        let language = match detected {
            Language::En => Language::En,
            Language::Zh if locale::ui() == Language::Ja => Language::Ja,
            other => other,
        };
        let font = wide(if style == Style::Code {
            "Consolas"
        } else {
            language.font()
        });
        let lang = wide(language.tag());
        let format = factory.write.CreateTextFormat(
            PCWSTR(font.as_ptr()),
            None,
            DWRITE_FONT_WEIGHT_REGULAR,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size as f32,
            PCWSTR(lang.as_ptr()),
        )?;
        let leading = (size as f32 * if style == Style::Code { 1.43 } else { 1.58 }).round();
        format.SetLineSpacing(
            DWRITE_LINE_SPACING_METHOD_UNIFORM,
            leading,
            (leading * 0.74).round(),
        )?;
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_EMERGENCY_BREAK)?;
        format.SetIncrementalTabStop(size as f32 * 2.2)?;
        let preview = style == Style::Preview;
        let limit = if preview {
            let ellipsis = factory.write.CreateEllipsisTrimmingSign(&format)?;
            format.SetTrimming(
                &DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    ..Default::default()
                },
                &ellipsis,
            )?;
            2. * leading
        } else {
            4_000_000.
        };
        let utf16 = text.encode_utf16().collect::<Vec<_>>();
        let layout = factory
            .write
            .CreateTextLayout(&utf16, &format, width.max(1) as f32, limit)?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        layout.GetMetrics(&mut metrics)?;
        let height = metrics.height.max(leading).min(limit).ceil() as i32;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: 96.,
            dpiY: 96.,
            ..Default::default()
        };
        let target = factory.d2d.CreateDCRenderTarget(&props)?;
        target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let ink = match style {
            Style::Preview => MUTED,
            Style::Message => color(0x385367),
            _ => DARK,
        };
        let brush = target.CreateSolidColorBrush(
            &D2D1_COLOR_F {
                r: (ink & 255) as f32 / 255.,
                g: ((ink >> 8) & 255) as f32 / 255.,
                b: ((ink >> 16) & 255) as f32 / 255.,
                a: 1.,
            },
            None,
        )?;
        Ok(Self {
            layout,
            target,
            brush,
            height,
        })
    }
    unsafe fn draw(&self, s: &Surface, r: RECT, offset: i32) -> Result<()> {
        let bounds = Bounds {
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
        };
        self.target.BindDC(Dc(s.dc), &bounds)?;
        self.target.BeginDraw();
        self.target.Clear(Some(&D2D1_COLOR_F {
            r: 1.,
            g: 1.,
            b: 1.,
            a: 1.,
        }));
        self.target.DrawTextLayout(
            Vector2 {
                X: 0.,
                Y: -(offset as f32),
            },
            &self.layout,
            &self.brush,
            D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
        );
        self.target.EndDraw(None, None)
    }
}

#[derive(Default)]
pub struct Paragraph {
    data: String,
    key: Option<(i32, i32, Style, Language)>,
    native: Option<Native>,
    full: i32,
}
impl Paragraph {
    pub fn measure(&mut self, text: &str, px: i32, width: i32, style: Style) -> i32 {
        let key = Some((px, width, style, locale::ui()));
        if self.key == key && text == self.data {
            return self.full;
        }
        self.key = key;
        self.data = text.to_owned();
        self.native = FACTORY.with(|factory| unsafe {
            Native::make(factory.as_ref()?, text, px, width, style).ok()
        });
        self.full = if let Some(native) = &self.native {
            native.height
        } else {
            let flags = DT_WORDBREAK | DT_EXTERNALLEADING;
            let h = Surface::new(1, 1, None)
                .map_or(0, |m| m.measure(text, px, false, width, flags).bottom);
            h.max(px * 3 / 2).min(if style == Style::Preview {
                px * 3
            } else {
                i32::MAX
            })
        };
        self.full
    }
    pub fn paint(&self, s: &Surface, r: RECT, scroll: &mut i32) -> i32 {
        let Some((size, _, style, _)) = self.key else {
            return 0;
        };
        let shown = self.full.min(r.bottom - r.top).max(1);
        let max = (self.full - shown).max(0);
        *scroll = (*scroll).clamp(0, max);
        if self
            .native
            .as_ref()
            .is_some_and(|n| unsafe { n.draw(s, r, *scroll).is_ok() })
        {
            if max > 0 {
                let thumb = (shown * shown / self.full).max(size).min(shown);
                let pos = (i64::from(*scroll) * i64::from(shown - thumb) / i64::from(max)) as i32;
                s.rounded(
                    rect(s.w - size / 2, r.top + pos, (size / 6).max(2), thumb),
                    size / 8,
                    color(0x91b4b0),
                );
            }
            max
        } else if style == Style::Preview {
            s.text(
                &self.data,
                r,
                size,
                false,
                MUTED,
                DT_WORDBREAK | DT_END_ELLIPSIS | DT_EXTERNALLEADING,
            );
            0
        } else {
            s.paragraph(&self.data, r, size, self.full, scroll)
        }
    }
}

pub fn zoom_controls(s: &Surface, controls: &mut Controls, x: i32, top: i32, dpi: i32) {
    let z = |v: i32| (v * dpi + 48) / 96;
    let font = locale::prefs().font;
    for (step, left, enabled) in [
        (-1, 0, font > MIN_FONT),
        (0, 28, true),
        (1, 56, font < MAX_FONT),
    ] {
        let zone = rect(x + z(left), top, z(28), z(29));
        let action = Action::Zoom(step);
        let hover = enabled && controls.hover == action;
        if enabled {
            controls.add(zone, action)
        }
        if hover {
            s.rounded(zone, z(6), MINT);
        }
        let ink = if !enabled {
            color(0xb9c6cd)
        } else if hover {
            TEAL
        } else {
            MUTED
        };
        if step == 0 {
            s.label(&font.to_string(), zone, z(13), ink, true);
            continue;
        }
        let cx = (zone.left + zone.right) / 2;
        let cy = (zone.top + zone.bottom) / 2;
        let k = z(5);
        s.stroke(&[(cx - k, cy), (cx + k, cy)], z(2), ink);
        if step > 0 {
            s.stroke(&[(cx, cy - k), (cx, cy + k)], z(2), ink)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn directwrite_breaks_long_words_and_draws_last_page() {
        let mut p = Paragraph::default();
        for px in [14, 18, 26, 36, 78] {
            for text in [
                "1234567890".repeat(150),
                "日本語と한국어，English、简体中文！🐦\nNext line\n".repeat(60),
            ] {
                let width = px * 18;
                let h = p.measure(&text, px, width, Style::Body);
                assert!(p.native.is_some(), "DirectWrite layout unavailable");
                assert!(h > px * 10);
                let shown = px * 6;
                let r = rect(0, 0, width, shown);
                let s = Surface::new(width + px, shown, None).unwrap();
                for scroll in [0, h - shown] {
                    s.fill(r, WHITE);
                    unsafe { p.native.as_ref().unwrap().draw(&s, r, scroll) }.unwrap();
                    let rgb = s.pixels(r).unwrap();
                    assert!(
                        rgb.as_chunks::<4>()
                            .0
                            .iter()
                            .any(|p| p[0] < 180 && p[1] < 180 && p[2] < 180)
                    );
                }
                let preview = p.measure(&text, px, width, Style::Preview);
                assert!(preview <= px * 4);
            }
        }
    }

    #[test]
    #[ignore = "native paragraph performance"]
    fn paragraph_bench() {
        let mut p = Paragraph::default();
        let content =
            "A long English paragraph. 日本語の文章です。欢迎使用轻划。안녕하세요. ".repeat(85);
        let s = Surface::new(680, 365, None).unwrap();
        let mut durations = Vec::new();
        for i in 0..140 {
            let start = std::time::Instant::now();
            let full = p.measure(&content, 24, 640, Style::Body);
            let mut offset = (i * 108) % (full - 340);
            p.paint(&s, rect(18, 12, 640, 340), &mut offset);
            unsafe {
                GdiFlush();
            }
            if i >= 20 {
                durations.push(start.elapsed().as_micros());
            }
        }
        durations.sort_unstable();
        println!(
            "4K-character paragraph scroll us median {} p95 {}",
            durations[60], durations[113]
        );
    }
}
