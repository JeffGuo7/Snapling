//! Built-in commands. Matching only reads metadata; executing a hit is explicit.
pub mod home;
use std::borrow::Cow;
mod pages;
pub use pages::Pages;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Filter {
    #[default]
    All,
    Home,
    BuiltIn,
    Imported,
}
impl Filter {
    pub const LIST: [Self; 4] = [Self::All, Self::Home, Self::BuiltIn, Self::Imported];
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Command {
    Translate,
    Capture,
}

#[derive(Clone, Copy, Debug)]
pub enum Icon {
    Translate,
    Keyboard,
    Sliders,
    Plugin(u16),
    Capture,
}

/// An alternative way to find the same command. It never runs a second action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Hint {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub description: &'static str,
}

#[derive(Clone, Copy)]
pub struct Tool {
    /// Stable across label changes, localization and registry reordering.
    pub id: &'static str,
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub description: &'static str,
    pub hints: &'static [Hint],
    pub icon: Icon,
    pub command: Command,
}

pub const TRANSLATE_ICON: Icon = Icon::Translate;

pub static TOOLS: &[Tool] = &[
    Tool {
        id: "translate",
        name: "翻译",
        aliases: &[
            "fy",
            "fanyi",
            "translate",
            "translation",
            "英汉",
            "中英互译",
            "翻訳",
            "翻譯",
            "번역",
            "translate text",
        ],
        description: "输入或粘贴文字，自动识别语言",
        hints: &[],
        icon: TRANSLATE_ICON,
        command: Command::Translate,
    },
    Tool {
        id: "capture",
        name: "截图",
        aliases: &[
            "jt",
            "jietu",
            "screenshot",
            "capture",
            "snip",
            "截屏",
            "画面切取",
            "スクリーンショット",
            "キャプチャ",
            "화면 캡처",
            "캡처",
        ],
        description: "框选后按 T 翻译，回车复制，S 保存",
        hints: &[Hint {
            name: "截图翻译",
            aliases: &[
                "截屏翻译",
                "ocr",
                "translate screenshot",
                "画面翻訳",
                "화면 번역",
            ],
            description: "框选文字后按 T，在图上查看译文",
        }],
        icon: Icon::Capture,
        command: Command::Capture,
    },
];

// Built-in names and keywords are already lowercase. Avoid allocating a
// lowercase copy per alias on every keystroke, including for Chinese queries.
pub(crate) fn folded(word: &str) -> Cow<'_, str> {
    if word.chars().any(char::is_uppercase) {
        Cow::Owned(word.to_lowercase())
    } else {
        Cow::Borrowed(word)
    }
}

impl Hint {
    fn keywords(&self) -> impl Iterator<Item = &'static str> {
        std::iter::once(self.name).chain(self.aliases.iter().copied())
    }
}

impl Tool {
    fn keywords(&self) -> impl Iterator<Item = &'static str> {
        std::iter::once(self.name)
            .chain(self.aliases.iter().copied())
            .chain(self.hints.iter().flat_map(Hint::keywords))
    }

    pub fn hint(&self, query: &str) -> Option<&Hint> {
        self.hints.iter().find(|hint| {
            hint.keywords()
                .any(|word| word.eq_ignore_ascii_case(query.trim()))
        })
    }

    pub(crate) fn rank(&self, query: &str) -> Option<u8> {
        let mut best = None;
        for (index, word) in self.keywords().enumerate() {
            let word = folded(word);
            if word == query {
                return Some(if index == 0 { 0 } else { 1 });
            }
            if word.starts_with(query) {
                best = Some(2);
            } else if best.is_none() && word.contains(query) {
                best = Some(3);
            }
        }
        best
    }
}

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub enum Action {
    #[default]
    None,
    Tool(usize),
    Plugin(usize),
    Manage,
    Install,
    Library,
    Layout,
    Listing(usize),
    GetPlugin(usize),
    StoreTab(u8),
    Reload,
    Languages,
    About,
    Zoom(i8),
    Original,
    Filter(Filter),
    Page(bool),
    More(usize),
    Pin(usize),
    Remove(usize),
    TranslateText,
    Assistant,
    Dictate,
    Approve,
    ReviewDetails,
    UseResult,
    Submit,
    Settings,
    Wake,
    Startup,
    CopySource,
    Compare,
    CopyImage,
    SaveImage,
    Back,
    Dismiss,
    Exit,
    Copy,
    Paste,
    Input,
    Capture,
    Retry,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Target {
    Tool(&'static str),
    Literal,
    Preference(Action),
}

/// A transient return address. Never retain query text or an index into TOOLS.
#[derive(Default, Clone, Copy, Debug, Eq, PartialEq)]
pub struct Position {
    target: Option<Target>,
    first: usize,
}

impl Action {
    fn target(self, tools: &[Tool]) -> Option<Target> {
        match self {
            Action::Tool(i) => tools.get(i).map(|t| Target::Tool(t.id)),
            Action::TranslateText => Some(Target::Literal),
            Action::Wake
            | Action::Settings
            | Action::Plugin(_)
            | Action::Manage
            | Action::Listing(_)
            | Action::Library
            | Action::About
            | Action::Assistant
            | Action::Languages
            | Action::Install => Some(Target::Preference(self)),
            _ => None,
        }
    }
}

#[derive(Default, PartialEq, Eq)]
pub struct Search {
    pub results: Vec<Action>,
    pub selected: usize,
    pub first: usize,
}
impl Search {
    pub fn update(&mut self, tools: &[Tool], text: &str) {
        self.update_with(tools, text, false, std::iter::empty());
    }
    pub(crate) fn update_with(
        &mut self,
        tools: &[Tool],
        text: &str,
        manage: bool,
        extra: impl Iterator<Item = (u8, Action)>,
    ) {
        self.selected = 0;
        self.first = 0;
        self.results.clear();
        let q = folded(text.trim());
        if q.is_empty() {
            self.results.extend((0..tools.len()).map(Action::Tool));
            self.results.extend(extra.map(|(_, action)| action));
            return;
        }
        // Stable metadata-only match. Ties preserve registry order.
        let mut ranked: Vec<_> = tools
            .iter()
            .enumerate()
            .filter_map(|(i, t)| t.rank(&q).map(|r| (r, Action::Tool(i))))
            .chain(extra)
            .collect();
        ranked.sort_by_key(|(r, _)| *r);
        self.results
            .extend(ranked.into_iter().map(|(_, action)| action));
        if !manage {
            self.results.push(Action::TranslateText);
        }
    }
    pub fn current(&self) -> Action {
        self.results.get(self.selected).copied().unwrap_or_default()
    }
    pub fn position(&self, tools: &[Tool]) -> Position {
        Position {
            target: self.current().target(tools),
            first: self.first,
        }
    }
    pub fn restore(&mut self, tools: &[Tool], saved: Position, page: usize) {
        let selected = saved.target.and_then(|target| {
            self.results
                .iter()
                .position(|a| a.target(tools) == Some(target))
        });
        self.selected = selected.unwrap_or_default();
        self.first = saved.first;
        self.keep_visible(page);
    }
    pub fn select(&mut self, action: Action, page: usize) -> bool {
        let Some(row) = self.results.iter().position(|&a| a == action) else {
            return false;
        };
        self.selected = row;
        self.keep_visible(page);
        true
    }
    pub fn step(&mut self, delta: i32, page: usize) {
        let n = self.results.len();
        if n == 0 {
            return;
        }
        self.selected = (self.selected as i32 + delta).rem_euclid(n as i32) as usize;
        self.keep_visible(page);
    }
    fn keep_visible(&mut self, page: usize) {
        let page = page.max(1);
        self.first = self
            .first
            .min(self.results.len().saturating_sub(page))
            .min(self.selected)
            .max((self.selected + 1).saturating_sub(page));
    }
}
#[derive(Debug, PartialEq)]
pub enum MiddleAction {
    Pass,
    Translate,
    Panel,
}

pub fn middle_action(enabled: bool, panel: bool, modified: bool, selected: bool) -> MiddleAction {
    if !enabled || modified {
        MiddleAction::Pass
    } else if selected {
        MiddleAction::Translate
    } else if panel {
        MiddleAction::Panel
    } else {
        MiddleAction::Pass
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registry_identifiers_and_exact_keywords_are_unique() {
        use std::collections::HashSet;
        let mut keys = HashSet::new();
        let mut ids = HashSet::new();
        for tool in TOOLS {
            assert!(!tool.id.is_empty());
            assert!(ids.insert(tool.id), "duplicate tool id {}", tool.id);
            for word in tool.keywords() {
                assert!(!word.trim().is_empty());
                assert!(keys.insert(folded(word)), "ambiguous keyword {word}");
            }
        }
        assert_eq!(ids, HashSet::from(["translate", "capture"]));
    }

    #[test]
    fn alternate_labels_do_not_create_more_tools() {
        let mut search = Search::default();
        let capture = &TOOLS[1];
        for q in ["截图翻译", " 截屏翻译 ", "OCR"] {
            search.update(TOOLS, q);
            assert_eq!(search.results, [Action::Tool(1), Action::TranslateText]);
            let hint = capture.hint(q).unwrap();
            assert_eq!(hint.name, "截图翻译");
            assert!(hint.description.contains("按 T"));
        }
        assert!(capture.hint("jt").is_none());
        assert!(capture.hint("翻译").is_none());
    }

    #[test]
    fn restore_by_id_after_reordering_and_resizing() {
        let mut tools = ["one", "two", "three", "four", "five", "six", "seven"]
            .map(|id| Tool { id, ..TOOLS[0] });
        let mut search = Search::default();
        search.update(&tools, "");
        assert!(search.select(Action::Tool(5), 3));
        let position = search.position(&tools);
        assert_eq!((search.selected, search.first), (5, 3));

        tools.swap(5, 6);
        search.update(&tools, "");
        search.restore(&tools, position, 2);
        assert_eq!((search.selected, search.first), (6, 5));
        search.restore(&tools, position, 6);
        assert_eq!((search.selected, search.first), (6, 1));
        search.update(&tools[..6], "");
        search.restore(&tools[..6], position, 3);
        assert_eq!((search.selected, search.first), (0, 0));
        assert!(!search.select(Action::Tool(99), 3));
        assert_eq!(search.current(), Action::Tool(0));

        search.update(&tools, "fy");
        search.step(-1, 3);
        let literal = search.position(&tools);
        search.update(&tools[..5], "fy");
        search.restore(&tools[..5], literal, 3);
        assert_eq!(search.current(), Action::TranslateText);
        assert_eq!(search.first, 3);
    }

    #[test]
    fn exact_alias_prefix_and_substring_keep_stable_order() {
        let tools = ["dbtool", "Tools", "TOOL", "toolkit", "factory"].map(|name| Tool {
            name,
            aliases: if name == "factory" { &["tool"] } else { &[] },
            ..TOOLS[0]
        });
        let mut search = Search::default();
        search.update(&tools, " tOOL ");
        assert_eq!(
            search.results,
            [
                Action::Tool(2),
                Action::Tool(4),
                Action::Tool(1),
                Action::Tool(3),
                Action::Tool(0),
                Action::TranslateText
            ]
        );
    }

    #[test]
    fn search_and_literal_content() {
        let mut search = Search::default();
        for (q, id) in [
            ("中英互译", 0),
            ("FanYi", 0),
            (" fy ", 0),
            ("jt", 1),
            ("截图", 1),
            ("截图翻译", 1),
            ("screenshot", 1),
        ] {
            search.update(TOOLS, q);
            assert_eq!(search.results, [Action::Tool(id), Action::TranslateText]);
        }
        search.update(TOOLS, "翻译");
        assert_eq!(
            search.results,
            [Action::Tool(0), Action::Tool(1), Action::TranslateText]
        );
        search.update(TOOLS, "Please take a screenshot.");
        assert_eq!(search.results, [Action::TranslateText]);
        search.update(TOOLS, " ");
        assert_eq!(search.results.len(), TOOLS.len());
    }
    #[test]
    fn more_tools_do_not_need_new_slots() {
        let mut tools = [
            "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m",
        ]
        .map(|id| Tool {
            id,
            name: "工具",
            aliases: &["shared"],
            ..TOOLS[0]
        });
        tools[10].name = "shared";
        let mut list = Search::default();
        list.update(&tools, "shared");
        assert_eq!(list.current(), Action::Tool(10));
        list.update(&tools, "");
        for i in 0..tools.len() {
            assert_eq!(list.current(), Action::Tool(i));
            assert!((list.first..list.first + 5).contains(&i));
            list.step(1, 5)
        }
        assert_eq!((list.first, list.selected), (0, 0));
        list.step(-1, 5);
        assert_eq!((list.first, list.selected), (8, 12));
    }

    #[test]
    #[ignore = "synthetic matching benchmark without UI or model calls"]
    fn search_bench() {
        use std::{hint::black_box, time::Instant};
        let queries = [
            "",
            "j",
            "JT",
            "翻译",
            "截图翻译",
            "capture",
            "OCR",
            "A complete sentence.",
        ];
        for n in [2, 7, 100] {
            // Repeat the same vocabulary to exercise ties and large result sets.
            let tools: Vec<_> = TOOLS.iter().copied().cycle().take(n).collect();
            let mut search = Search::default();
            let mut samples = Vec::with_capacity(800);
            for i in 0..880 {
                let query = queries[i % queries.len()];
                let start = Instant::now();
                search.update(black_box(&tools), black_box(query));
                black_box(&search.results);
                if i >= 80 {
                    samples.push(start.elapsed().as_nanos());
                }
            }
            samples.sort_unstable();
            println!("{n} tools ns: median {} p95 {}", samples[400], samples[759]);
        }
    }
}
