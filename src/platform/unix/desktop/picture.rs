use super::*;
use snapling::ocr::{self, Crop};

impl Host {
    pub(super) fn image(&mut self, action: &str, input: &str) -> Result<Value> {
        if action == "capture" {
            std::thread::sleep(std::time::Duration::from_millis(170));
            let data = native::capture()?.ok_or(CANCEL)?;
            GrayImage::from_png(&data)?;
            let png = STANDARD.encode(&data);
            self.picture = Some(data);
            return Ok(json!({"png":png}));
        }
        if matches!(action, "saveImage" | "copyImage") {
            let data = STANDARD.decode(input).map_err(|_| ocr::FAILED)?;
            GrayImage::from_png(&data)?;
            if action == "saveImage" {
                let path = native::files("Snapling.png", false)?.pop().ok_or(CANCEL)?;
                if path
                    .extension()
                    .is_none_or(|s| !s.eq_ignore_ascii_case("png"))
                {
                    return Err("请选择 PNG 文件。".into());
                }
                ops::save(&path, &data)?;
                return Ok(json!({"notice":t("已保存")}));
            }
            native::copy(&data, true)?;
            return Ok(json!({"notice":t("已复制")}));
        }
        let bytes = self.picture.as_deref().ok_or(ocr::EMPTY)?;
        let dir = base()?;
        let mut choice = Choice::read(&config()?);
        if action == "vision" {
            let model = choice.as_mut().ok_or(SETUP)?;
            if !model.supports_image(&dir) {
                return Err("该模型不支持图片，请更换模型或使用本机识别。".into());
            }
            let msg = format!(
                "{}  ·  {}\n{}",
                model.provider,
                model.model,
                t("将截图选区发送给该模型？可能产生费用。")
            );
            if !confirm(&msg, "发送")? {
                return Err(CANCEL.into());
            }
            model.ocr = provider::OcrMode::Vision;
            let im = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
                .map_err(|_| ocr::FAILED)?
                .into_rgba8();
            let (w, h) = im.dimensions();
            let mut pixels = im.into_raw();
            for p in pixels.as_chunks_mut::<4>().0 {
                p.swap(0, 2)
            }
            let crop = Crop {
                width: w as i32,
                height: h as i32,
                pixels,
            };
            let reply = translation::confirmed_image(
                0,
                &crop,
                Context {
                    base: &dir,
                    choice,
                    key: native::key,
                    missing: SETUP,
                },
                || false,
            )
            .ok_or(CANCEL)?;
            return Ok(json!({"src":reply.src,"text":reply.result?}));
        }
        let layout = native::layout(&GrayImage::from_png(bytes)?)?;
        if action == "ocr" {
            return Ok(json!({"text":layout.text}));
        }
        let reply = translation::screenshot(
            0,
            Ok(layout.text),
            Context {
                base: &dir,
                choice,
                key: native::key,
                missing: SETUP,
            },
            || false,
        )
        .ok_or(CANCEL)?;
        let boxes: Vec<_> = layout
            .boxes
            .iter()
            .map(|r| [r.left, r.top, r.right, r.bottom])
            .collect();
        Ok(json!({"src":reply.src,"text":reply.result?,"boxes":boxes}))
    }
}
