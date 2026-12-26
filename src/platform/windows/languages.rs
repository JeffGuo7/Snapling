//! Explicit choices. No system changes and no requests on menu selection.
use super::*;
use snapling::locale::{DEFAULT_FONT, LANGUAGES, Language, MAX_FONT, MIN_FONT, Preferences};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

pub const REFRESH: u32 = WM_APP + 71;
fn path() -> std::path::PathBuf {
    provider::config().with_file_name("preferences.json")
}
pub fn init() {
    let system = match unsafe { GetUserDefaultUILanguage() } & 0x3ff {
        4 => Language::Zh,
        17 => Language::Ja,
        18 => Language::Ko,
        _ => Language::En,
    };
    Preferences::load(&path(), system).apply();
}
pub fn change(settings: Preferences) -> bool {
    if settings == locale::prefs() {
        return false;
    }
    if settings.save(&path()).is_err() {
        notice(t("无法保存偏好设置，请检查程序目录写入权限。"));
        return false;
    }
    let switching = settings.display() != locale::ui();
    settings.apply();
    if switching {
        lan::relabel();
    }
    true
}
pub fn zoom(by: i8) -> bool {
    let mut settings = locale::prefs();
    settings.font = if by == 0 {
        DEFAULT_FONT
    } else {
        (settings.font + by as i32).clamp(MIN_FONT, MAX_FONT)
    };
    change(settings)
}

pub fn globe(s: &Surface, controls: &mut Controls, x: i32, top: i32, dpi: i32) {
    let z = |n: i32| (n * dpi + 48) / 96;
    let zone = rect(x, top, z(30), z(30));
    controls.add(zone, Action::Languages);
    let over = controls.hover == Action::Languages;
    if over {
        s.rounded(zone, z(7), MINT);
    }
    let ink = if over { TEAL } else { MUTED };
    let pen = (dpi * 15 / 960).max(1);
    let (cx, cy) = (x + z(15), top + z(15));
    let r = z(8);
    for half in [r, z(4)] {
        let ellipse: Vec<_> = (0..=32)
            .map(|step| {
                let angle = step as f32 * std::f32::consts::TAU / 32.0;
                (
                    cx + (angle.cos() * half as f32).round() as i32,
                    cy + (angle.sin() * r as f32).round() as i32,
                )
            })
            .collect();
        s.stroke(&ellipse, pen, ink);
    }
    s.stroke(&[(cx - r, cy), (cx + r, cy)], pen, ink)
}

unsafe fn group(
    menu: HMENU,
    base: usize,
    title: &str,
    selected: Option<Language>,
    default: &'static str,
) {
    let sub = CreatePopupMenu();
    if sub.is_null() {
        return;
    }
    for (i, value) in std::iter::once(None)
        .chain(LANGUAGES.into_iter().map(Some))
        .enumerate()
    {
        let flags = MF_STRING | if selected == value { MF_CHECKED } else { 0 };
        let label = value.map_or(default, Language::native);
        AppendMenuW(sub, flags, base + i, wide(label).as_ptr());
    }
    let caption = format!("{title}    {}", selected.map_or(default, Language::native));
    AppendMenuW(menu, MF_POPUP, sub as usize, wide(&caption).as_ptr());
}

pub unsafe fn append(menu: HMENU) {
    let prefs = locale::prefs();
    group(menu, 100, t("界面语言"), prefs.ui, t("跟随系统"));
    group(menu, 110, t("翻译为"), prefs.target, t("自动互译"));
    group(menu, 120, t("本机识别语言"), prefs.ocr, t("自动"));
    let sub = CreatePopupMenu();
    if !sub.is_null() {
        for n in MIN_FONT..=MAX_FONT {
            let flags = MF_STRING | if n == prefs.font { MF_CHECKED } else { 0 };
            let label = if n == DEFAULT_FONT {
                format!("{n}    {}", t("默认"))
            } else {
                n.to_string()
            };
            AppendMenuW(sub, flags, (130 + n) as usize, wide(&label).as_ptr());
        }
        let caption = format!("{}    {}", t("译文字号"), prefs.font);
        AppendMenuW(menu, MF_POPUP, sub as usize, wide(&caption).as_ptr());
    }
}
pub fn select(id: i32) -> bool {
    let mut prefs = locale::prefs();
    let language = |base: i32| LANGUAGES.get((id - base - 1) as usize).copied();
    match id {
        100..=104 => prefs.ui = language(100),
        110..=114 => prefs.target = language(110),
        120..=124 => prefs.ocr = language(120),
        144..=156 => prefs.font = id - 130,
        _ => return false,
    }
    change(prefs)
}
pub unsafe fn menu(h: HWND, p: POINT) -> i32 {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return 0;
    }
    append(menu);
    let ret = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTALIGN | TPM_NONOTIFY | TPM_RIGHTBUTTON,
        p.x,
        p.y,
        0,
        h,
        null(),
    );
    DestroyMenu(menu);
    ret
}
