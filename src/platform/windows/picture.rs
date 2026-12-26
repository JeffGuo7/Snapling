//! Keep the crop in memory. All painting of translated text happens on the
//! worker at source resolution. Preview controls never enter the exported image.
use super::*;
use snapling::ocr::{Bounds, Crop};
use std::sync::Arc;

pub struct Preview {
    pub crop: Arc<Crop>,
    pub translated: Option<Vec<u8>>,
    pub compare: bool,
    origin: POINT,
    toolbar: std::cell::Cell<Option<(i32, i32)>>,
}

impl Preview {
    pub fn new(crop: Arc<Crop>, origin: POINT) -> Self {
        Self {
            crop,
            translated: None,
            compare: false,
            origin,
            toolbar: Default::default(),
        }
    }

    pub fn draw(
        &self,
        work: RECT,
        scale: i32,
        controls: &mut Controls,
        copied: bool,
        source_copied: bool,
    ) -> Option<(Surface, POINT)> {
        let ww = work.right - work.left;
        let wh = work.bottom - work.top;
        let dpi = scale.min(ww * 96 / 468).min(wh * 96 / 180).max(1);
        let z = |v: i32| (v * dpi + 48) / 96;
        let pad = z(6);
        let foot = z(50);
        let (w, h) = (self.crop.width, self.crop.height);
        let zoom = 1.0f64
            .min((ww - z(24)) as f64 / w as f64)
            .min((wh - foot - z(24)) as f64 / h as f64);
        let iw = ((w as f64 * zoom).floor() as i32).max(1);
        let ih = ((h as f64 * zoom).floor() as i32).max(1);
        let width = (iw + 2 * pad).max(z(440));
        let height = ih + 2 * pad + foot;
        let dx = (width - iw) / 2;
        let p = POINT {
            x: (self.origin.x - dx).clamp(work.left, (work.right - width).max(work.left)),
            y: (self.origin.y - pad).clamp(work.top, (work.bottom - height).max(work.top)),
        };
        let s = Surface::frame(width, height)?;
        let bar = height - foot;
        s.fill(rect(0, 0, width, bar), SOFT);
        let pixels = if self.compare {
            &self.crop.pixels
        } else {
            self.translated.as_ref().unwrap_or(&self.crop.pixels)
        };
        blit(&s, &self.crop, pixels, rect(dx, pad, iw, ih))?;
        self.toolbar.set(Some((bar, dpi)));
        self.draw_controls(&s, controls, copied, source_copied)?;
        Some((s, p))
    }

    // Hover and copy feedback affect only the toolbar, not the scaled image.
    pub fn draw_controls(
        &self,
        s: &Surface,
        controls: &mut Controls,
        copied: bool,
        source_copied: bool,
    ) -> Option<RECT> {
        let (bar, dpi) = self.toolbar.get()?;
        let z = |v: i32| (v * dpi + 48) / 96;
        let width = s.w;
        let footer = rect(0, bar, width, s.h - bar);
        s.fill(footer, WHITE);
        s.fill(rect(0, bar, width, 1), HAIRLINE);
        controls.clear();
        let btn = |x, n| rect(x, bar + z(9), z(n), z(32));
        if self.translated.is_some() {
            let compare = btn(z(10), 68);
            s.rounded(compare, z(7), MINT);
            controls.button(
                s,
                compare,
                Action::Compare,
                if self.compare {
                    "看译图"
                } else {
                    "看原图"
                },
                z(13),
            );
            controls.button(
                s,
                btn(z(84), 76),
                Action::CopySource,
                if source_copied {
                    "已复制"
                } else {
                    "复制原文"
                },
                z(13),
            );
            let text_btn = btn(z(162), 76);
            if controls.hover == Action::Copy {
                s.rounded(text_btn, z(7), SOFT);
            }
            s.label(
                if copied { "已复制" } else { "复制译文" },
                text_btn,
                z(13),
                MUTED,
                false,
            );
            controls.add(text_btn, Action::Copy);
            controls.button(
                s,
                btn(width - z(194), 60),
                Action::SaveImage,
                "存译图",
                z(13),
            );
            let copy = btn(width - z(130), 84);
            s.rounded(
                copy,
                z(7),
                if controls.hover == Action::CopyImage {
                    color(0x06645d)
                } else {
                    TEAL
                },
            );
            s.label("复制译图", copy, z(13), WHITE, true);
            controls.add(copy, Action::CopyImage);
        } else {
            tools::TRANSLATE_ICON.paint(s, z(16), bar + z(14), z(22));
            s.text(
                "正在识别并翻译选区文字…",
                btn(z(48), 320),
                z(13),
                false,
                TEAL,
                DT_SINGLELINE | DT_VCENTER,
            );
        }
        s.close_button(controls, btn(width - z(40), 30));
        Some(footer)
    }
}
fn blit(s: &Surface, crop: &Crop, bytes: &[u8], r: RECT) -> Option<()> {
    if bytes.len() != crop.width as usize * crop.height as usize * 4 {
        return None;
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as _,
            biWidth: crop.width,
            biHeight: -crop.height,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        if r.right - r.left != crop.width || r.bottom - r.top != crop.height {
            SetStretchBltMode(s.dc, HALFTONE);
            SetBrushOrgEx(s.dc, 0, 0, null_mut());
        }
        let n = StretchDIBits(
            s.dc,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            0,
            0,
            crop.width,
            crop.height,
            bytes.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
        (n > 0).then_some(())
    }
}

pub fn corresponds(local: &str, visual: &str) -> bool {
    let normal = |s: &str| {
        s.chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_lowercase()
    };
    local.lines().map(normal).eq(visual.lines().map(normal))
}

type Pixel = [u8; 4];
fn luma([b, g, r, _]: Pixel) -> i32 {
    (29 * b as i32 + 150 * g as i32 + 77 * r as i32) / 256
}
fn difference(a: Pixel, b: Pixel) -> u8 {
    (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap()
}
struct Canvas<'a> {
    pixels: &'a [Pixel],
    w: i32,
    h: i32,
}
impl Canvas<'_> {
    fn at(&self, x: i32, y: i32) -> Pixel {
        self.pixels[(y * self.w + x) as usize]
    }
    // Sample the actual crop, not the desktop, which may already have changed.
    fn colors(&self, b: Bounds) -> (Pixel, u32) {
        let mut edge = Vec::new();
        for x in b.left..b.right {
            edge.push(self.at(x, (b.top - 2).max(0)));
            edge.push(self.at(x, (b.bottom + 1).min(self.h - 1)));
        }
        let mid = edge.len() / 2;
        let bg = *edge.select_nth_unstable_by_key(mid, |p| luma(*p)).1;
        let mut samples = Vec::new();
        let step = (((b.right - b.left) * (b.bottom - b.top) / 4096) as f32)
            .sqrt()
            .max(1.) as usize;
        for y in (b.top..b.bottom).step_by(step) {
            for x in (b.left..b.right).step_by(step) {
                samples.push(self.at(x, y));
            }
        }
        let idx = samples.len() * 95 / 100;
        let ink = *samples
            .select_nth_unstable_by_key(idx, |p| difference(*p, bg))
            .1;
        let fg = if (luma(ink) - luma(bg)).abs() >= 96 {
            ink[2] as u32 | (ink[1] as u32) << 8 | (ink[0] as u32) << 16
        } else if luma(bg) < 130 {
            WHITE
        } else {
            DARK
        };
        (bg, fg)
    }
    // OCR often clips the antialiased edge of the first/last stroke. Follow
    // adjacent ink, stopping at clear space, a rule or a neighbouring line.
    fn mask(&self, b: Bounds, boxes: &[Bounds], bg: Pixel) -> Bounds {
        let mut m = b;
        for side in 0..4 {
            for _ in 0..((b.bottom - b.top) / 5).clamp(2, 6) {
                let mut next = m;
                let (x, y, dx, dy, len) = match side {
                    0 if m.top > 0 => {
                        next.top -= 1;
                        (m.left, next.top, 1, 0, m.right - m.left)
                    }
                    1 if m.bottom < self.h => {
                        next.bottom += 1;
                        (m.left, m.bottom, 1, 0, m.right - m.left)
                    }
                    2 if m.left > 0 => {
                        next.left -= 1;
                        (next.left, m.top, 0, 1, m.bottom - m.top)
                    }
                    3 if m.right < self.w => {
                        next.right += 1;
                        (m.right, m.top, 0, 1, m.bottom - m.top)
                    }
                    _ => break,
                };
                if boxes
                    .iter()
                    .any(|&other| other != b && overlap(next, other))
                {
                    break;
                }
                let ink = (0..len)
                    .filter(|&i| difference(self.at(x + i * dx, y + i * dy), bg) > 10)
                    .count() as i32;
                if ink == 0 || ink * 10 > len * 9 {
                    break;
                }
                m = next;
            }
        }
        // Some language packs include a large empty descent below Chinese glyphs.
        let clear = |y| (m.left..m.right).all(|x| difference(self.at(x, y), bg) <= 10);
        while m.bottom - m.top > 8 && clear(m.top) {
            m.top += 1;
        }
        while m.bottom - m.top > 8 && clear(m.bottom - 1) {
            m.bottom -= 1;
        }
        m
    }

    // Stop at the first icon, rule, other column or change of background.
    fn available(&self, b: Bounds, bg: Pixel) -> i32 {
        let mut end = b.right;
        while end < self.w && (b.top..b.bottom).all(|y| difference(self.at(end, y), bg) < 25) {
            end += 1;
        }
        end
    }
    fn erase(&self, out: &mut [Pixel], b: Bounds, bg: Pixel) {
        for x in b.left..b.right {
            let border = |y| {
                let p = self.at(x, y);
                if difference(p, bg) < 36 { p } else { bg }
            };
            let a = border((b.top - 1).max(0));
            let z = border(b.bottom.min(self.h - 1));
            let span = b.bottom - b.top + 1;
            for y in b.top..b.bottom {
                let pos = y - b.top + 1;
                let p = &mut out[(y * self.w + x) as usize];
                for i in 0..3 {
                    p[i] = ((a[i] as i32 * (span - pos) + z[i] as i32 * pos) / span) as u8;
                }
            }
        }
    }
}

fn overlap(a: Bounds, b: Bounds) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}
struct Label<'a> {
    text: &'a str,
    area: RECT,
    px: i32,
    bold: bool,
    fg: u32,
    flags: u32,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fallback {
    Position,
    Alignment,
    Space,
    Drawing,
    Cancelled,
}
impl Fallback {
    pub fn title(self) -> &'static str {
        match self {
            Self::Position => "文字区域不可靠，已显示文字译文",
            Self::Alignment => "原文与译文未逐行对应，已显示文字",
            Self::Space => "原位置放不下译文，已显示文字",
            Self::Drawing => "无法生成译图，已显示文字",
            Self::Cancelled => "已取消截图翻译",
        }
    }
}
pub fn compose(
    crop: &Crop,
    boxes: &[Bounds],
    source: &str,
    translation: &str,
    stale: impl Fn() -> bool,
) -> Result<Vec<u8>, Fallback> {
    let (w, h) = (crop.width, crop.height);
    if stale() {
        return Err(Fallback::Cancelled);
    }
    Crop::check(w, h).map_err(|_| Fallback::Position)?;
    if boxes.is_empty() {
        return Err(Fallback::Position);
    }
    if crop.pixels.len() != (w * h * 4) as usize
        || boxes.len() > 256
        || boxes.len() != source.lines().count()
        || boxes.len() != translation.lines().count()
        || translation.contains('\0')
        || translation.len() > 65536
    {
        return Err(Fallback::Alignment);
    }
    for (i, &b) in boxes.iter().enumerate() {
        if b.left < 0
            || b.top < 0
            || b.right > w
            || b.bottom > h
            || b.left >= b.right
            || b.top >= b.bottom
            || boxes[..i].iter().any(|other| overlap(*other, b))
        {
            return Err(Fallback::Position);
        }
    }
    let canvas = Canvas {
        pixels: crop.pixels.as_chunks::<4>().0,
        w,
        h,
    };

    let metrics = Surface::new(1, 1, None).ok_or(Fallback::Drawing)?;
    let mut labels = Vec::new();
    for ((&b, src), text) in boxes.iter().zip(source.lines()).zip(translation.lines()) {
        if stale() {
            return Err(Fallback::Cancelled);
        }
        if text.trim().is_empty() {
            return Err(Fallback::Alignment);
        }
        if text == src {
            continue;
        }
        let (bg, fg) = canvas.colors(b);
        let mask = canvas.mask(b, boxes, bg);
        let high = mask.bottom - mask.top;
        let mut right = canvas.available(mask, bg);
        for other in boxes {
            if other.left >= b.right && other.top < b.bottom && other.bottom > b.top {
                right = right.min(other.left);
            }
        }
        let width = right - b.left;
        let bold = high >= 34;
        let mut px = if text.is_ascii() {
            high * 11 / 10
        } else {
            high
        };
        px = px.clamp(9, 132);
        let min = (high * 2 / 5).clamp(8, 16);
        // Leave room for descenders. Prefer a second line on empty background
        // to shrinking a long translation into an unreadable single line.
        let mut flags = DT_SINGLELINE;
        let fit = loop {
            let size = metrics.measure(text, px, bold, width, DT_SINGLELINE);
            if size.right <= width && size.bottom > 0 && size.bottom <= h {
                break size;
            }
            let smaller = (px * width / size.right.max(1)).min(px - 1);
            if smaller * 4 < px * 3 && width >= px * 3 {
                let wrapped = metrics.measure(text, px, bold, width, DT_WORDBREAK);
                let end = mask.top + wrapped.bottom;
                if wrapped.right <= width
                    && wrapped.bottom > 0
                    && wrapped.bottom <= size.bottom * 3
                    && end <= h
                    && !boxes.iter().any(|&other| {
                        other != b
                            && other.left < right
                            && other.right > b.left
                            && other.top < end
                            && other.bottom > mask.bottom
                    })
                    && (mask.bottom..end)
                        .all(|y| (b.left..right).all(|x| difference(canvas.at(x, y), bg) < 24))
                {
                    flags = DT_WORDBREAK;
                    break wrapped;
                }
            }
            if px <= min {
                return Err(Fallback::Space);
            }
            px = smaller.max(px * 3 / 4).max(min);
        };
        let y = if flags == DT_SINGLELINE {
            (mask.top + (high - fit.bottom) / 2).clamp(0, h - fit.bottom)
        } else {
            mask.top
        };

        labels.push((
            mask,
            bg,
            Label {
                text,
                area: rect(b.left, y, width, fit.bottom),
                px,
                bold,
                fg,
                flags,
            },
        ));
    }
    // Validate every line before copying a potentially 64 MB image.
    if stale() {
        return Err(Fallback::Cancelled);
    }
    let s = Surface::new(w, h, None).ok_or(Fallback::Drawing)?;
    let mut data = crop.pixels.clone();
    let output = data.as_chunks_mut::<4>().0;
    for (mask, bg, _) in &labels {
        if stale() {
            return Err(Fallback::Cancelled);
        }
        canvas.erase(output, *mask, *bg);
    }
    blit(&s, crop, &data, rect(0, 0, w, h)).ok_or(Fallback::Drawing)?;
    for (_, _, label) in labels {
        if stale() {
            return Err(Fallback::Cancelled);
        }
        if s.text(
            label.text,
            label.area,
            label.px,
            label.bold,
            label.fg,
            label.flags,
        ) == 0
        {
            return Err(Fallback::Drawing);
        }
    }
    if stale() {
        return Err(Fallback::Cancelled);
    }
    s.read_pixels(data).ok_or(Fallback::Drawing)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Crop {
        let (w, h) = (888, 316);
        let s = Surface::new(w, h, None).unwrap();
        s.fill(rect(0, 0, w, h), WHITE);
        s.fill(rect(0, 0, w, 102), DARK);
        s.rounded(rect(38, 33, 36, 36), 10, color(0x2cc9aa));
        s.stroke(&[(47, 50), (54, 57), (66, 44)], 4, WHITE);
        s.text(
            "Meeting reminder",
            rect(102, 23, 730, 63),
            38,
            true,
            WHITE,
            DT_SINGLELINE,
        );
        s.text(
            "The meeting starts at nine.",
            rect(44, 132, 790, 54),
            30,
            false,
            DARK,
            DT_SINGLELINE,
        );
        s.fill(rect(44, 205, 800, 2), HAIRLINE);
        s.text(
            "Please bring your laptop.",
            rect(44, 234, 790, 54),
            30,
            false,
            TEAL,
            DT_SINGLELINE,
        );
        Crop {
            width: w,
            height: h,
            pixels: s.pixels(rect(0, 0, w, h)).unwrap(),
        }
    }
    #[test]
    fn wraps_only_into_clear_space() {
        let mut crop = Crop {
            width: 200,
            height: 150,
            pixels: vec![255; 200 * 150 * 4],
        };
        let area = [Bounds {
            left: 8,
            top: 8,
            right: 120,
            bottom: 32,
        }];
        let text = "The meeting has been moved to Monday.";
        // Leave visible strokes at both ends of the source line.
        for y in 8..32 {
            crop.pixels[(y * 200 + 15) * 4..(y * 200 + 20) * 4].fill(0)
        }
        let output = compose(&crop, &area, "会议改期", text, || false).unwrap();
        assert!(output[200 * 4 * 44..].iter().any(|&v| v < 200));
        crop.pixels[200 * 4 * 34..200 * 4 * 35].fill(0);
        let output = compose(&crop, &area, "会议改期", text, || false);
        if let Ok(out) = output {
            assert_eq!(out[200 * 4 * 44..], crop.pixels[200 * 4 * 44..])
        }
    }
    #[test]
    fn translated_pixels_and_misalignment() {
        let crop = sample();
        let boxes = [
            Bounds {
                left: 102,
                top: 30,
                right: 480,
                bottom: 76,
            },
            Bounds {
                left: 44,
                top: 138,
                right: 470,
                bottom: 177,
            },
            Bounds {
                left: 44,
                top: 240,
                right: 470,
                bottom: 277,
            },
        ];
        let source = "Meeting reminder\nThe meeting starts at nine.\nPlease bring your laptop.";
        let result = "会议提醒\n会议九点开始。\n请带上笔记本电脑。";
        assert_eq!(
            compose(&crop, &boxes, source, "缺少行", || false),
            Err(Fallback::Alignment)
        );
        assert_eq!(
            compose(&crop, &boxes, source, result, || true),
            Err(Fallback::Cancelled)
        );
        let mut bad = boxes;
        bad[1].top = -1;
        assert_eq!(
            compose(&crop, &bad, source, result, || false),
            Err(Fallback::Position)
        );
        bad[1] = boxes[0];
        assert_eq!(
            compose(&crop, &bad, source, result, || false),
            Err(Fallback::Position)
        );
        let translated = compose(&crop, &boxes, source, result, || false).unwrap();
        assert_eq!(translated.len(), crop.pixels.len());
        for y in [40, 150, 250] {
            let i = y * crop.width as usize * 4;
            assert_ne!(translated[i..i + 2000], crop.pixels[i..i + 2000]);
        }
        for y in 0..crop.height as usize {
            let i = y * crop.width as usize * 4;
            let len = if y < 100 {
                90
            } else if (196..211).contains(&y) {
                888
            } else {
                30
            };
            assert_eq!(translated[i..i + len * 4], crop.pixels[i..i + len * 4]);
        }
        let mut view = Preview::new(Arc::new(crop), POINT { x: 100, y: 100 });
        view.translated = Some(translated);
        let mut controls = Controls::default();
        for scale in [96, 120, 144, 192, 240, 288] {
            let work = rect(-1280, 0, 1280, 800);
            let (frame, pos) = view.draw(work, scale, &mut controls, false, false).unwrap();
            assert!(
                pos.x >= work.left
                    && pos.y >= work.top
                    && pos.x + frame.w <= work.right
                    && pos.y + frame.h <= work.bottom
            );
            let z = |v: i32| (v * scale + 48) / 96;
            assert_eq!(
                controls.hit(POINT {
                    x: frame.w - z(88),
                    y: frame.h - z(25)
                }),
                Action::CopyImage
            );
            assert_eq!(
                controls.hit(POINT {
                    x: frame.w - z(166),
                    y: frame.h - z(25)
                }),
                Action::SaveImage
            );
        }
    }

    #[test]
    #[ignore = "requires Windows OCR and local model data"]
    fn meeting_screenshot() -> Result<(), Box<dyn std::error::Error>> {
        let base = std::path::Path::new("portable");
        engine::init(base).map_err(|e| e.to_string())?;
        let crop = sample();
        let layout = ocr::recognize(&crop, Default::default())?;
        println!("{:?}", layout);
        assert_eq!(layout.boxes.len(), 3);
        let mut model = engine::Engine::load(base, "en-zh").map_err(|e| e.to_string())?;
        let rows = layout
            .text
            .lines()
            .map(|s| {
                snapling::translation::screenshot_row(s, |line| {
                    model.translate(line, || false).map_err(|e| e.to_string())
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let body = rows.join("\n");
        println!("{body}");
        let translated = compose(&crop, &layout.boxes, &layout.text, &body, || false).unwrap();
        save_png(
            "target/meeting-original.png".as_ref(),
            crop.width,
            crop.height,
            crop.pixels.clone(),
        )?;
        save_png(
            "target/meeting-translated.png".as_ref(),
            crop.width,
            crop.height,
            translated.clone(),
        )?;
        let mut preview = Preview::new(Arc::new(crop), POINT { x: 0, y: 0 });
        preview.translated = Some(translated);
        let (frame, _) = preview
            .draw(
                rect(0, 0, 1920, 1080),
                192,
                &mut Controls::default(),
                false,
                false,
            )
            .unwrap();
        save_png(
            "target/meeting-preview.png".as_ref(),
            frame.w,
            frame.h,
            frame.pixels(rect(0, 0, frame.w, frame.h)).unwrap(),
        )?;
        Ok(())
    }
}
