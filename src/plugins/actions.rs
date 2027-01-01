//! Declarative plugin actions. The manifest never supplies a file path or executable.
use super::{Result, fields, label, pipeline, valid_id};
use crate::locale::t;
use serde_json::Value;
use std::collections::BTreeMap;
pub const INVALID: &str = "插件操作无效，请检查类型、标识和参数。";
pub const PERMISSION: &str = "所选表格 · 本机只读";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    Duplicate,
    Missing,
    Predicate,
}

#[derive(Clone, Debug)]
pub struct Named<T> {
    pub id: String,
    pub name: String,
    pub body: T,
    localized: BTreeMap<String, String>,
}
impl<T> Named<T> {
    pub fn title(&self) -> &str {
        self.localized
            .get(crate::locale::ui().tag())
            .unwrap_or(&self.name)
    }
    pub fn names(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.name).chain(self.localized.values())
    }
}
impl PluginAction {
    pub fn parse_all(raw: &Value) -> Result<Vec<Self>> {
        fields(
            raw,
            &[
                "schema",
                "id",
                "name",
                "version",
                "aliases",
                "description",
                "locales",
                "icon",
                "actions",
            ],
        )?;
        let owner = raw["id"].as_str().ok_or(INVALID)?;
        if !valid_id(owner) || owner.starts_with("mcp.") || owner.starts_with("skill.") {
            return Err(INVALID.into());
        }
        let list = raw["actions"]
            .as_array()
            .filter(|a| (1..=4).contains(&a.len()))
            .ok_or(INVALID)?;
        let mut out: Vec<Self> = vec![];
        for v in list {
            let slug = label(&v["id"], 32)?;
            if slug.contains('.') || !valid_id(&format!("action.{slug}")) {
                return Err(INVALID.into());
            }
            let id = format!("{owner}/{slug}");
            let body = Operation::parse(v)?;
            let mut localized = BTreeMap::new();
            if let Some(labels) = v.get("locales") {
                fields(labels, &["zh-CN", "en-US", "ja-JP", "ko-KR"])?;
                for (lang, text) in labels.as_object().ok_or(INVALID)? {
                    localized.insert(lang.clone(), label(text, 32)?);
                }
            }
            let item = Self {
                id,
                name: label(&v["name"], 32)?,
                body,
                localized,
            };
            if out.iter().any(|other| {
                other.id == item.id
                    || other
                        .names()
                        .any(|a| item.names().any(|b| a.to_lowercase() == b.to_lowercase()))
            }) {
                return Err(INVALID.into());
            }
            out.push(item);
        }
        Ok(out)
    }
}

pub type PluginAction = Named<Operation>;
pub type Inspection = Named<Check>;

#[derive(Clone, Debug)]
pub struct Check {
    pub columns: Vec<String>,
    pub rule: Rule,
    pub wasm_hex: Option<String>,
}
impl std::ops::Deref for Inspection {
    type Target = Check;
    fn deref(&self) -> &Check {
        &self.body
    }
}
#[derive(Clone, Debug)]
pub enum Operation {
    Table(Check),
    Text(Vec<pipeline::Step>),
    Workflow { text: bool, tools: Vec<String> },
    Media(Media),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Media {
    Gray,
    Mono,
    ImageInfo,
    AudioInfo,
}
impl Media {
    pub fn ext(self) -> &'static str {
        match self {
            Self::Gray | Self::ImageInfo => "png",
            Self::Mono | Self::AudioInfo => "wav",
        }
    }
    pub fn returns_text(self) -> bool {
        matches!(self, Self::ImageInfo | Self::AudioInfo)
    }
    pub fn name(self) -> &'static str {
        t(match self {
            Self::Gray => "PNG 转灰度",
            Self::Mono => "WAV 转单声道",
            Self::ImageInfo => "PNG 图片信息",
            Self::AudioInfo => "WAV 音频信息",
        })
    }
}
impl PluginAction {
    pub fn table(&self) -> Option<Inspection> {
        let Operation::Table(check) = &self.body else {
            return None;
        };
        Some(Named {
            id: self.id.clone(),
            name: self.name.clone(),
            localized: self.localized.clone(),
            body: check.clone(),
        })
    }
    pub fn takes_text(&self) -> bool {
        matches!(
            self.body,
            Operation::Text(_) | Operation::Workflow { text: true, .. }
        )
    }
    pub fn summary(&self) -> String {
        match &self.body {
            Operation::Table(check) => check.columns.join(" + "),
            Operation::Text(_) => t("本地文本处理").into(),
            Operation::Workflow { tools, .. } => format!("{} · {}", t("组合操作"), tools.len()),
            Operation::Media(kind) => kind.name().into(),
        }
    }
    pub fn transform(&self, input: &str) -> Result<String> {
        let Operation::Text(steps) = &self.body else {
            return Err(INVALID.into());
        };
        pipeline::transform(steps, input)
    }
}
pub fn permission(ops: &[PluginAction]) -> &'static str {
    if ops
        .iter()
        .any(|x| matches!(x.body, Operation::Workflow { .. }))
    {
        "组合操作 · 逐项确认权限"
    } else if ops.iter().any(|x| matches!(x.body, Operation::Media(_))) {
        "本机文件 · 手动选择和另存"
    } else if ops.iter().any(|x| matches!(x.body, Operation::Table(_))) {
        PERMISSION
    } else {
        "本地文本处理"
    }
}
impl Operation {
    fn parse(v: &Value) -> Result<Self> {
        if let Some(list) = v.get("steps") {
            fields(v, &["id", "name", "locales", "steps"])?;
            let steps = list
                .as_array()
                .filter(|a| (1..=16).contains(&a.len()))
                .ok_or(INVALID)?;
            return Ok(Self::Text(
                steps
                    .iter()
                    .map(pipeline::Step::parse)
                    .collect::<Result<_>>()?,
            ));
        }
        if let Some(list) = v.get("workflow") {
            fields(v, &["id", "name", "locales", "workflow", "input"])?;
            let text = match v["input"].as_str() {
                Some("none") => false,
                Some("text") => true,
                _ => return Err(INVALID.into()),
            };
            let tools = list
                .as_array()
                .filter(|a| (1..=4).contains(&a.len()))
                .ok_or(INVALID)?
                .iter()
                .map(|x| label(x, 120))
                .collect::<Result<Vec<_>>>()?;
            if tools.iter().any(|id| {
                id.starts_with("skill.")
                    || id.starts_with("mcp.")
                    || !id.bytes().all(|b| {
                        b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-/".contains(&b)
                    })
                    || id.split('/').count() > 2
                    || id.split('/').any(str::is_empty)
                    || id == ".."
                    || id.contains("..")
                    || id.starts_with('.')
                    || id.ends_with('.')
            }) {
                return Err(INVALID.into());
            }
            return Ok(Self::Workflow { text, tools });
        }
        if let Some(media) = v.get("media") {
            fields(v, &["id", "name", "locales", "media"])?;
            return Ok(Self::Media(match media.as_str() {
                Some("png-gray") => Media::Gray,
                Some("wav-mono") => Media::Mono,
                Some("png-info") => Media::ImageInfo,
                Some("wav-info") => Media::AudioInfo,
                _ => return Err(INVALID.into()),
            }));
        }
        fields(v, &["id", "name", "rule", "columns", "locales", "wasmHex"])?;
        let rule = match v["rule"].as_str() {
            Some("duplicates") => Rule::Duplicate,
            Some("missing") => Rule::Missing,
            Some("predicate") => Rule::Predicate,
            _ => return Err(INVALID.into()),
        };
        let mut columns = Vec::new();
        for c in v["columns"]
            .as_array()
            .filter(|a| (1..=8).contains(&a.len()))
            .ok_or(INVALID)?
        {
            let text = label(c, 64)?;
            if columns.contains(&text) {
                return Err(INVALID.into());
            }
            columns.push(text);
        }
        let wasm_hex = match (rule, v.get("wasmHex")) {
            (Rule::Predicate, Some(value)) if columns.len() == 2 => {
                let hex = value.as_str().ok_or(INVALID)?;
                if decode_wasm(hex).is_none() {
                    return Err(INVALID.into());
                }
                Some(hex.to_owned())
            }
            (Rule::Predicate, _) | (_, Some(_)) => return Err(INVALID.into()),
            _ => None,
        };
        Ok(Self::Table(Check {
            columns,
            rule,
            wasm_hex,
        }))
    }
}
/// Only check transport and header here. The worker validates all sections and fuel.
pub fn decode_wasm(hex: &str) -> Option<Vec<u8>> {
    if hex.len() > 16384
        || !hex.len().is_multiple_of(2)
        || !hex.bytes().all(|byte| byte.is_ascii_hexdigit())
        || !hex.starts_with("0061736d01000000")
    {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok())
        .collect()
}
