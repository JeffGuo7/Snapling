//! Static system tools and data-only user plugins share the same launcher.
//! An installed file is snapshotted after validation, never watched or executed.
pub mod actions;
pub mod builtins;
pub mod component;
mod manifest;
mod pipeline;
use crate::locale::render;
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
mod icons;
use icons::ICONS;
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
    // The schema 1 keyword set before UI localization. Keep these fixed so
    // a new builtin translation cannot disable existing user catalogs.
    "翻译",
    "fy",
    "fanyi",
    "translate",
    "translation",
    "英汉",
    "中英互译",
    "截图",
    "jt",
    "jietu",
    "screenshot",
    "capture",
    "snip",
    "截屏",
    "截图翻译",
    "截屏翻译",
    "ocr",
];
fn reserved(key: &str, multilingual: bool) -> bool {
    RESERVED.contains(&key)
        || multilingual
            && (tools::TOOLS
                .iter()
                .any(|t| t.rank(key).is_some_and(|r| r <= 1))
                || matches!(
                    key,
                    "manage plugins"
                        | "拡張"
                        | "プラグイン"
                        | "プラグイン管理"
                        | "플러그인"
                        | "플러그인 관리"
                        | "読み込む"
                        | "가져오기"
                        | "语言"
                        | "界面语言"
                        | "language"
                        | "languages"
                        | "言語"
                        | "언어"
                        | "字号"
                        | "font"
                        | "插件库"
                        | "插件市场"
                        | "library"
                        | "ストア"
                        | "資料室"
                        | "자료실"
                        | "設定"
                        | "설정"
                        | "shortcuts"
                        | "キー"
                        | "起動とキー設定"
                        | "단축키"
                        | "호출 및 단축키"
                        | "models"
                        | "モデル"
                        | "モデル設定"
                        | "모델"
                        | "모델 설정"
                ))
}

/// Closed dispatch table. No parameters or code can come from the manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalTool {
    Pdf,
    Images,
    Rename,
    Qr,
    Diff,
    Find,
    Shots,
    Clips,
}
impl LocalTool {
    pub fn title(self) -> &'static str {
        match self {
            Self::Pdf => "PDF 工具箱",
            Self::Images => "图片批量处理",
            Self::Rename => "批量重命名",
            Self::Qr => "二维码生成",
            Self::Diff => "文本差异对比",
            Self::Find => "文件搜索",
            Self::Shots => "截图回看",
            Self::Clips => "剪贴板暂存",
        }
    }
    pub fn icon(self) -> u16 {
        119 + self as u16
    }
}

#[derive(Debug, Clone)]
pub enum Kind {
    Calculator,
    Units,
    Notes,
    Extract,
    Picker,
    Local(Vec<pipeline::Step>),
    Actions(Vec<actions::PluginAction>),
    Model(String),
    LanTransfer,
    Inventory,
    Component,
    Window(LocalTool),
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
    pub fn display_name(&self) -> &str {
        if self.system() {
            return crate::locale::t(&self.name);
        }
        self.raw
            .as_ref()
            .and_then(|v| v["locales"][crate::locale::ui().tag()]["name"].as_str())
            .unwrap_or(&self.name)
    }
    pub fn summary(&self) -> &str {
        if self.system() {
            return crate::locale::t(&self.description);
        }
        self.raw
            .as_ref()
            .and_then(|v| v["locales"][crate::locale::ui().tag()]["description"].as_str())
            .unwrap_or(&self.description)
    }
    pub fn system(&self) -> bool {
        self.raw.is_none()
    }
    pub fn permission(&self) -> &'static str {
        crate::locale::t(match self.kind {
            Kind::Model(_) => "在线模型 · 每次确认",
            Kind::LanTransfer => "局域网传文件 · 手动开启共享",
            Kind::Component if self.id == component::SHEETS => "独立表格插件 · 本机运行",
            Kind::Component => "独立配音组件 · 本机运行",
            Kind::Inventory => "库存核对 · 仅本机",
            Kind::Window(k) => k.title(),
            Kind::Local(_) => "本地文本处理",
            Kind::Actions(ref ops) => actions::permission(ops),
            _ => "系统插件",
        })
    }
    /// Tools with their own host surface. An agent can request the window,
    /// never pass it arguments, select files or activate its controls.
    pub fn host_window(&self) -> bool {
        matches!(
            self.kind,
            Kind::Window(_) | Kind::Inventory | Kind::LanTransfer | Kind::Extract | Kind::Picker
        )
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
                    Some(u8::from(n > 0 && self.system()))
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
    /// Directly invoke unambiguous file actions from a typed or dictated search.
    /// Text actions still open the input prompt and plugin aliases show the menu.
    pub fn direct_action(&self, query: &str) -> bool {
        matches!(&self.kind, Kind::Actions(actions) if actions.iter().any(|a|
            !a.takes_text() && a.names().any(|n|n.eq_ignore_ascii_case(query.trim()))))
    }
    pub fn exact_match(&self, query: &str) -> bool {
        let query = tools::folded(query.trim());
        self.keys.iter().any(|key| key == query.as_ref())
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
            .map_err(|e| render("插件 JSON 格式有误，第 {} 行。", &[&e.line().to_string()]))?;
        Self::from_value(raw, true)
    }
    fn from_value(raw: Value, check_example: bool) -> Result<Self> {
        fields(
            &raw,
            &[
                "schema",
                "actions",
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
                "locales",
            ],
        )?;
        let actions = match raw["schema"].as_u64() {
            Some(1) if raw.get("actions").is_none() => None,
            Some(2) => Some(actions::PluginAction::parse_all(&raw)?),
            _ => return Err("插件格式版本暂不支持，当前支持 schema 1 和 2。".into()),
        };
        let id = string(&raw, "id", 3, 64)?;
        if !valid_id(&id) {
            return Err("请使用独立插件 ID，例如 studio.word-count。".into());
        }
        let version = string(&raw, "version", 5, 20)?;
        if library::version(&version).is_none() {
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
            (None, None, None) if actions.is_some() => {
                Kind::Actions(actions.ok_or(actions::INVALID)?)
            }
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
            (None, None, Some(capability)) => match (capability.as_str(), raw.get("example")) {
                (Some("lan-transfer"), None) => Kind::LanTransfer,
                (Some("voiceover"), None)
                    if id == "studio.voiceover" && raw["icon"] == "voiceover" =>
                {
                    Kind::Component
                }
                (Some("sheets"), None) if id == component::SHEETS && raw["icon"] == "inventory" => {
                    Kind::Component
                }
                (Some("inventory-check"), None) => Kind::Inventory,
                (Some("pdf-tools"), None) => Kind::Window(LocalTool::Pdf),
                (Some("batch-images"), None) => Kind::Window(LocalTool::Images),
                (Some("batch-rename"), None) => Kind::Window(LocalTool::Rename),
                (Some("qr-code"), None) => Kind::Window(LocalTool::Qr),
                (Some("text-diff"), None) => Kind::Window(LocalTool::Diff),
                (Some("file-search"), None) => Kind::Window(LocalTool::Find),
                (Some("recent-shots"), None) => Kind::Window(LocalTool::Shots),
                (Some("clip-shelf"), None) => Kind::Window(LocalTool::Clips),
                _ => return Err("不支持此宿主能力，或包含了本地测试。".into()),
            },
            _ => return Err("请在 steps、prompt 和 capability 中选择一种插件模式。".into()),
        };
        if (id == component::SHEETS || id == "studio.voiceover" || raw["icon"] == "voiceover")
            && !matches!(kind, Kind::Component)
        {
            return Err("不支持此宿主能力，或包含了本地测试。".into());
        }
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
            if entry.keys[..n].contains(k) || reserved(k, raw.get("locales").is_some()) {
                return Err(render("名称或别名「{}」重复或已由轻划使用。", &[k]));
            }
        }
        if let Some(locales) = raw.get("locales") {
            let map = locales
                .as_object()
                .filter(|x| !x.is_empty())
                .ok_or("locales 需要至少一种语言。")?;
            for (lang, copy) in map {
                if !crate::locale::LANGUAGES.iter().any(|l| l.tag() == lang) {
                    return Err("语言代码仅支持 zh-CN、en-US、ja-JP 和 ko-KR。".into());
                }
                fields(copy, &["name", "description"])?;
                let name = label(&copy["name"], 32)?.to_lowercase();
                let desc = label(&copy["description"], 96)?;
                if !entry.keys.contains(&name) {
                    if reserved(&name, true) {
                        return Err(render("名称或别名「{}」重复或已由轻划使用。", &[&name]));
                    }
                    entry.keys.push(name);
                }
                entry.detail.push(' ');
                entry.detail.push_str(&desc.to_lowercase());
            }
        }
        if let Kind::Actions(actions) = &entry.kind {
            for key in actions
                .iter()
                .flat_map(|a| a.names())
                .map(|s| s.to_lowercase())
            {
                if reserved(&key, true) {
                    return Err(actions::INVALID.into());
                }
                if !entry.keys.contains(&key) {
                    entry.keys.push(key)
                }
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

pub mod library;
fn valid_id(id: &str) -> bool {
    id.len() <= 64
        && id.contains('.')
        && !id.starts_with("system.")
        && !id.starts_with("snapling.")
        && id.split('.').all(|part| {
            !part.is_empty()
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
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
        .ok_or_else(|| {
            render(
                "名称、描述和别名需要 1 至 {} 字的单行文字，首尾不留空格。",
                &[&max.to_string()],
            )
        })
}
fn string(value: &Value, key: &str, minimum: usize, max: usize) -> Result<String> {
    value[key]
        .as_str()
        .filter(|v| v.chars().count() >= minimum && clean(v, max))
        .map(str::to_owned)
        .ok_or_else(|| {
            render(
                "{} 字段需要 {} 至 {} 字的有效文字。",
                &[key, &minimum.to_string(), &max.to_string()],
            )
        })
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

struct CatalogLock(fs::File);
impl CatalogLock {
    fn acquire(path: &Path) -> Result<Self> {
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path.with_extension("lock"))
            .map_err(|_| "无法写入插件目录。")?;
        lock.try_lock().map_err(|err| match err {
            fs::TryLockError::WouldBlock => "插件配置正在更新，请稍后重试。",
            fs::TryLockError::Error(_) => "无法写入插件目录。",
        })?;
        Ok(Self(lock))
    }
}

impl Drop for CatalogLock {
    fn drop(&mut self) {
        // Closing a handle alone can leave the lock alive in a concurrently
        // started child. End the transaction explicitly on every return path.
        let _ = self.0.unlock();
    }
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
            for lang in crate::locale::LANGUAGES {
                let name = crate::locale::message(lang, &plugin.name).to_lowercase();
                if !plugin.keys.contains(&name) {
                    plugin.keys.push(name);
                }
                plugin.detail.push(' ');
                plugin
                    .detail
                    .push_str(&crate::locale::message(lang, &plugin.description).to_lowercase());
            }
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
            let legacy = p
                .raw
                .as_ref()
                .is_some_and(|raw| raw.get("locales").is_none());
            let keys = if legacy && other.system() {
                &other.keys[..1 + other.aliases.len()]
            } else {
                &other.keys[..]
            };
            if let Some(key) = p.keys.iter().find(|k| keys.contains(k)) {
                return Err(render(
                    "「{}」已被「{}」使用，请修改名称或别名。",
                    &[key, other.display_name()],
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
            if raw["schema"] == 2
                && serde_json::to_vec(raw).map_or(true, |b| b.len() > LIMIT as usize)
            {
                return Err("插件文件不能超过 32 KiB。".into());
            }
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
            return Err(render(
                "一次可导入 1 至 {} 个插件。",
                &[&MAX_CUSTOM.to_string()],
            ));
        }
        let mut next = self.clone();
        let mut seen = std::collections::HashSet::new();
        for p in plugins {
            if !seen.insert(p.id.clone()) {
                return Err(render("一次只能导入一个版本的「{}」。", &[&p.id]));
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
        let _lock = CatalogLock::acquire(path)?;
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
        for old in self.entries.iter().filter_map(component::Spec::for_plugin) {
            if !next
                .entries
                .iter()
                .filter_map(component::Spec::for_plugin)
                .any(|x| x == old)
            {
                old.remove(path)
            }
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
        let q = tools::folded(text.trim());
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
                        if p.id == q.as_ref() {
                            Some(1)
                        } else if p.id.contains(q.as_ref()) {
                            Some(4)
                        } else if p.detail.contains(q.as_ref()) {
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
