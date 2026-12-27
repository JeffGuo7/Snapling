//! The About panel uses only built-in artwork and fixed, local destinations.
use super::*;
use snapling::about::{EMAIL, Link, VERSION};

const WIDTH: i32 = 420;
const HEIGHT: i32 = 324;
const COPIED: usize = 1;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Item {
    Link(Link),
    Copy,
    Close,
}

const ITEMS: [Item; 6] = [
    Item::Link(Link::Website),
    Item::Link(Link::Plugins),
    Item::Link(Link::GitHub),
    Item::Link(Link::Email),
    Item::Copy,
    Item::Close,
];

fn bounds(item: Item, dpi: i32) -> RECT {
    let (x, y, w, h) = match item {
        Item::Link(Link::Website) => (12, 96, 396, 44),
        Item::Link(Link::Plugins) => (12, 142, 396, 44),
        Item::Link(Link::GitHub) => (12, 188, 396, 44),
        Item::Link(Link::Email) => (12, 250, 254, 60),
        Item::Copy => (272, 261, 124, 38),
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
    copied: bool,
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
        for y in [87, 241] {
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
                Item::Link(Link::Email) => {
                    s.text(
                        Link::Email.label(lang),
                        r(24, 256, 238, 20),
                        z(13),
                        false,
                        MUTED,
                        line,
                    );
                    s.text(EMAIL, r(24, 277, 238, 27), z(16), true, TEAL, line);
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
                        tr(if self.copied {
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
    let url = link.url(locale::ui());
    if ShellExecuteW(
        owner,
        wide("open").as_ptr(),
        wide(&url).as_ptr(),
        null(),
        null(),
        SW_SHOWNORMAL,
    ) as isize
        > 32
    {
        return true;
    }
    let error = if link == Link::Email {
        t("无法打开邮件应用，请复制邮箱地址。").to_owned()
    } else {
        locale::render("无法打开链接。请访问 {}", &[&url])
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
    let redraw = |page: &Page| {
        if let Some(frame) = page.paint(dpi, locale::ui()) {
            sheet.present(frame);
        }
    };
    redraw(&page);
    while let Some(msg) = sheet.next() {
        let item = match msg.message {
            WM_HOTKEY => continue,
            WM_TIMER if msg.hwnd == h && msg.wParam == COPIED => {
                KillTimer(h, COPIED);
                page.copied = false;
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
            Some(Item::Copy) => {
                page.copied = copy_text(h, EMAIL);
                if page.copied {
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
    fn keyboard_visits_every_link_copy_and_close() {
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
                fits(EMAIL, 16, true, 238);
                fits(locale::message(lang, "复制邮箱"), 13, true, 116);
                fits(locale::message(lang, "已复制"), 13, true, 116);
            }
        }
    }
}
