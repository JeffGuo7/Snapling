//! Local Windows OCR for an explicitly submitted BGRA crop.
use windows::{
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
};

pub use snapling::ocr::Crop;
use snapling::ocr::{self, FAILED, GrayImage, Recognizer, TOO_LARGE, compact, enlarge};
pub struct WindowsOcr;
pub fn recognize(crop: Crop, mode: snapling::provider::OcrMode) -> Result<String, &'static str> {
    use snapling::{provider::OcrMode, tesseract::Tesseract};
    let image = crop.gray()?;
    match mode {
        OcrMode::Auto => ocr::recognize(&image, &WindowsOcr, Tesseract::find),
        OcrMode::System => ocr::recognize(&image, &WindowsOcr, || None::<Tesseract>),
        OcrMode::Tesseract => {
            let local = Tesseract::find().ok_or("未找到 Tesseract，请在模型设置中切换为自动。")?;
            ocr::recognize(&image, &local, || None::<Tesseract>)
        }
        OcrMode::Vision => Err("请先确认本次截图发送。"),
    }
}
const UNAVAILABLE: &str =
    "无法使用系统文字识别。请在 Windows 语言设置中安装中文或英文的文字识别组件。";
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            RoUninitialize();
        }
    }
}

fn engine() -> Option<OcrEngine> {
    let languages = OcrEngine::AvailableRecognizerLanguages().ok()?;
    // The Chinese recognizer can also read Latin text.
    for prefix in ["zh-hans", "zh", "en"] {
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

impl Recognizer for WindowsOcr {
    fn read(&self, image: &GrayImage) -> Result<String, &'static str> {
        let (width, height, gray) = (image.width, image.height, image.pixels.as_slice());
        unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|_| UNAVAILABLE)?;
        let _apartment = Apartment;
        let max = OcrEngine::MaxImageDimension().map_err(|_| UNAVAILABLE)?;
        if width.max(height) as u32 > max {
            return Err(TOO_LARGE);
        }
        let engine = engine().ok_or(UNAVAILABLE)?;
        let (text, height_hint) = read_lines(&engine, width, height, gray)?;
        // Upscaling larger text can turn radicals into separate characters.
        let tiny = height_hint < 16.0 && !text.is_ascii();
        if (text.is_empty() || tiny)
            && width * height <= 1_500_000
            && width.max(height) as u32 <= max / 2
        {
            let enlarged = enlarge(gray, width as usize, height as usize);
            if let Ok((second, _)) = read_lines(&engine, width * 2, height * 2, &enlarged)
                && !second.is_empty()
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
) -> Result<(String, f32), &'static str> {
    let writer = DataWriter::new().map_err(|_| FAILED)?;
    writer.WriteBytes(pixels).map_err(|_| FAILED)?;
    let buffer = writer.DetachBuffer().map_err(|_| FAILED)?;
    let bitmap =
        SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Gray8, width, height)
            .map_err(|_| FAILED)?;
    drop(buffer);
    let result = engine
        .RecognizeAsync(&bitmap)
        .and_then(|operation| operation.join())
        .map_err(|_| FAILED)?;
    let lines = result.Lines().map_err(|_| FAILED)?;
    let mut parts = Vec::new();
    let mut height_hint = 0.0f32;
    for i in 0..lines.Size().map_err(|_| FAILED)? {
        let line = lines.GetAt(i).map_err(|_| FAILED)?;
        if let Ok(words) = line.Words() {
            for j in 0..words.Size().unwrap_or(0).min(8) {
                if let Ok(bounds) = words.GetAt(j).and_then(|word| word.BoundingRect()) {
                    height_hint = height_hint.max(bounds.Height);
                }
            }
        }
        let line = line.Text().map_err(|_| FAILED)?.to_string();
        let line = line.trim();
        if !line.is_empty() {
            parts.push(compact(line));
        }
    }
    Ok((parts.join("\n"), height_hint))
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
                    Crop {
                        width: 630,
                        height: 90,
                        pixels: surface.pixels(r).unwrap(),
                    },
                    Default::default(),
                );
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
