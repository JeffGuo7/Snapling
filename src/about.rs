//! Public destinations shared by the launcher and the native desktop menus.
use crate::locale::{Language, message};

pub const EMAIL: &str = "guojeff7@gmail.com";
pub const VERSION: &str = concat!(
    "v",
    env!("CARGO_PKG_VERSION"),
    "  ·  ",
    env!("CARGO_PKG_LICENSE")
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    Website,
    Plugins,
    GitHub,
    Email,
}

impl Link {
    pub const ALL: [Self; 4] = [Self::Website, Self::Plugins, Self::GitHub, Self::Email];

    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Self::Website => message(lang, "官方网站"),
            Self::Plugins => message(lang, "轻划插件库"),
            Self::GitHub => "GitHub",
            Self::Email => message(lang, "联系作者"),
        }
    }

    pub fn address(self) -> &'static str {
        match self {
            Self::Website => "snapling.net",
            Self::Plugins => "plugins.snapling.net",
            Self::GitHub => "JeffGuo7/Snapling",
            Self::Email => EMAIL,
        }
    }

    pub fn url(self, lang: Language) -> String {
        match self {
            Self::Website => format!("https://{}/{}/", self.address(), &lang.tag()[..2]),
            Self::Plugins => format!("https://{}/?lang={}", self.address(), lang.tag()),
            Self::GitHub => env!("CARGO_PKG_REPOSITORY").into(),
            Self::Email => format!("mailto:{EMAIL}?subject=Snapling"),
        }
    }
}

// Only retain the last refresh outcome, never the URL or error text.
static REFRESH: std::sync::Mutex<Option<bool>> = std::sync::Mutex::new(None);
pub fn record_refresh(ok: bool) {
    if let Ok(mut last) = REFRESH.lock() {
        *last = Some(ok);
    }
}

/// Only fixed fields can leave the app. Never read credentials, notes, clipboard,
/// paths in user content, provider settings, window titles or error strings.
pub fn diagnostics(base: &std::path::Path, settings: &std::path::Path) -> String {
    use crate::locale::{prefs, t, ui};
    let status = |file: &std::path::Path| match file.metadata() {
        Ok(m) if m.is_file() && m.len() > 0 => "正常",
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "未找到",
        _ => "无法读取",
    };
    let kernel = base.join("kernel");
    let runtime = [
        if cfg!(windows) { "node.exe" } else { "node" },
        "pi.cjs",
        "models.json",
    ]
    .into_iter()
    .map(|name| status(&kernel.join(name)))
    .find(|s| *s != "正常")
    .unwrap_or("正常");
    let mut report = format!(
        "Snapling {} · {}\n{} {} · {} · {} px\n{}: {}",
        env!("CARGO_PKG_VERSION"),
        t("本机诊断"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        ui().tag(),
        prefs().font,
        t("翻译内核"),
        t(runtime)
    );
    for (key, file) in [
        ("插件配置", "plugins.json"),
        ("目录缓存", "plugin-index.json"),
    ] {
        report.push_str(&format!(
            "\n{}: {}",
            t(key),
            t(status(&settings.with_file_name(file)))
        ));
    }
    if let Ok(last) = REFRESH.lock()
        && let Some(ok) = *last
    {
        report.push_str(&format!(
            "\n{}: {}",
            t("上次刷新插件库"),
            t(if ok { "正常" } else { "刷新失败" })
        ));
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagnostics_never_exports_paths_or_file_content() {
        let dir = std::env::temp_dir().join(format!("secret-user-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("plugins.json");
        let empty = diagnostics(&dir, &file);
        std::fs::write(&file, b"sensitive-notes").unwrap();
        record_refresh(false);
        let report = diagnostics(&dir, &file);
        record_refresh(true);
        assert_ne!(report, diagnostics(&dir, &file));
        assert_ne!(empty, report);
        assert!(!report.contains("secret-user") && !report.contains("sensitive-notes"));
        assert!(report.contains(env!("CARGO_PKG_VERSION")));
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn localized_links_follow_display_language() {
        for (lang, code) in crate::locale::LANGUAGES
            .into_iter()
            .zip(["zh", "en", "ja", "ko"])
        {
            assert_eq!(
                Link::Website.url(lang),
                format!("https://snapling.net/{code}/")
            );
            assert_eq!(
                Link::Plugins.url(lang),
                format!("https://plugins.snapling.net/?lang={}", lang.tag())
            );
            assert_eq!(
                Link::GitHub.url(lang),
                format!("https://github.com/{}", Link::GitHub.address())
            );
            assert_eq!(
                Link::Email.url(lang),
                format!("mailto:{EMAIL}?subject=Snapling")
            );
            if lang != Language::Zh {
                for key in [
                    "关于轻划",
                    "官方网站",
                    "轻划插件库",
                    "联系作者",
                    "复制邮箱",
                    "官网、插件库、源代码与联系方式",
                ] {
                    assert_ne!(message(lang, key), key);
                }
            }
        }
    }
}
