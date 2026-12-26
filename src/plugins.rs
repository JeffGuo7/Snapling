//! Static system tools and data-only user plugins share the same launcher.
//! An installed file is snapshotted after validation, never watched or executed.
pub mod builtins;
mod manifest;
mod pipeline;
use crate::tools::{self, Action, Filter, Icon, Search};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

type Result<T> = std::result::Result<T, String>;
const LIMIT: u64 = 32 * 1024;
const MAX_CUSTOM: usize = 64;
const ICONS: [&str; 11] = [
    "calculator",
    "units",
    "notes",
    "ocr",
    "picker",
    "package",
    "text",
    "code",
    "spark",
    "link",
    "transfer",
];
const RESERVED: &[&str] = &[
    "插件",
    "插件管理",
    "导入插件",
    "插件中心",
    "plugin",
    "plugins",
    "import",
    "设置",
    "settings",
    "模型",
    "模型设置",
    "服务商",
    "密钥",
    "model",
    "截图识别",
    "唤醒",
    "快捷键",
    "鼠标中键",
    "中键",
    "hotkey",
    "唤醒与快捷键",
    "退出",
    "退出轻划",
    "翻译这段文字",
    "开机自启",
];
#[derive(Debug, Clone)]
pub enum Kind {
    Calculator,
    Units,
    Notes,
    Extract,
    Picker,
    Local(Vec<pipeline::Step>),
    Model(String),
    LanTransfer,
}

#[derive(Clone, Debug)]
pub struct Plugin {
    pub id: String,
    pub name: String,
    pub description: String,
    pub aliases: Vec<String>,
    pub version: String,
    pub icon: Icon,
    pub kind: Kind,
    pub pinned: bool,
    raw: Option<Value>,
    keys: Vec<String>,
    detail: String,
}
impl Plugin {
    pub fn system(&self) -> bool {
        self.raw.is_none()
    }
    pub fn permission(&self) -> &'static str {
        match self.kind {
            Kind::Model(_) => "在线模型 · 每次确认",
            Kind::LanTransfer => "局域网传文件 · 手动开启共享",
            Kind::Local(_) => "本地文本处理",
            _ => "系统插件",
        }
    }
    pub fn transform(&self, text: &str) -> Result<String> {
        match &self.kind {
            Kind::Local(steps) => pipeline::transform(steps, text),
            Kind::Calculator => builtins::calculate(text),
            Kind::Units => builtins::convert(text),
            _ => Err("此插件需要宿主提供对应的能力。".into()),
        }
    }
    /// Only manifest data is portable. No preferences, input or keys.
    pub fn manifest(&self) -> Result<Vec<u8>> {
        let raw = self.raw.as_ref().ok_or("内置工具无须导出。")?;
        let bytes = serde_json::to_vec(raw).map_err(|_| "无法生成插件文件。")?;
        Self::parse(&bytes)?;
        Ok(bytes)
    }
    pub fn compare(&self, previous: &Self) -> Difference {
        if self.raw == previous.raw {
            return Difference::Same;
        }
        fn parts(s: &str) -> impl Iterator<Item = u32> + '_ {
            s.split('.').filter_map(|x| x.parse::<u32>().ok())
        }
        match parts(&self.version).cmp(parts(&previous.version)) {
            std::cmp::Ordering::Greater => Difference::Newer,
            std::cmp::Ordering::Less => Difference::Older,
            std::cmp::Ordering::Equal => Difference::Modified,
        }
    }
    fn index(&mut self) {
        self.detail = self.description.to_lowercase();
        self.keys = std::iter::once(&self.name)
            .chain(&self.aliases)
            .map(|s| s.to_lowercase())
            .collect();
    }
    fn rank(&self, q: &str) -> Option<u8> {
        self.keys
            .iter()
            .enumerate()
            .filter_map(|(n, w)| {
                if w == q {
                    Some(u8::from(n > 0))
                } else if w.starts_with(q) {
                    Some(2)
                } else if w.contains(q) {
                    Some(3)
                } else {
                    None
                }
            })
            .min()
    }
    pub fn open(file: &Path) -> Result<Self> {
        if !file
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("snapling"))
        {
            return Err("请选择 .snapling 插件文件。".into());
        }
        Self::parse(&read(file, LIMIT)?)
    }
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() as u64 > LIMIT {
            return Err("插件文件不能超过 32 KiB。".into());
        }
        let raw: Value = manifest::decode(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
            .map_err(|e| format!("插件 JSON 格式有误，第 {} 行。", e.line()))?;
        Self::from_value(raw, true)
    }
    fn from_value(raw: Value, check_example: bool) -> Result<Self> {
        fields(
            &raw,
            &[
                "schema",
                "id",
                "version",
                "name",
                "description",
                "aliases",
                "icon",
                "prompt",
                "steps",
                "capability",
                "example",
            ],
        )?;
        if raw["schema"].as_u64() != Some(1) {
            return Err("插件格式版本暂不支持，当前支持 schema 1。".into());
        }
        let id = string(&raw, "id", 3, 64)?;
        if !id.contains('.')
            || !id.split('.').all(|part| {
                !part.is_empty()
                    && !part.starts_with('-')
                    && !part.ends_with('-')
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            })
            || id.starts_with("system.")
            || id.starts_with("snapling.")
        {
            return Err("请使用独立插件 ID，例如 studio.word-count。".into());
        }
        let version = string(&raw, "version", 5, 20)?;
        if version.split('.').count() != 3
            || !version
                .split('.')
                .all(|n| n.parse::<u32>().is_ok_and(|v| v.to_string() == n))
        {
            return Err("版本号应为三段数字，例如 1.0.0。".into());
        }
        let name = label(&raw["name"], 24)?;
        let description = label(&raw["description"], 72)?;
        let aliases = raw["aliases"]
            .as_array()
            .filter(|a| a.len() <= 12)
            .ok_or("aliases 应为不超过 12 项的数组。")?
            .iter()
            .map(|a| label(a, 32))
            .collect::<Result<Vec<_>>>()?;
        let icon = ICONS
            .iter()
            .position(|k| raw["icon"] == *k)
            .ok_or("请选择轻划内置图标。")?;
        let kind = match (raw.get("steps"), raw.get("prompt"), raw.get("capability")) {
            (Some(list), None, None) => {
                let steps = list
                    .as_array()
                    .filter(|a| (1..=16).contains(&a.len()))
                    .ok_or("需要 1 至 16 个处理步骤。")?;
                Kind::Local(
                    steps
                        .iter()
                        .map(pipeline::Step::parse)
                        .collect::<Result<_>>()?,
                )
            }
            (None, Some(_), None) => {
                let prompt = string(&raw, "prompt", 1, 2048)?;
                if prompt.trim().is_empty() || raw.get("example").is_some() {
                    return Err("模型指令不能为空，且不能带本地测试。".into());
                }
                Kind::Model(prompt)
            }
            (None, None, Some(capability)) => {
                if capability != "lan-transfer" || raw.get("example").is_some() {
                    return Err("仅支持 lan-transfer 宿主能力，且不能带本地测试。".into());
                }
                Kind::LanTransfer
            }
            _ => return Err("请在 steps、prompt 和 capability 中选择一种插件模式。".into()),
        };
        let mut entry = Self {
            id,
            name,
            aliases,
            description,
            version,
            icon: Icon::Plugin(101 + icon as u16),
            kind,
            pinned: true,
            keys: vec![],
            detail: String::new(),
            raw: None,
        };
        entry.index();
        for (n, k) in entry.keys.iter().enumerate() {
            if entry.keys[..n].contains(k)
                || RESERVED.contains(&k.as_str())
                || tools::TOOLS
                    .iter()
                    .any(|t| t.rank(k).is_some_and(|r| r <= 1))
            {
                return Err(format!("名称或别名「{k}」重复或已由轻划使用。"));
            }
        }
        if let Some(test) = raw.get("example") {
            fields(test, &["input", "output"])?;
            let input = string(test, "input", 1, 4096)?;
            let output = string(test, "output", 0, 16384)?;
            if check_example && entry.transform(&input)? != output {
                return Err("插件的本地示例测试未通过。".into());
            }
        }
        entry.raw = Some(raw);
        Ok(entry)
    }
}

fn clean(value: &str, limit: usize) -> bool {
    value.chars().count() <= limit && !value.chars().any(|c| {
        let control = c.is_control() && !matches!(c, '\n' | '\r' | '\t');
        control || matches!(c, '\u{061c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
    })
}
fn label(value: &Value, max: usize) -> Result<String> {
    value
        .as_str()
        .filter(|v| {
            !v.is_empty() && v.trim() == *v && clean(v, max) && !v.chars().any(char::is_control)
        })
        .map(str::to_owned)
        .ok_or_else(|| format!("名称、描述和别名需要 1 至 {max} 字的单行文字，首尾不留空格。"))
}
fn string(value: &Value, key: &str, minimum: usize, max: usize) -> Result<String> {
    value[key]
        .as_str()
        .filter(|v| v.chars().count() >= minimum && clean(v, max))
        .map(str::to_owned)
        .ok_or_else(|| format!("{key} 字段需要 {minimum} 至 {max} 字的有效文字。"))
}
fn fields(v: &Value, allowed: &[&str]) -> Result<()> {
    let map = v.as_object().ok_or("插件需要 JSON 对象。")?;
    if map.keys().any(|key| !allowed.contains(&key.as_str())) {
        return Err("插件含有不支持的字段，无法导入。".into());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difference {
    Same,
    Modified,
    Newer,
    Older,
}

#[derive(Clone)]
pub struct Catalog {
    pub entries: Vec<Plugin>,
}
impl Default for Catalog {
    fn default() -> Self {
        let mut entries = Vec::new();
        for (i, (kind, id, name, aliases, description)) in [
            (
                Kind::Calculator,
                "calculator",
                "计算器",
                "计算 jsq calc calculator",
                "输入算式，例如 (128+32)×85%",
            ),
            (
                Kind::Units,
                "units",
                "单位换算",
                "换算 dw 换单位 unit units",
                "输入数值和单位，例如 10 km 转 m",
            ),
            (
                Kind::Notes,
                "notes",
                "速记",
                "便笺 便签 笔记 sj note notes",
                "一条本地便笺，回车保存，清空后回车删除",
            ),
            (
                Kind::Extract,
                "extract",
                "提取文字",
                "文字识别 提取 tq extract",
                "框选后回车，本机识别，无需翻译",
            ),
            (
                Kind::Picker,
                "picker",
                "屏幕取色",
                "颜色拾取 取色 qs picker color",
                "点击复制 HEX 色值，Esc 取消",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let mut plugin = Plugin {
                id: format!("system.{id}"),
                name: name.into(),
                description: description.into(),
                aliases: aliases.split_whitespace().map(str::to_owned).collect(),
                icon: Icon::Plugin(101 + i as u16),
                version: String::new(),
                kind,
                pinned: false,
                raw: None,
                keys: vec![],
                detail: String::new(),
            };
            plugin.index();
            entries.push(plugin);
        }
        Self { entries }
    }
}

fn read(path: &Path, max: u64) -> Result<Vec<u8>> {
    let mut bytes = vec![];
    if !path.is_file() {
        return Err("请选择普通插件文件。".into());
    }
    let file = fs::File::open(path).map_err(|_| "无法打开插件文件。")?;
    if !file.metadata().is_ok_and(|m| m.is_file() && m.len() <= max) {
        return Err("文件过大或不是普通文件。".into());
    }
    file.take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "无法读取插件文件。")?;
    if bytes.len() as u64 > max {
        return Err("插件数据超过大小限制。".into());
    }
    Ok(bytes)
}

impl Catalog {
    pub fn find(&self, id: &str) -> Option<usize> {
        self.entries.iter().position(|p| p.id == id)
    }
    fn add(&mut self, mut p: Plugin) -> Result<usize> {
        if p.system() {
            return Err("系统插件由轻划提供。".into());
        }
        for other in self.entries.iter().filter(|other| other.id != p.id) {
            if let Some(key) = p.keys.iter().find(|k| other.keys.contains(k)) {
                return Err(format!(
                    "「{key}」已被「{}」使用，请修改名称或别名。",
                    other.name
                ));
            }
        }
        if let Some(i) = self.find(&p.id) {
            p.pinned = self.entries[i].pinned;
            self.entries[i] = p;
            return Ok(i);
        }
        if self.entries.iter().filter(|p| !p.system()).count() >= MAX_CUSTOM {
            return Err("最多安装 64 个自定义插件，请先移除不用的插件。".into());
        }
        self.entries.push(p);
        Ok(self.entries.len() - 1)
    }
    fn document(&self) -> Value {
        let custom: Vec<_> = self.entries.iter().filter_map(|p| p.raw.as_ref()).collect();
        let home: Vec<_> = self
            .entries
            .iter()
            .filter(|p| p.pinned)
            .map(|p| &p.id)
            .collect();
        json!({"schema":1,"home":home,"plugins":custom})
    }
    pub fn load(path: &Path) -> Result<Self> {
        let mut catalog = Self::default();
        if !path.try_exists().map_err(|_| "无法检查插件配置。")? {
            return Ok(catalog);
        }
        let bytes = read(path, (MAX_CUSTOM as u64 + 2) * LIMIT)?;
        let value: Value =
            manifest::decode(&bytes).map_err(|_| "插件配置损坏。请备份并检查 plugins.json。")?;
        fields(&value, &["schema", "home", "plugins"])?;
        if value["schema"] != 1 {
            return Err("插件配置版本不兼容。".into());
        }
        let custom = value["plugins"]
            .as_array()
            .filter(|a| a.len() <= MAX_CUSTOM)
            .ok_or("插件列表格式错误。")?;
        for raw in custom {
            let plugin = Plugin::from_value(raw.clone(), false)?;
            if catalog.find(&plugin.id).is_some() {
                return Err("插件 ID 重复。".into());
            }
            catalog.add(plugin)?;
        }
        let pinned = value["home"]
            .as_array()
            .filter(|a| a.len() <= catalog.entries.len())
            .ok_or("插件首页配置错误。")?;
        for entry in &mut catalog.entries {
            entry.pinned = pinned.iter().any(|id| id == &entry.id);
        }
        Ok(catalog)
    }
    pub fn prepare_import(&self, plugins: Vec<Plugin>) -> Result<Self> {
        if plugins.is_empty() || plugins.len() > MAX_CUSTOM {
            return Err(format!("一次可导入 1 至 {MAX_CUSTOM} 个插件。"));
        }
        let mut next = self.clone();
        let mut seen = std::collections::HashSet::new();
        for p in plugins {
            if !seen.insert(p.id.clone()) {
                return Err(format!("一次只能导入一个版本的「{}」。", p.id));
            }
            next.add(p)?;
        }
        Ok(next)
    }
    pub fn change(&mut self, path: &Path, edit: Change) -> Result<()> {
        let next = match edit {
            Change::Install(plugin) => return self.change(path, Change::Import(vec![*plugin])),
            Change::Import(plugins) => self.prepare_import(plugins)?,

            Change::Pin(index) => {
                let mut next = self.clone();
                let p = next.entries.get_mut(index).ok_or("插件不存在。")?;
                p.pinned = !p.pinned;
                next
            }
            Change::Remove(index) => {
                let mut next = self.clone();
                if !next.entries.get(index).is_some_and(|p| !p.system()) {
                    return Err("无法移除系统插件。".into());
                }
                next.entries.remove(index);
                next
            }
        };
        if let Some(d) = path.parent() {
            fs::create_dir_all(d).map_err(|_| "不能创建插件配置目录。")?;
        }
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path.with_extension("lock"))
            .map_err(|_| "无法写入插件目录。")?;
        lock.try_lock()
            .map_err(|_| "插件配置正在更新，请稍后重试。")?;
        if Self::load(path)?.document() != self.document() {
            return Err("插件列表已更新，请重新打开后再试。".into());
        }
        let data = next.document().to_string();
        if data.len() as u64 > (MAX_CUSTOM as u64 + 2) * LIMIT {
            return Err("插件配置过大。".into());
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut file = fs::File::create_new(&tmp).map_err(|_| "无法创建插件临时文件。")?;
        let result = file
            .write_all(data.as_bytes())
            .and_then(|_| file.sync_all());
        drop(file);
        if result.and_then(|_| fs::rename(&tmp, path)).is_err() {
            let _ = fs::remove_file(tmp);
            return Err("保存失败，原插件配置已保留。".into());
        }
        *self = next;
        Ok(())
    }
    /// Home intentionally stays small. Unpinned tools still work by name.
    pub fn search(&self, search: &mut Search, text: &str, manage: bool) {
        self.search_scoped(search, text, manage.then_some(Filter::All));
    }
    /// Only the manager searches descriptions. A pasted sentence in the
    /// launcher should not accidentally run a plugin with that description.
    pub fn search_scoped(&self, search: &mut Search, text: &str, filter: Option<Filter>) {
        let q = text.trim().to_lowercase();
        search.update_with(
            if filter == Some(Filter::Imported) {
                &[]
            } else {
                tools::TOOLS
            },
            &q,
            filter.is_some(),
            self.entries.iter().enumerate().filter_map(|(i, p)| {
                match filter {
                    Some(Filter::Home) if !p.pinned => return None,
                    Some(Filter::Imported) if p.system() => return None,
                    Some(Filter::BuiltIn) if !p.system() => return None,
                    None if q.is_empty() && !p.pinned => return None,
                    _ => {}
                }
                let rank = if q.is_empty() {
                    0
                } else {
                    p.rank(&q).or_else(|| {
                        filter?;
                        if p.id == q {
                            Some(1)
                        } else if p.id.contains(&q) {
                            Some(4)
                        } else if p.detail.contains(&q) {
                            Some(5)
                        } else {
                            None
                        }
                    })?
                };
                Some((rank, Action::Plugin(i)))
            }),
        );
    }
}
pub enum Change {
    Install(Box<Plugin>),
    Import(Vec<Plugin>),
    Pin(usize),
    Remove(usize),
}

#[cfg(test)]
mod tests;
