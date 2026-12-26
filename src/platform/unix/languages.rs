//! One-shot desktop preferences. Environment overrides never enter the file.
use super::{Result, config, native};
use snapling::locale::{self, LANGUAGES, Language, Preferences, t};
use std::os::unix::fs::DirBuilderExt;

pub(super) fn init() {
    let shell = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .find_map(|tag| Language::from_tag(&tag));
    #[cfg(target_os = "macos")]
    let shell = shell.or_else(native::system_language);
    let system = shell.unwrap_or(Language::En);
    let mut settings = config().map_or_else(
        |_| Preferences {
            system,
            ..Default::default()
        },
        |path| Preferences::load(&path.with_file_name("preferences.json"), system),
    );
    for (name, field) in [
        ("SNAPLING_LANG", &mut settings.ui),
        ("SNAPLING_TARGET", &mut settings.target),
        ("SNAPLING_OCR_LANG", &mut settings.ocr),
    ] {
        if let Ok(s) = std::env::var(name) {
            *field = Language::from_tag(&s);
        }
    }
    settings.apply();
    #[cfg(target_os = "macos")]
    native::language();
}

fn select(title: &str, items: &[&str], current: usize) -> Result<Option<usize>> {
    let labels: Vec<_> = items
        .iter()
        .enumerate()
        .map(|(i, text)| {
            if i == current {
                format!("✓  {text}")
            } else {
                text.to_string()
            }
        })
        .collect();
    let names: Vec<_> = labels.iter().map(String::as_str).collect();
    native::choose(title, &names)
}

pub(super) fn menu() -> Result<()> {
    let path = config()?.with_file_name("preferences.json");
    let mut saved = Preferences::load(&path, locale::prefs().system);
    let before = saved;
    let sections = [
        t("界面语言"),
        t("翻译为"),
        t("本机识别语言"),
        #[cfg(target_os = "macos")]
        t("译文字号"),
    ];
    let Some(group) = native::choose(t("语言与阅读"), &sections)? else {
        return Ok(());
    };
    if group < 3 {
        let (setting, default) = match group {
            0 => (&mut saved.ui, t("跟随系统")),
            1 => (&mut saved.target, t("自动互译")),
            _ => (&mut saved.ocr, t("自动")),
        };
        let options: Vec<_> = std::iter::once(None)
            .chain(LANGUAGES.into_iter().map(Some))
            .collect();
        let labels: Vec<_> = options
            .iter()
            .map(|item| item.map_or(default, Language::native))
            .collect();
        let current = options.iter().position(|item| item == setting).unwrap_or(0);
        let Some(index) = select(sections[group], &labels, current)? else {
            return Ok(());
        };
        *setting = options[index];
    }
    #[cfg(target_os = "macos")]
    if group == 3 {
        use locale::{DEFAULT_FONT, MAX_FONT, MIN_FONT};
        let sizes: Vec<_> = (MIN_FONT..=MAX_FONT)
            .map(|n| {
                if n == DEFAULT_FONT {
                    format!("{}  {}", n, t("默认"))
                } else {
                    n.to_string()
                }
            })
            .collect();
        let labels: Vec<_> = sizes.iter().map(String::as_str).collect();
        let Some(index) = select(sections[group], &labels, (saved.font - MIN_FONT) as usize)?
        else {
            return Ok(());
        };
        saved.font = MIN_FONT + index as i32;
    }
    if saved != before {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path.parent().unwrap())
            .map_err(|e| e.to_string())?;
        saved.save(&path).map_err(|e| e.to_string())?;
    }
    Ok(())
}
