//! The About panel uses only built-in artwork and fixed, local destinations.
use super::update::State;
use super::*;
use snapling::about::{EMAIL, Link, VERSION};

const WIDTH: i32 = 420;
const HEIGHT: i32 = 406;
const UPDATE: usize = 2;
const COPIED: usize = 1;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Item {
    Update,
    Link(Link),
    Copy,
    Diagnostics,
    Close,
}

const ITEMS: [Item; 8] = [
    Item::Update,
    Item::Link(Link::Website),
    Item::Link(Link::Plugins),
    Item::Link(Link::GitHub),
    Item::Link(Link::Email),
    Item::Copy,
    Item::Diagnostics,
    Item::Close,
];

fn bounds(item: Item, dpi: i32) -> RECT {
    let (x, y, w, h) = match item {
        Item::Update => (244, 80, 152, 36),
        Item::Link(Link::Website) => (12, 140, 396, 44),
        Item::Link(Link::Plugins) => (12, 186, 396, 44),
        Item::Link(Link::GitHub) => (12, 232, 396, 44),
        Item::Link(Link::Email) => (12, 294, 254, 60),
        Item::Copy => (272, 305, 124, 38),
        Item::Diagnostics => (24, 359, 372, 34),
        Item::Close => (374, 12, 32, 32),
    };
    let z = |v| (v * dpi + 48) / 96;
    rect(z(x), z(y), z(w), z(h))
}

fn hit(p: POINT, dpi: i32) -> Option<Item> {
    ITEMS
        .into_iter()
        .find(|&item| contains(bounds(item, dpi), p))
}

#[derive(Default)]
struct Page {
    hover: Option<Item>,
    focus: Option<Item>,
    copied: Option<Item>,
    client: update::Client,
}

impl Page {
    fn step(&mut self, reverse: bool) {
        let current = ITEMS.iter().position(|&i| Some(i) == self.focus);
        let n = ITEMS.len();
        let next = if reverse {
            (current.unwrap_or(0) + n - 1) % n
        } else {
            current.map_or(0, |i| (i + 1) % n)
        };
        self.focus = Some(ITEMS[next]);
        self.hover = None;
    }

    fn update_labels(&self, lang: locale::Language) -> (String, &'static str) {
        let tr = |key| locale::message(lang, key);
        if store::packaged() {
            return ("Microsoft Store".into(), tr("打开商店更新"));
        }
        let (text, button) = match &self.client.state {
            State::Idle => (format!("Windows x64  ·  {}", tr("稳定版")), "检查更新"),
            State::Checking => (tr("正在检查更新…").into(), "取消"),
            State::Current => (tr("已是最新版本").into(), "检查更新"),
            State::Available(r) => (
                format!("v{}  ·  {:.1} MiB", r.version, r.bytes as f64 / 1048576.),
                "更新并重启",
            ),
            State::Downloading(100) => (tr("正在校验…").into(), "取消"),
            State::Downloading(pct) => (format!("{}  {pct}%", tr("正在下载")), "取消"),
            State::Failed(e) => (tr(e.message()).into(), "重试"),
            State::Manual => (tr("发现新版本").into(), "前往官网下载"),
        };
        (text, tr(button))
    }

    fn paint(&self, dpi: i32, lang: locale::Language) -> Option<Surface> {
        let z = |v| (v * dpi + 48) / 96;
        let s = Surface::frame(z(WIDTH), z(HEIGHT))?;
        let r = |x, y, w, h| rect(z(x), z(y), z(w), z(h));
        let tr = |key| locale::message(lang, key);
        let line = DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS;
        s.fill(r(0, 0, WIDTH, HEIGHT), WHITE);
        s.icon(1, z(24), z(22), z(48));
        s.text(tr("关于轻划"), r(86, 18, 280, 31), z(20), true, DARK, line);
        s.text(VERSION, r(87, 48, 276, 22), z(13), false, MUTED, line);
        for y in [131, 285] {
            s.fill(rect(z(24), z(y), z(WIDTH - 48), 1), HAIRLINE);
        }

        for item in ITEMS {
            let area = bounds(item, dpi);
            let focused = self.focus == Some(item);
            let hot = focused || self.hover == Some(item);
            if hot {
                s.rounded(area, z(8), if focused { MINT } else { SOFT });
            }
            match item {
                Item::Update => {
                    let (status, label) = self.update_labels(lang);
                    let primary = matches!(self.client.state, State::Available(_));
                    let tint = match self.client.state {
                        State::Current | State::Available(_) => TEAL,
                        State::Failed(_) => color(0xa23c20),
                        _ => MUTED,
                    };
                    s.text(&status, r(24, 80, 212, 36), z(13), false, tint, line);
                    if let State::Downloading(pct) = self.client.state {
                        s.rounded(r(24, 116, 205, 3), z(1), SOFT);
                        if pct > 0 {
                            s.rounded(r(24, 116, 205 * i32::from(pct) / 100, 3), z(1), TEAL);
                        }
                    }
                    let active = hot || primary;
                    s.rounded(
                        area,
                        z(8),
                        if primary && hot {
                            color(0x05685e)
                        } else if active {
                            TEAL
                        } else {
                            MINT
                        },
                    );
                    s.label(label, area, z(13), if active { WHITE } else { TEAL }, true);
                }
                Item::Link(Link::Email) => {
                    s.text(
                        Link::Email.label(lang),
                        r(24, 300, 238, 20),
                        z(13),
                        false,
                        MUTED,
                        line,
                    );
                    s.text(EMAIL, r(24, 321, 238, 27), z(16), true, TEAL, line);
                }
                Item::Link(link) => {
                    let y = area.top;
                    s.text(
                        link.label(lang),
                        rect(z(24), y, z(122), z(44)),
                        z(15),
                        true,
                        if hot { TEAL } else { DARK },
                        line,
                    );
                    s.text(
                        link.address(),
                        rect(z(148), y, z(220), z(44)),
                        z(14),
                        false,
                        MUTED,
                        line,
                    );
                    let at = |x, dy| (z(x), y + z(dy));
                    s.stroke(&[at(381, 26), at(390, 17)], z(2), TEAL);
                    s.stroke(&[at(382, 17), at(390, 17), at(390, 25)], z(2), TEAL);
                }
                Item::Copy => {
                    s.rounded(area, z(8), if hot { color(0x05685e) } else { TEAL });
                    s.label(
                        tr(if self.copied == Some(Item::Copy) {
                            "已复制"
                        } else {
                            "复制邮箱"
                        }),
                        area,
                        z(13),
                        WHITE,
                        true,
                    );
                }
                Item::Diagnostics => {
                    s.rounded(area, z(8), if hot { MINT } else { SOFT });
                    s.label(
                        tr(if self.copied == Some(item) {
                            "已复制"
                        } else {
                            "复制诊断信息"
                        }),
                        area,
                        z(13),
                        TEAL,
                        true,
                    );
                }
                Item::Close => {
                    for d in [-5, 5] {
                        s.stroke(&[(z(390 - d), z(23)), (z(390 + d), z(33))], z(2), MUTED);
                    }
                }
            }
        }
        Some(s)
    }
}

pub(super) unsafe fn open(owner: HWND, link: Link) -> bool {
    open_uri(owner, &link.url(locale::ui()), link == Link::Email)
}

pub(super) unsafe fn privacy(owner: HWND) {
    open_uri(
        owner,
        &format!("{}privacy/", Link::Website.url(locale::ui())),
        false,
    );
}

pub(super) unsafe fn report(owner: HWND) {
    let prompt = locale::render(
        "将打开邮件应用，向 {} 举报不当 AI 内容。请描述问题并隐去个人信息。轻划不会自动附上原文、截图或密钥。继续吗？",
        &[EMAIL],
    );
    if MessageBoxW(
        owner,
        wide(&prompt).as_ptr(),
        wide(t("隐私与 AI 反馈")).as_ptr(),
        MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION,
    ) == IDYES
    {
        open_uri(
            owner,
            &format!("mailto:{EMAIL}?subject=Snapling%20AI%20content%20report"),
            true,
        );
    }
}

unsafe fn open_uri(owner: HWND, url: &str, email: bool) -> bool {
    if ShellExecuteW(
        owner,
        wide("open").as_ptr(),
        wide(url).as_ptr(),
        null(),
        null(),
        SW_SHOWNORMAL,
    ) as isize
        > 32
    {
        return true;
    }
    let error = if email {
        t("无法打开邮件应用，请复制邮箱地址。").to_owned()
    } else {
        locale::render("无法打开链接。请访问 {}", &[url])
    };
    MessageBoxW(
        owner,
        wide(&error).as_ptr(),
        wide(t("轻划")).as_ptr(),
        MB_OK | MB_ICONINFORMATION | MB_TOPMOST,
    );
    false
}

// Return true only when another application should retain focus.
pub(super) unsafe fn show(host: HWND) -> bool {
    let Some(sheet) = sheet::Sheet::new(host, t("关于轻划"), WIDTH, HEIGHT) else {
        notice("无法打开关于窗口。");
        return false;
    };
    let (h, dpi) = (sheet.hwnd, sheet.dpi);
    let mut page = Page::default();
    // The controls are custom drawn. Mirror the current status and available
    // action in the accessible window name for assistive technologies.
    let redraw = |page: &Page| {
        let lang = locale::ui();
        let mut title = t("关于轻划").to_owned();
        if store::packaged() || page.client.state != State::Idle {
            let (status, action) = page.update_labels(lang);
            title.push_str(&format!(" · {status} · {action}"));
        }
        SetWindowTextW(h, wide(&title).as_ptr());
        if let Some(frame) = page.paint(dpi, locale::ui()) {
            sheet.present(frame);
        }
    };
    redraw(&page);
    while let Some(msg) = sheet.next() {
        let item = match msg.message {
            WM_HOTKEY => continue,
            WM_TIMER if msg.hwnd == h && msg.wParam == UPDATE => {
                let previous = page.client.state.clone();
                if page.client.poll() {
                    return true;
                }
                if !page.client.busy() {
                    KillTimer(h, UPDATE);
                }
                if page.client.state == previous {
                    continue;
                }
                None
            }
            WM_TIMER if msg.hwnd == h && msg.wParam == COPIED => {
                KillTimer(h, COPIED);
                page.copied = None;
                None
            }
            WM_MOUSELEAVE if msg.hwnd == h => {
                page.hover = None;
                None
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN if msg.hwnd == h => {
                let p = POINT {
                    x: msg.lParam as i16 as i32,
                    y: (msg.lParam >> 16) as i16 as i32,
                };
                let over = hit(p, dpi);
                if over.is_some() {
                    SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                }
                if msg.message == WM_MOUSEMOVE {
                    if page.hover == over {
                        continue;
                    }
                    if page.hover.is_none() {
                        TrackMouseEvent(&mut TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                            dwFlags: TME_LEAVE,
                            hwndTrack: h,
                            dwHoverTime: 0,
                        });
                    }
                    page.hover = over;
                    None
                } else {
                    page.focus = None;
                    over
                }
            }
            WM_KEYDOWN | WM_SYSKEYDOWN if msg.hwnd == h => {
                let key = msg.wParam as u16;
                match key {
                    VK_ESCAPE => break,
                    VK_F4 if GetKeyState(VK_MENU as _) < 0 => break,
                    VK_UP | VK_DOWN | VK_TAB => {
                        page.step(
                            key == VK_UP || (key == VK_TAB && GetKeyState(VK_SHIFT as _) < 0),
                        );
                        None
                    }
                    _ if msg.lParam & (1 << 30) != 0 => continue,
                    VK_RETURN | VK_SPACE => page.focus,
                    VK_C if GetKeyState(VK_CONTROL as _) < 0 => Some(Item::Copy),
                    _ => continue,
                }
            }
            _ => {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
                continue;
            }
        };
        match item {
            Some(Item::Close) => break,
            Some(Item::Update) if store::packaged() => {
                if open_uri(h, "ms-windows-store://downloadsandupdates", false) {
                    return true;
                }
            }
            Some(Item::Update) if page.client.state == State::Manual => {
                if open(h, Link::Website) {
                    return true;
                }
            }
            Some(Item::Update) => {
                page.client.click();
                if !page.client.busy() {
                    KillTimer(h, UPDATE);
                } else if SetTimer(h, UPDATE, 100, None) == 0 {
                    page.client.click();
                    page.client.state = State::Failed(update::Error::Launch);
                }
            }
            Some(target @ (Item::Copy | Item::Diagnostics)) => {
                let text = if target == Item::Copy {
                    EMAIL.to_owned()
                } else {
                    snapling::about::diagnostics(&provider::base(), &provider::config())
                        .replace('\n', "\r\n")
                };
                page.copied = copy_text(h, &text).then_some(target);
                if page.copied.is_some() {
                    SetTimer(h, COPIED, 1800, None);
                } else {
                    notice("剪贴板被占用，请重试。");
                }
            }
            Some(Item::Link(link)) if open(h, link) => return true,
            _ => {}
        }
        redraw(&page);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_visits_update_links_copy_and_close() {
        let mut page = Page::default();
        for item in ITEMS {
            page.step(false);
            assert_eq!(page.focus, Some(item));
        }
        page.step(false);
        for item in ITEMS.into_iter().rev() {
            page.step(true);
            assert_eq!(page.focus, Some(item));
        }
    }

    #[test]
    fn targets_and_localized_labels_fit_at_each_scale() {
        for dpi in [96, 120, 144, 192, 288] {
            let z = |v| (v * dpi + 48) / 96;
            for lang in locale::LANGUAGES {
                let s = Page::default().paint(dpi, lang).unwrap();
                for item in ITEMS {
                    let r = bounds(item, dpi);
                    assert!(r.left >= 0 && r.right <= s.w && r.top >= 0 && r.bottom <= s.h);
                    let mid = POINT {
                        x: (r.left + r.right) / 2,
                        y: (r.top + r.bottom) / 2,
                    };
                    assert_eq!(hit(mid, dpi), Some(item));
                }
                let fits = |text: &str, px, bold, width| {
                    let size = s.measure(text, z(px), bold, s.w, DT_SINGLELINE);
                    assert!(size.right - size.left <= z(width), "{text} at {dpi} DPI");
                };
                fits(locale::message(lang, "关于轻划"), 20, true, 280);
                for link in Link::ALL {
                    if link != Link::Email {
                        fits(link.label(lang), 15, true, 122);
                        fits(link.address(), 14, false, 220);
                    }
                }
                let mut page = Page::default();
                for state in [
                    State::Idle,
                    State::Checking,
                    State::Current,
                    State::Manual,
                    State::Downloading(80),
                    State::Downloading(100),
                    State::Failed(update::Error::Network),
                    State::Failed(update::Error::Transfer),
                    State::Failed(update::Error::Invalid),
                    State::Failed(update::Error::Storage),
                    State::Failed(update::Error::Launch),
                ] {
                    page.client.state = state;
                    let (label, button) = page.update_labels(lang);
                    fits(&label, 13, false, 212);
                    fits(button, 13, true, 142);
                }
                fits(locale::message(lang, "更新并重启"), 13, true, 142);
                fits(EMAIL, 16, true, 238);
                fits(locale::message(lang, "复制邮箱"), 13, true, 116);
                fits(locale::message(lang, "已复制"), 13, true, 116);
            }
        }
    }
}
