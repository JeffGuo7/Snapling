//! Local Windows OCR for an explicitly submitted BGRA crop.
use windows::{
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
};

pub use snapling::ocr::Crop;
use snapling::ocr::{
    self, Bounds, FAILED, GrayImage, Layout, Line, Recognizer, TOO_LARGE, enlarge,
};
struct WindowsOcr<'a>(&'a dyn Fn() -> bool);

#[cfg(test)]
pub fn recognize(crop: &Crop, mode: snapling::provider::OcrMode) -> Result<Layout, &'static str> {
    recognize_with(crop, mode, || false)
}
pub fn recognize_with(
    crop: &Crop,
    mode: snapling::provider::OcrMode,
    stale: impl Fn() -> bool,
) -> Result<Layout, &'static str> {
    use snapling::{provider::OcrMode, tesseract::Tesseract};
    if stale() {
        return Err(FAILED);
    }
    let image = crop.gray()?;
    if stale() {
        return Err(FAILED);
    }
    let system = WindowsOcr(&stale);
    let fallback = || {
        if stale() {
            None
        } else {
            Tesseract::find().map(|local| local.cancellable(&stale))
        }
    };
    match mode {
        OcrMode::Auto => ocr::recognize_layout(&image, &system, fallback),
        OcrMode::System => ocr::recognize_layout(&image, &system, || None::<Tesseract>),
        OcrMode::Tesseract => {
            let local = fallback().ok_or("未找到 Tesseract，请在模型设置中切换为自动。")?;
            ocr::recognize_layout(&image, &local, || None::<Tesseract>)
        }
        OcrMode::Vision => Err("请先确认本次截图发送。"),
    }
}
const UNAVAILABLE: &str = "无法使用系统文字识别。请检查识别语言或安装对应的 Windows 文字识别组件。";
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            RoUninitialize();
        }
    }
}

/// Only called on request, in a short-lived MTA worker. No OCR engines or bitmaps are created.
pub(super) fn installed_languages() -> Option<Vec<snapling::locale::Language>> {
    use snapling::locale::{LANGUAGES, Language};
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.ok()?;
    let _apartment = Apartment;
    let items = OcrEngine::AvailableRecognizerLanguages().ok()?;
    let mut found = Vec::new();
    for i in 0..items.Size().ok()? {
        let tag = items.GetAt(i).ok()?.LanguageTag().ok()?;
        if let Some(language) = Language::from_tag(&tag.to_string()) {
            found.push(language);
        }
    }
    Some(
        LANGUAGES
            .into_iter()
            .filter(|l| found.contains(l))
            .collect(),
    )
}

fn engine() -> Option<OcrEngine> {
    let languages = OcrEngine::AvailableRecognizerLanguages().ok()?;
    for &prefix in snapling::locale::prefs().ocr_priority() {
        for i in 0..languages.Size().ok()? {
            let lang = languages.GetAt(i).ok()?;
            if lang
                .LanguageTag()
                .ok()?
                .to_string()
                .to_ascii_lowercase()
                .starts_with(prefix)
                && let Ok(engine) = OcrEngine::TryCreateFromLanguage(&lang)
            {
                return Some(engine);
            }
        }
    }
    None
}

impl Recognizer for WindowsOcr<'_> {
    fn read(&self, image: &GrayImage) -> Result<String, &'static str> {
        self.layout(image).map(|layout| layout.text)
    }
    fn layout(&self, image: &GrayImage) -> Result<Layout, &'static str> {
        let (width, height, gray) = (image.width, image.height, image.pixels.as_slice());
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|_| UNAVAILABLE)?;
        let _apartment = Apartment;
        let max = OcrEngine::MaxImageDimension().map_err(|_| UNAVAILABLE)?;
        if width.max(height) as u32 > max {
            return Err(TOO_LARGE);
        }
        let engine = engine().ok_or(UNAVAILABLE)?;
        let (text, height_hint) = read_lines(&engine, width, height, gray, 1, self.0)?;
        // Upscaling larger text can turn radicals into separate characters.
        let tiny = height_hint < 16.0 && !text.text.is_ascii();
        if (text.text.is_empty() || tiny)
            && !self.0()
            && width * height <= 1_500_000
            && width.max(height) as u32 <= max / 2
        {
            let enlarged = enlarge(gray, width as usize, height as usize);
            if let Ok((second, _)) =
                read_lines(&engine, width * 2, height * 2, &enlarged, 2, self.0)
                && !second.text.is_empty()
            {
                return Ok(second);
            }
        }
        Ok(text)
    }
}
fn read_lines(
    engine: &OcrEngine,
    width: i32,
    height: i32,
    pixels: &[u8],
    scale: i32,
    stale: &dyn Fn() -> bool,
) -> Result<(Layout, f32), &'static str> {
    let writer = DataWriter::new().map_err(|_| FAILED)?;
    writer.WriteBytes(pixels).map_err(|_| FAILED)?;
    let buffer = writer.DetachBuffer().map_err(|_| FAILED)?;
    let bitmap =
        SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Gray8, width, height)
            .map_err(|_| FAILED)?;
    drop(buffer);
    if stale() {
        return Err(FAILED);
    }
    let operation = engine.RecognizeAsync(&bitmap).map_err(|_| FAILED)?;
    // Only poll during an active WinRT call. The host also invalidates the
    // request on timeout, so a late engine result cannot start a model call.
    let started = std::time::Instant::now();
    while operation.Status().map_err(|_| FAILED)?.0 == 0 {
        if stale() || started.elapsed().as_secs() >= 12 {
            let _ = operation.Cancel();
            return Err("系统文字识别超时，请缩小范围后重试。");
        }
        std::thread::sleep(std::time::Duration::from_millis(12));
    }
    let result = operation.GetResults().map_err(|_| FAILED)?;
    if stale() {
        return Err(FAILED);
    }
    let lines = result.Lines().map_err(|_| FAILED)?;
    let mut parts = Layout::default();
    let mut height_hint = 0.0f32;
    let rotated = result
        .TextAngle()
        .ok()
        .and_then(|angle| angle.Value().ok())
        .is_some_and(|v| v.abs() > 3.);
    for i in 0..lines.Size().map_err(|_| FAILED)? {
        if stale() {
            return Err(FAILED);
        }
        let line = lines.GetAt(i).map_err(|_| FAILED)?;
        let words = line.Words().map_err(|_| FAILED)?;
        let mut row = Line::default();
        let mut count = 0;
        for j in 0..words.Size().map_err(|_| FAILED)? {
            let word = words.GetAt(j).map_err(|_| FAILED)?;
            let b = word.BoundingRect().map_err(|_| FAILED)?;
            height_hint = height_hint.max(b.Height);
            let r = Bounds {
                left: (b.X / scale as f32).floor() as i32,
                top: (b.Y / scale as f32).floor() as i32,
                right: ((b.X + b.Width) / scale as f32).ceil() as i32,
                bottom: ((b.Y + b.Height) / scale as f32).ceil() as i32,
            };
            row.word(&mut parts, &word.Text().map_err(|_| FAILED)?.to_string(), r);
            count += 1;
        }
        row.finish(&mut parts);
        if count == 0 {
            parts.push(&line.Text().map_err(|_| FAILED)?.to_string(), None);
        }
    }
    if rotated {
        parts.boxes.clear();
    }
    Ok((parts, height_hint))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::draw::*;
    use snapling::ocr::EMPTY;
    use windows_sys::Win32::Graphics::Gdi::DT_SINGLELINE;
    #[test]
    #[ignore = "requires a Windows OCR language pack"]
    fn local_recognizer() {
        for px in [14, 18, 24, 32] {
            for sample in [
                "Please send me the file.",
                "请把文件发给我。",
                "Hello world",
                "",
            ] {
                let surface = Surface::new(630, 90, None).unwrap();
                let r = rect(0, 0, 630, 90);
                surface.fill(r, WHITE);
                surface.text(
                    sample,
                    rect(20, 16, 600, 60),
                    px,
                    false,
                    DARK,
                    DT_SINGLELINE,
                );
                let result = recognize(
                    &Crop {
                        width: 630,
                        height: 90,
                        pixels: surface.pixels(r).unwrap(),
                    },
                    Default::default(),
                );
                let result = result.map(|layout| layout.text);
                println!("OCR {px} {sample:?} -> {result:?}");
                if sample.is_empty() {
                    assert_eq!(result, Err(EMPTY));
                } else if px >= 24 {
                    assert!(result.is_ok());
                }
            }
        }
    }
}
