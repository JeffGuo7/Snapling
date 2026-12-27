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

#[cfg(test)]
mod tests {
    use super::*;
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
