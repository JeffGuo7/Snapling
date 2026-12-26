//! Built-in commands. Matching only reads metadata; executing a hit is explicit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Command {
    Translate,
    Capture,
}

#[derive(Clone, Copy)]
pub enum Icon {
    Translate,
    Letter(&'static str, u32),
    Capture,
}

pub struct Tool {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub description: &'static str,
    pub icon: Icon,
    pub command: Command,
}

pub const TRANSLATE_ICON: Icon = Icon::Translate;

pub static TOOLS: &[Tool] = &[
    Tool {
        name: "翻译",
        aliases: &[
            "fy",
            "fanyi",
            "translate",
            "translation",
            "英汉",
            "中英互译",
        ],
        description: "中英互译",
        icon: TRANSLATE_ICON,
        command: Command::Translate,
    },
    Tool {
        name: "截图",
        aliases: &[
            "jt",
            "jietu",
            "screenshot",
            "capture",
            "snip",
            "截屏",
            "截图翻译",
            "截屏翻译",
            "ocr",
        ],
        description: "框选后翻译、复制或保存",
        icon: Icon::Capture,
        command: Command::Capture,
    },
];

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub enum Action {
    #[default]
    None,
    Tool(usize),
    TranslateText,
    Submit,
    Settings,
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

#[derive(Default, PartialEq, Eq)]
pub struct Search {
    pub results: Vec<Action>,
    pub selected: usize,
    pub first: usize,
}
impl Search {
    pub fn update(&mut self, tools: &[Tool], text: &str) {
        let lower = text.trim().to_lowercase();
        let q = lower.as_str();
        self.selected = 0;
        self.first = 0;
        self.results.clear();
        // Keep declaration order among equal matches. Never run plugins while typing.
        let mut ranked: Vec<_> = tools
            .iter()
            .enumerate()
            .filter_map(|(id, t)| {
                let best = std::iter::once(t.name)
                    .chain(t.aliases.iter().copied())
                    .enumerate()
                    .filter_map(|(index, word)| {
                        let name = word.to_lowercase();
                        if q.is_empty() || index == 0 && name == q {
                            Some(0)
                        } else if name == q {
                            Some(1)
                        } else if name.starts_with(q) {
                            Some(2)
                        } else if name.contains(q) {
                            Some(3)
                        } else {
                            None
                        }
                    })
                    .min()?;
                Some((best, id))
            })
            .collect();
        ranked.sort_unstable();
        self.results
            .extend(ranked.into_iter().map(|(_, i)| Action::Tool(i)));
        // Literal words such as "capture" can still be translated.
        if !q.is_empty() {
            self.results.push(Action::TranslateText)
        }
    }
    pub fn current(&self) -> Action {
        self.results.get(self.selected).copied().unwrap_or_default()
    }
    pub fn step(&mut self, delta: i32, page: usize) {
        let n = self.results.len();
        if n == 0 {
            return;
        }
        self.selected = (self.selected as i32 + delta).rem_euclid(n as i32) as usize;
        self.first = self
            .first
            .min(self.selected)
            .max((self.selected + 1).saturating_sub(page.max(1)));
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
        let mut tools: Vec<_> = (0..13)
            .map(|_| Tool {
                name: "工具",
                aliases: &["shared"],
                ..TOOLS[0]
            })
            .collect();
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
}
