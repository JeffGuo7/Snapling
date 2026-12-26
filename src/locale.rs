//! Four built-in locales. Persist the user's choices, never any text.
//! Native UI and worker threads read the same small immutable snapshot.
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    sync::atomic::{AtomicU32, Ordering},
};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Language {
    #[default]
    Zh = 1,
    En,
    Ja,
    Ko,
}
use Language::*;
pub const LANGUAGES: [Language; 4] = [Zh, En, Ja, Ko];
impl Language {
    pub fn tag(self) -> &'static str {
        match self {
            Zh => "zh-CN",
            En => "en-US",
            Ja => "ja-JP",
            Ko => "ko-KR",
        }
    }
    pub fn native(self) -> &'static str {
        match self {
            Zh => "简体中文",
            En => "English (US)",
            Ja => "日本語",
            Ko => "한국어",
        }
    }
    pub fn prompt(self) -> &'static str {
        match self {
            Zh => "Chinese",
            En => "English",
            Ja => "Japanese",
            Ko => "Korean",
        }
    }
    pub fn from_tag(tag: &str) -> Option<Self> {
        let prefix = tag.split(['-', '_', '.']).next()?;
        LANGUAGES
            .into_iter()
            .find(|lang| lang.tag()[..2].eq_ignore_ascii_case(prefix))
    }
    pub fn name(self) -> &'static str {
        t(match self {
            Zh => "中文",
            En => "英语",
            Ja => "日语",
            Ko => "韩语",
        })
    }
    pub fn font(self) -> &'static str {
        match self {
            Zh => "Microsoft YaHei UI",
            En => "Segoe UI",
            Ja => "Yu Gothic UI",
            Ko => "Malgun Gothic",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preferences {
    pub system: Language,
    pub ui: Option<Language>,
    pub target: Option<Language>,
    pub ocr: Option<Language>,
    pub font: i32,
}
pub const MIN_FONT: i32 = 14;
pub const DEFAULT_FONT: i32 = 18;
pub const MAX_FONT: i32 = 26;
impl Default for Preferences {
    fn default() -> Self {
        Self {
            system: Zh,
            ui: None,
            target: None,
            ocr: None,
            font: DEFAULT_FONT,
        }
    }
}
impl Preferences {
    pub fn display(self) -> Language {
        self.ui.unwrap_or(self.system)
    }
    pub fn destination(self, source: Language) -> Language {
        if let Some(lang) = self.target {
            return lang;
        }
        let ui = self.display();
        if source != ui {
            ui
        } else if ui == En {
            Zh
        } else {
            En
        }
    }
    pub fn ocr_priority(self) -> &'static [&'static str] {
        match (self.ocr, self.display()) {
            (Some(Zh), _) => &["zh-hans", "zh"],
            (Some(En), _) => &["en"],
            (Some(Ja), _) => &["ja"],
            (Some(Ko), _) => &["ko"],
            (None, En) => &["en", "zh-hans", "zh", "ja", "ko"],
            (None, Ja) => &["ja", "en", "zh", "ko"],
            (None, Ko) => &["ko", "en", "zh", "ja"],
            (None, Zh) => &["zh-hans", "zh", "en", "ja", "ko"],
        }
    }
    fn pack(self) -> u32 {
        let flag = |v: Option<Language>| v.map_or(0, |lang| lang as u32);
        self.system as u32
            | flag(self.ui) << 3
            | flag(self.target) << 6
            | flag(self.ocr) << 9
            | (self.font.clamp(MIN_FONT, MAX_FONT) as u32) << 12
    }
    fn unpack(v: u32) -> Self {
        let lang = |n: u32| {
            LANGUAGES
                .get((((v >> n) & 7) as usize).wrapping_sub(1))
                .copied()
        };
        Self {
            system: lang(0).unwrap_or_default(),
            ui: lang(3),
            target: lang(6),
            ocr: lang(9),
            font: (v >> 12) as i32,
        }
    }
    pub fn load(path: &Path, system: Language) -> Self {
        let mut data = Vec::new();
        let root: Value = fs::File::open(path)
            .ok()
            .and_then(|f| f.take(4097).read_to_end(&mut data).ok())
            .filter(|&n| n <= 4096)
            .and_then(|_| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
        let pref = |key: &str| root[key].as_str().and_then(Language::from_tag);
        let font = root["fontSize"]
            .as_i64()
            .filter(|&n| (MIN_FONT as i64..=MAX_FONT as i64).contains(&n))
            .map_or(DEFAULT_FONT, |n| n as i32);
        Self {
            system,
            ui: pref("language"),
            target: pref("translateTo"),
            ocr: pref("recognize"),
            font,
        }
    }
    pub fn save(self, path: &Path) -> std::io::Result<()> {
        let value = json!({"language":self.ui.map(Language::tag),"translateTo":self.target.map(Language::tag),
             "recognize":self.ocr.map(Language::tag),"fontSize":self.font.clamp(MIN_FONT,MAX_FONT)});
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut f = fs::File::create_new(&tmp)?;
        let output = f
            .write_all(value.to_string().as_bytes())
            .and_then(|_| f.sync_all());
        drop(f);
        if let Err(e) = output.and_then(|_| fs::rename(&tmp, path)) {
            let _ = fs::remove_file(tmp);
            return Err(e);
        }
        Ok(())
    }
    pub fn apply(self) {
        ACTIVE.store(self.pack(), Ordering::Release)
    }
}

static ACTIVE: AtomicU32 = AtomicU32::new((DEFAULT_FONT as u32) << 12 | 1);
pub fn prefs() -> Preferences {
    Preferences::unpack(ACTIVE.load(Ordering::Acquire))
}
pub fn ui() -> Language {
    prefs().display()
}

include!(concat!(env!("OUT_DIR"), "/messages.rs"));
pub fn message(lang: Language, key: &str) -> &str {
    if lang == Zh {
        return key;
    }
    MESSAGES
        .binary_search_by(|(name, _)| name.cmp(&key))
        .ok()
        .map_or(key, |i| MESSAGES[i].1[lang as usize - 2])
}
pub fn t(key: &str) -> &str {
    message(ui(), key)
}

/// Format translated UI copy without interpreting placeholders in the values.
pub fn render(key: &str, args: &[&str]) -> String {
    let mut out = String::new();
    for (i, part) in t(key).split("{}").enumerate() {
        if i > 0
            && let Some(v) = args.get(i - 1)
        {
            out.push_str(v)
        }
        out.push_str(part);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn language_fallback_direction_and_storage() {
        assert_eq!(Language::from_tag("ja_JP.UTF-8"), Some(Ja));
        assert_eq!(Language::from_tag("Ko-kr"), Some(Ko));
        assert_eq!(Language::from_tag("zz"), None);
        for ui in LANGUAGES {
            for lang in LANGUAGES {
                let p = Preferences {
                    system: ui,
                    ui: None,
                    target: None,
                    ocr: Some(lang),
                    font: 22,
                };
                assert_eq!(Preferences::unpack(p.pack()), p);
                assert!(p.ocr_priority()[0].starts_with(&lang.tag()[..2]));
                let auto = Preferences { ocr: None, ..p };
                assert!(auto.ocr_priority()[0].starts_with(&ui.tag()[..2]));
                assert_ne!(p.destination(lang), lang);
                if lang != ui {
                    assert_eq!(p.destination(lang), ui)
                }
                for target in LANGUAGES {
                    let fixed = Preferences {
                        ui: Some(ui),
                        target: Some(target),
                        ..p
                    };
                    assert_eq!(Preferences::unpack(fixed.pack()), fixed);
                    assert_eq!(fixed.destination(lang), target);
                }
            }
        }
        let path =
            std::env::temp_dir().join(format!("snapling-test-{}-locale.json", std::process::id()));
        let p = Preferences {
            system: En,
            ui: Some(Ja),
            target: Some(Ko),
            ocr: Some(Zh),
            font: 16,
        };
        p.save(&path).unwrap();
        assert_eq!(Preferences::load(&path, En), p);
        fs::write(
            &path,
            br#"{"language":"xx","fontSize":8000,"translateTo":"blabla"}"#,
        )
        .unwrap();
        assert_eq!(Preferences::load(&path, Zh), Preferences::default());
        fs::remove_file(path).unwrap();
    }
}
