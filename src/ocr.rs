//! Screenshots stay local. Only the resulting text can enter the translation pipeline.

pub struct Crop {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
}
pub const TOO_LARGE: &str = "截图范围过大，请分段框选文字。";
pub const EMPTY: &str = "未识别到文字，请放大原文后重新框选。";
pub const FAILED: &str = "文字识别失败，请缩小范围后重试。";

pub fn compact(line: &str) -> String {
    let cjk = |c: char| matches!(c,'\u{3400}'..='\u{9fff}'|'\u{3000}'..='\u{303f}'|'，'|'！'|'？'|'：'|'；'|'（'|'）');
    let mut text = String::new();
    let mut previous = None;
    let mut space = false;
    for c in line.chars() {
        if c.is_whitespace() {
            space = true;
            continue;
        }
        if space
            && let Some(prev) = previous
            && !(cjk(prev) && cjk(c))
        {
            text.push(' ');
        }
        text.push(c);
        previous = Some(c);
        space = false;
    }
    text
}

// For compact selections, enlarge small glyphs while keeping the OCR buffer
// the same size as the original BGRA crop. Pixel centers align at half steps.
pub fn enlarge(gray: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0; 4 * w * h];
    for y in 0..2 * h {
        let a = (y / 2) * w;
        let b = if y % 2 == 0 {
            a.saturating_sub(w)
        } else {
            (a + w).min((h - 1) * w)
        };
        for x in 0..2 * w {
            let i = x / 2;
            let j = if x % 2 == 0 {
                i.saturating_sub(1)
            } else {
                (i + 1).min(w - 1)
            };
            let weighted = 9 * gray[a + i] as u16
                + 3 * (gray[a + j] as u16 + gray[b + i] as u16)
                + gray[b + j] as u16;
            out[y * 2 * w + x] = ((weighted + 8) / 16) as u8;
        }
    }
    out
}

impl Crop {
    pub fn check(width: i32, height: i32) -> Result<(), &'static str> {
        if width < 2 || height < 2 || i64::from(width) * i64::from(height) > 16_000_000 {
            return Err(TOO_LARGE);
        }
        Ok(())
    }
    pub fn gray(&self) -> Result<GrayImage, &'static str> {
        let (width, height, pixels) = (self.width, self.height, &self.pixels);
        Self::check(width, height)?;
        if pixels.len() != (width * height * 4) as usize {
            return Err(FAILED);
        }
        let gray: Vec<u8> = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| ((29 * p[0] as u16 + 150 * p[1] as u16 + 77 * p[2] as u16 + 128) >> 8) as u8)
            .collect();
        Ok(GrayImage {
            width,
            height,
            pixels: gray,
        })
    }
}
pub struct GrayImage {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
}
impl GrayImage {
    /// Decode only the first PNG frame, with the same bounds as a screen crop.
    pub fn from_png(bytes: &[u8]) -> Result<Self, &'static str> {
        const BAD: &str = "无法读取 PNG 图片。";
        if bytes.len() > 70_000_000 {
            return Err(TOO_LARGE);
        }
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        decoder.set_ignore_text_chunk(true);
        decoder.set_ignore_iccp_chunk(true);
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().map_err(|_| BAD)?;
        let (width, height) = reader.info().size();
        Crop::check(width as i32, height as i32)?;
        let mut buf = vec![0; reader.output_buffer_size().ok_or(TOO_LARGE)?];
        let frame = reader.next_frame(&mut buf).map_err(|_| BAD)?;
        if frame.width != width || frame.height != height {
            return Err(BAD);
        }
        use png::ColorType::*;
        let mut pixels = Vec::with_capacity((width * height) as usize);
        for p in buf[..frame.buffer_size()].chunks_exact(frame.color_type.samples()) {
            let (gray, alpha) = match frame.color_type {
                Grayscale => (p[0] as u32, 255u32),
                GrayscaleAlpha => (p[0] as u32, p[1] as u32),
                Rgb | Rgba => (
                    (77 * p[0] as u32 + 150 * p[1] as u32 + 29 * p[2] as u32 + 128) >> 8,
                    p.get(3).copied().unwrap_or(255) as u32,
                ),
                Indexed => return Err(BAD),
            };
            pixels.push(((gray * alpha + 255 * (255 - alpha) + 127) / 255) as u8);
        }
        Ok(Self {
            width: width as i32,
            height: height as i32,
            pixels,
        })
    }
}
/// Half-open rectangle in the original crop, independent of screen DPI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
#[derive(Default, Debug)]
pub struct Layout {
    pub text: String,
    // Missing geometry is allowed for recognizers which can only supply text.
    pub boxes: Vec<Bounds>,
}
impl Layout {
    pub fn push(&mut self, text: &str, bounds: Option<Bounds>) {
        let line = compact(text);
        if line.is_empty() {
            return;
        }
        if !self.text.is_empty() {
            self.text.push('\n')
        }
        self.text.push_str(&line);
        if let Some(r) = bounds {
            self.boxes.push(r)
        }
    }
}
/// Keep columns separate when a recognizer combines widely spaced words.
#[derive(Default)]
pub struct Line {
    text: String,
    bounds: Option<Bounds>,
}
impl Line {
    pub fn word(&mut self, layout: &mut Layout, word: &str, r: Bounds) {
        if word.trim().is_empty() {
            return;
        }
        if let Some(b) = self.bounds
            && (r.left - b.right) > 2 * (b.bottom - b.top).max(r.bottom - r.top)
        {
            self.finish(layout);
        }
        // A recognizer trained on Chinese can break a Latin word into
        // multiple fragments. Only join fragments with a near-zero gap.
        let fragment = self
            .bounds
            .is_some_and(|b| (r.left - b.right) * 5 < (r.bottom - r.top).min(b.bottom - b.top))
            && self.text.ends_with(|c: char| c.is_ascii_alphabetic())
            && word.starts_with(|c: char| c.is_ascii_lowercase());
        self.bounds = Some(if let Some(b) = self.bounds {
            Bounds {
                left: b.left.min(r.left),
                top: b.top.min(r.top),
                right: b.right.max(r.right),
                bottom: b.bottom.max(r.bottom),
            }
        } else {
            r
        });
        if !self.text.is_empty() && !fragment {
            self.text.push(' ');
        }
        self.text.push_str(word);
    }
    pub fn finish(&mut self, layout: &mut Layout) {
        layout.push(&self.text, self.bounds.take());
        self.text.clear();
    }
}
pub trait Recognizer {
    fn read(&self, image: &GrayImage) -> Result<String, &'static str>;
    fn layout(&self, image: &GrayImage) -> Result<Layout, &'static str> {
        Ok(Layout {
            text: self.read(image)?,
            boxes: Vec::new(),
        })
    }
}
// A platform that cannot provide OCR may use an installed local engine.
// Empty results and invalid selections should not trigger an expensive second attempt.
pub fn recognize<R: Recognizer>(
    image: &GrayImage,
    primary: &dyn Recognizer,
    fallback: impl FnOnce() -> Option<R>,
) -> Result<String, &'static str> {
    with_fallback(primary, fallback, |r| {
        let text = r.read(image)?;
        if text.trim().is_empty() {
            Err(EMPTY)
        } else {
            Ok(text)
        }
    })
}
pub fn recognize_layout<R: Recognizer>(
    image: &GrayImage,
    primary: &dyn Recognizer,
    fallback: impl FnOnce() -> Option<R>,
) -> Result<Layout, &'static str> {
    with_fallback(primary, fallback, |r| {
        let layout = r.layout(image)?;
        if layout.text.trim().is_empty() {
            Err(EMPTY)
        } else {
            Ok(layout)
        }
    })
}
fn with_fallback<R: Recognizer, T>(
    primary: &dyn Recognizer,
    fallback: impl FnOnce() -> Option<R>,
    read: impl Fn(&dyn Recognizer) -> Result<T, &'static str>,
) -> Result<T, &'static str> {
    match read(primary) {
        Err(e) if e != EMPTY && e != TOO_LARGE => fallback().map_or(Err(e), |local| read(&local)),
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn png_alpha_and_layout() {
        let mut bytes = vec![];
        {
            let mut png = png::Encoder::new(&mut bytes, 2, 2);
            png.set_color(png::ColorType::Rgba);
            png.write_header()
                .unwrap()
                .write_image_data(&[0, 0, 0, 0, 255, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255, 255])
                .unwrap();
        }
        assert_eq!(
            GrayImage::from_png(&bytes).unwrap().pixels,
            [255, 77, 0, 255]
        );
        assert!(GrayImage::from_png(b"bad png").is_err());
    }
    struct Mock(Result<&'static str, &'static str>);
    impl Recognizer for Mock {
        fn read(&self, _: &GrayImage) -> Result<String, &'static str> {
            self.0.map(str::to_owned)
        }
    }
    #[test]
    fn local_fallback_is_lazy() {
        let img = Crop {
            width: 2,
            height: 2,
            pixels: vec![255; 16],
        }
        .gray()
        .unwrap();
        assert_eq!(img.pixels, [255; 4]);
        let never = || -> Option<Mock> { panic!("unexpected fallback") };
        assert_eq!(
            recognize(&img, &Mock(Ok("native")), never).unwrap(),
            "native"
        );
        assert_eq!(recognize(&img, &Mock(Ok("")), never), Err(EMPTY));
        assert_eq!(
            recognize(&img, &Mock(Err(FAILED)), || Some(Mock(Ok("local")))).unwrap(),
            "local"
        );
        assert!(
            Crop {
                width: 2,
                height: 2,
                pixels: vec![0; 3]
            }
            .gray()
            .is_err()
        );
    }
    #[test]
    fn layout_and_limits() {
        assert_eq!(compact(" 请 把 文 件 发 给 我 。 "), "请把文件发给我。");
        assert_eq!(
            compact(" 中 文  Windows  11  应 用 "),
            "中文 Windows 11 应用"
        );
        assert!(Crop::check(3840, 2160).is_ok());
        assert!(Crop::check(8000, 6000).is_err());
    }
}
