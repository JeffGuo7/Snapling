//! A closed collection of local text transformations. No script evaluator,
//! network, paths or executable targets are accepted by the file format.
use super::{Result, clean, fields, string};
use serde_json::Value;
use std::fmt::Write;

#[derive(Clone, Debug)]
pub enum Step {
    Trim,
    Upper,
    Lower,
    Squeeze,
    NoSpace,
    Reverse,
    Count,
    Encode,
    Decode,
    Json(bool),
    Replace(String, String),
    Template(String),
}

impl Step {
    pub fn parse(value: &Value) -> Result<Self> {
        Ok(match value.as_str() {
            Some("trim") => Self::Trim,
            Some("upper") => Self::Upper,
            Some("lower") => Self::Lower,
            Some("squeeze") => Self::Squeeze,
            Some("nospace") => Self::NoSpace,
            Some("reverse") => Self::Reverse,
            Some("count") => Self::Count,
            Some("url_encode") => Self::Encode,
            Some("url_decode") => Self::Decode,
            Some("json_format") => Self::Json(true),
            Some("json_minify") => Self::Json(false),
            None if value["op"] == "replace" => {
                fields(value, &["op", "from", "to"])?;
                Self::Replace(string(value, "from", 1, 128)?, string(value, "to", 0, 256)?)
            }
            None if value["op"] == "template" => {
                fields(value, &["op", "value"])?;
                let t = string(value, "value", 1, 1024)?;
                if t.matches("{input}").count() != 1 {
                    return Err("模板必须包含且只包含一个 {input}。".into());
                }
                Self::Template(t)
            }
            _ => return Err("不支持这个处理步骤，请检查 steps。".into()),
        })
    }

    fn apply(&self, input: &str) -> Result<String> {
        Ok(match self {
            Self::Trim => input.trim().to_owned(),
            Self::Upper => input.to_uppercase(),
            Self::Lower => input.to_lowercase(),
            Self::Squeeze => input.split_whitespace().collect::<Vec<_>>().join(" "),
            Self::NoSpace => input.chars().filter(|c| !c.is_whitespace()).collect(),
            Self::Reverse => input.chars().rev().collect(),
            Self::Count => input.chars().count().to_string(),
            Self::Encode => {
                let mut out = String::new();
                for b in input.bytes() {
                    if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                        out.push(b as char);
                    } else {
                        let _ = write!(out, "%{b:02X}");
                    }
                }
                out
            }
            Self::Decode => {
                let mut out = Vec::new();
                let mut bytes = input.bytes();
                while let Some(b) = bytes.next() {
                    if b == b'%' {
                        let mut digit = || {
                            bytes
                                .next()
                                .and_then(|v| (v as char).to_digit(16))
                                .ok_or("百分号后需要两位十六进制数字。")
                        };
                        out.push((digit()? * 16 + digit()?) as u8);
                    } else {
                        out.push(b);
                    }
                }
                String::from_utf8(out).map_err(|_| "URL 中的文字不是有效的 UTF-8。")?
            }
            Self::Json(pretty) => {
                let value: Value =
                    serde_json::from_str(input).map_err(|_| "请输入有效的 JSON。")?;
                if *pretty {
                    serde_json::to_string_pretty(&value)
                } else {
                    serde_json::to_string(&value)
                }
                .map_err(|_| "无法格式化 JSON。")?
            }
            Self::Replace(from, to) => {
                if to.len() > from.len()
                    && input.len() + input.matches(from).count() * (to.len() - from.len()) > 65536
                {
                    return Err("替换结果过长。".into());
                }
                input.replace(from, to)
            }
            Self::Template(t) => t.replacen("{input}", input, 1),
        })
    }
}
pub fn transform(steps: &[Step], text: &str) -> Result<String> {
    if !clean(text, 4096) {
        return Err("请输入不超过 4096 字的普通文字。".into());
    }
    let mut value = text.to_owned();
    for step in steps {
        value = step.apply(&value)?;
        if !clean(&value, 16384) {
            return Err("结果过长或含不支持的控制字符。".into());
        }
    }
    Ok(value)
}
