//! Stateless Pi dispatch. No credential access before validating the request
//! and an explicitly configured service. Local OCR is independent of Pi.
pub(crate) mod process;
use crate::provider;
use std::path::Path;

pub struct Reply {
    pub id: usize,
    pub src: String,
    pub result: Result<String, String>,
}

pub struct Context<'a> {
    pub base: &'a Path,
    pub choice: Option<provider::Choice>,
    pub missing: &'static str,
    pub key: fn(&str) -> Option<String>,
}

pub fn confirmed_image(
    id: usize,
    crop: &crate::ocr::Crop,
    context: Context<'_>,
    stale: impl Fn() -> bool,
) -> Option<Reply> {
    if stale() {
        return None;
    }
    let (src, result) = match context
        .choice
        .filter(provider::Choice::configured)
        .ok_or_else(|| context.missing.to_owned())
        .and_then(|choice| provider::vision(context.base, &choice, crop, context.key, &stale))
    {
        Ok((src, text)) => (src, Ok(text)),
        Err(e) => (String::new(), Err(e)),
    };
    (!stale()).then_some(Reply { id, src, result })
}

pub fn translate(
    id: usize,
    input: Result<String, &'static str>,
    context: Context<'_>,
    stale: impl Fn() -> bool,
) -> Option<Reply> {
    dispatch(id, input, context, stale, false)
}

pub fn screenshot(
    id: usize,
    input: Result<String, &'static str>,
    context: Context<'_>,
    stale: impl Fn() -> bool,
) -> Option<Reply> {
    dispatch(id, input, context, stale, true)
}

fn dispatch(
    id: usize,
    input: Result<String, &'static str>,
    context: Context<'_>,
    stale: impl Fn() -> bool,
    layout: bool,
) -> Option<Reply> {
    if stale() {
        return None;
    }
    let (src, error) = match input {
        Ok(text) => (text, None),
        Err(err) => (String::new(), Some(err)),
    };
    let result = if let Some(e) = error {
        Err(e.to_owned())
    } else if src.trim().is_empty() {
        Err("请输入或粘贴要翻译的文字。".into())
    } else if src.chars().count() > 4096 {
        Err("文字超过 4096 个字符，请分段翻译。".into())
    } else if let Some(choice) = context.choice.filter(provider::Choice::configured) {
        if stale() {
            return None;
        }
        (context.key)(&choice.provider)
            .ok_or_else(|| provider::KEY_ERROR.to_owned())
            .and_then(|secret| {
                provider::translate(context.base, &choice, secret, &src, layout, &stale)
            })
    } else {
        Err(context.missing.into())
    };
    (!stale()).then_some(Reply { id, src, result })
}

#[cfg(test)]
mod tests {
    use super::*;
    use provider::{Choice, OcrMode};

    fn context() -> Context<'static> {
        Context {
            base: Path::new("."),
            choice: Some(Choice {
                provider: "deepseek".into(),
                model: "demo".into(),
                ocr: Default::default(),
            }),
            missing: "请先选择在线模型",
            key: |_| panic!("unexpected credential access"),
        }
    }

    #[test]
    fn reject_before_credentials_or_network() {
        assert!(translate(1, Ok("hello".into()), context(), || true).is_none());
        for input in [
            Err("未识别"),
            Ok(String::new()),
            Ok(" \n".into()),
            Ok("字".repeat(4097)),
        ] {
            let reply = translate(1, input, context(), || false).unwrap();
            assert!(reply.result.is_err());
        }
    }

    #[test]
    fn missing_or_retired_service_never_accesses_credentials() {
        let image = crate::ocr::Crop {
            width: 1,
            height: 1,
            pixels: vec![0; 4],
        };
        for choice in [
            None,
            Some(Choice {
                provider: "offline".into(),
                model: "OPUS-MT".into(),
                ocr: OcrMode::Vision,
            }),
        ] {
            let ctx = || Context {
                choice: choice.clone(),
                ..context()
            };
            for reply in [
                translate(7, Ok("sample".into()), ctx(), || false),
                screenshot(7, Ok("File\nOpen".into()), ctx(), || false),
                confirmed_image(7, &image, ctx(), || false),
            ] {
                let reply = reply.unwrap();
                assert_eq!(reply.id, 7);
                assert_eq!(reply.result.unwrap_err(), ctx().missing);
            }
        }
    }

    #[test]
    fn missing_key_never_switches_service() {
        let ctx = Context {
            key: |name| {
                assert_eq!(name, "deepseek");
                None
            },
            ..context()
        };
        let reply = translate(3, Ok("sample".into()), ctx, || false).unwrap();
        assert_eq!(reply.result.unwrap_err(), provider::KEY_ERROR);
    }
}
