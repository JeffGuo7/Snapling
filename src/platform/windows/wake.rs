//! Global shortcuts belong to commands, not to a row in the launcher.
use super::*;
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Open,
    Selection,
    Capture,
}

struct Shortcut {
    id: &'static str,
    title: &'static str,
    default: Key,
    route: Route,
}
const SHORTCUTS: [Shortcut; 3] = [
    Shortcut {
        id: "open",
        title: "打开工具搜索",
        default: Key(MOD_ALT, b'Q'),
        route: Route::Open,
    },
    Shortcut {
        id: "translate.selection",
        title: "翻译当前选区",
        default: Key(MOD_CONTROL | MOD_ALT, b'T'),
        route: Route::Selection,
    },
    Shortcut {
        id: "capture",
        title: "框选截图",
        default: Key(MOD_CONTROL | MOD_ALT, b'S'),
        route: Route::Capture,
    },
];

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
struct Key(u32, u8);
impl Key {
    fn parse(modifiers: u32, vk: u32) -> Option<Self> {
        let k = u8::try_from(vk).ok()?;
        // Ctrl+C is also used by the selected-text compatibility path.
        // Capturing common edit keys globally can retrigger the hook or
        // make basic editing unavailable across the entire desktop.
        if modifiers == MOD_CONTROL
            && matches!(k, b'A' | b'C' | b'V' | b'X' | b'Z' | b'Y' | b'S' | b'F')
        {
            return None;
        }
        let function = (VK_F1..=VK_F11).contains(&(k as u16));
        let safe = modifiers & !(MOD_CONTROL | MOD_ALT | MOD_SHIFT) == 0
            && (function
                || (modifiers & (MOD_ALT | MOD_CONTROL) != 0
                    && (k.is_ascii_uppercase() || k.is_ascii_digit())));
        safe.then_some(Self(modifiers, k))
    }
    fn label(self) -> String {
        let mut parts = vec![];
        for (mask, name) in [
            (MOD_CONTROL, "Ctrl"),
            (MOD_ALT, "Alt"),
            (MOD_SHIFT, "Shift"),
        ] {
            if self.0 & mask != 0 {
                parts.push(name.to_owned());
            }
        }
        parts.push(if self.1 as u16 >= VK_F1 {
            format!("F{}", self.1 as u16 - VK_F1 + 1)
        } else {
            char::from(self.1).to_string()
        });
        parts.join(" + ")
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Preferences {
    middle: bool,
    panel: bool,
    keys: [Key; 3],
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            middle: true,
            panel: true,
            keys: SHORTCUTS.map(|s| s.default),
        }
    }
}
impl Preferences {
    fn from_json(data: &Value) -> Self {
        let mut prefs = Self {
            middle: data["middle"].as_bool().unwrap_or(true),
            panel: data["panel"].as_bool().unwrap_or(true),
            ..Self::default()
        };
        for (i, shortcut) in SHORTCUTS.iter().enumerate() {
            let pair = &data[shortcut.id];
            if let (Some(m), Some(k)) = (pair[0].as_u64(), pair[1].as_u64())
                && let (Ok(m), Ok(k)) = (u32::try_from(m), u32::try_from(k))
                && let Some(key) = Key::parse(m, k)
            {
                prefs.keys[i] = key;
            }
        }
        prefs
    }
    fn json(&self) -> Value {
        let mut data = json!({"middle":self.middle,"panel":self.panel});
        for (shortcut, key) in SHORTCUTS.iter().zip(self.keys) {
            data[shortcut.id] = json!([key.0, key.1]);
        }
        data
    }
    fn save(&self) -> Result<(), &'static str> {
        let path = config();
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, self.json().to_string())
            .and_then(|_| std::fs::rename(tmp, path))
            .map_err(|_| t("保存失败，请检查轻划目录的写入权限"))
    }
}
fn config() -> std::path::PathBuf {
    provider::config().with_file_name("shortcuts.json")
}

pub struct Bindings {
    host: HWND,
    prefs: Preferences,
    registered: [Option<i32>; 3],
    pub hook: bool,
}
impl Bindings {
    pub unsafe fn load(host: HWND) -> Self {
        let prefs = std::fs::read(config())
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .map(|d| Preferences::from_json(&d))
            .unwrap_or_default();
        let mut b = Self {
            host,
            prefs,
            registered: [None; 3],
            hook: true,
        };
        for (i, k) in b.prefs.keys.into_iter().enumerate() {
            let id = 10 + i as i32;
            if b.register(id, k) {
                b.registered[i] = Some(id)
            }
        }
        b.sync_mouse();
        b
    }
    unsafe fn register(&self, id: i32, key: Key) -> bool {
        RegisterHotKey(self.host, id, key.0 | MOD_NOREPEAT, key.1 as u32) != 0
    }
    pub unsafe fn unregister(&self) {
        for id in self.registered.into_iter().flatten() {
            UnregisterHotKey(self.host, id);
        }
    }
    fn sync_mouse(&self) {
        ENABLED.store(self.hook && self.prefs.middle, Ordering::Relaxed);
        TOOLBAR.store(self.prefs.panel, Ordering::Relaxed);
    }
    fn change_mouse(&mut self, panel: bool) -> Result<(), &'static str> {
        if !self.hook {
            return Err(t("中键监听未启动，请重启轻划后重试"));
        }
        let mut next = self.prefs.clone();
        if panel {
            if !next.middle {
                return Err(t("请先开启鼠标中键"));
            }
            next.panel = !next.panel;
        } else {
            next.middle = !next.middle;
        }
        next.save()?;
        self.prefs = next;
        self.sync_mouse();
        Ok(())
    }
    pub fn toggle(&mut self, panel: bool) {
        if let Err(e) = self.change_mouse(panel) {
            notice(e);
        }
    }
    pub fn active(&self) -> [bool; 3] {
        self.registered.map(|id| id.is_some())
    }
    pub fn key(&self, i: usize) -> String {
        self.prefs.keys[i].label()
    }
    pub fn label(&self, i: usize) -> String {
        format!(
            "{}{}\t{}",
            t(SHORTCUTS[i].title),
            if self.registered[i].is_some() {
                ""
            } else {
                t("（未注册）")
            },
            self.key(i)
        )
    }
    pub fn route(&self, id: usize) -> Option<Route> {
        let id = i32::try_from(id).ok()?;
        self.registered
            .iter()
            .position(|r| *r == Some(id))
            .map(|i| SHORTCUTS[i].route)
    }
    unsafe fn rebind(&mut self, i: usize, key: Key) -> Result<(), &'static str> {
        let old = self.registered[i];
        if self.prefs.keys[i] == key && old.is_some() {
            return Ok(());
        }
        if self
            .prefs
            .keys
            .iter()
            .enumerate()
            .any(|(j, k)| j != i && *k == key)
        {
            return Err(t("这个组合已分配给其他操作"));
        }
        // Keep the old hotkey until both registration and persistence succeed.
        let first = 10 + i as i32;
        let id = if old == Some(first) {
            first + SHORTCUTS.len() as i32
        } else {
            first
        };
        let mut next = self.prefs.clone();
        next.keys[i] = key;
        let host = self.host;
        exchange(
            old,
            id,
            |candidate| self.register(candidate, key),
            || next.save(),
            |slot| {
                UnregisterHotKey(host, slot);
            },
        )?;
        self.registered[i] = Some(id);
        self.prefs = next;
        Ok(())
    }
}
fn exchange(
    old: Option<i32>,
    candidate: i32,
    reserve: impl FnOnce(i32) -> bool,
    save: impl FnOnce() -> Result<(), &'static str>,
    release: impl FnOnce(i32),
) -> Result<(), &'static str> {
    if !reserve(candidate) {
        return Err(t("快捷键被占用或不可用，原设置已保留"));
    }
    if let Err(msg) = save() {
        release(candidate);
        return Err(msg);
    }
    if let Some(old) = old {
        release(old);
    }
    Ok(())
}

pub const LOST: u32 = WM_APP + 31;
const WIDTH: i32 = 484;
const HEIGHT: i32 = 468;
const ROWS: [i32; 5] = [66, 124, 220, 278, 336];
#[derive(Default)]
struct Page {
    current: usize,
    recording: bool,
    error: Option<&'static str>,
    hover: Option<usize>,
}
impl Page {
    fn hit(&self, dpi: i32, pt: POINT) -> Option<usize> {
        let x = pt.x * 96 / dpi;
        let y = pt.y * 96 / dpi;
        if (436..478).contains(&x) && (6..50).contains(&y) {
            return Some(5);
        }
        if !(12..WIDTH - 12).contains(&x) {
            return None;
        }
        ROWS.iter().position(|&top| (top..top + 54).contains(&y))
    }
    fn paint(&self, b: &Bindings, dpi: i32) -> Option<Surface> {
        let z = |v| (v * dpi + 48) / 96;
        let s = Surface::frame(z(WIDTH), z(HEIGHT))?;
        let r = |x, y, w, h| rect(z(x), z(y), z(w), z(h));
        s.fill(r(0, 0, WIDTH, HEIGHT), WHITE);
        let line = |t: &str, x, y, w, h, size, ink, bold| {
            s.text(
                t,
                r(x, y, w, h),
                z(size),
                bold,
                ink,
                DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
            );
        };
        line(t("唤醒与快捷键"), 24, 10, 350, 36, 19, DARK, true);
        if self.hover == Some(5) {
            s.rounded(r(440, 12, 30, 30), z(8), SOFT);
        }
        s.label("×", r(440, 12, 30, 30), z(22), MUTED, false);
        line(t("鼠标中键"), 24, 43, 350, 23, 12, TEAL, true);
        line(t("全局快捷键"), 24, 194, 350, 23, 12, TEAL, true);
        let bad = color(0xa04324);
        for (i, top) in ROWS.into_iter().enumerate() {
            let active = self.current == i;
            let disabled = i < 2 && (!b.hook || (i == 1 && !b.prefs.middle));
            if active || self.hover == Some(i) {
                s.rounded(r(12, top, 460, 54), z(9), if active { MINT } else { SOFT });
            }
            let title = match i {
                0 => t("启用中键唤醒"),
                1 => t("无选区时打开搜索"),
                _ => t(SHORTCUTS[i - 2].title),
            };
            let tip = match i {
                0 if !b.hook => t("监听未启动，请重启轻划"),
                0 => t("划词后直接翻译，按住 Alt 可临时跳过"),
                1 if disabled => t("先开启鼠标中键"),
                1 => t("在指针附近展开，再按一次收起"),
                _ if active && self.recording => t("按下新组合键，Esc 取消"),
                _ if b.registered[i - 2].is_none() => t("未注册，点击更换或重试"),
                2 => t("搜索工具，或输入要翻译的文字"),
                3 => t("保留当前应用的输入焦点"),
                _ => t("框选后 T 翻译，回车复制，S 保存"),
            };
            line(
                title,
                26,
                top + 4,
                244,
                24,
                15,
                if disabled { MUTED } else { DARK },
                true,
            );
            line(
                tip,
                26,
                top + 27,
                272,
                22,
                12,
                if (i >= 2 && b.registered[i - 2].is_none()) || (i == 0 && !b.hook) {
                    bad
                } else {
                    MUTED
                },
                false,
            );
            if i < 2 {
                let on = !disabled
                    && if i == 0 {
                        b.prefs.middle
                    } else {
                        b.prefs.panel
                    };
                s.rounded(
                    r(407, top + 16, 42, 23),
                    z(12),
                    if on { TEAL } else { color(0xaabac4) },
                );
                s.rounded(r(if on { 429 } else { 410 }, top + 19, 17, 17), z(9), WHITE);
            } else {
                let listening = self.recording && active;
                let bounds = r(298, top + 10, 158, 34);
                s.rounded(
                    bounds,
                    z(8),
                    if listening {
                        TEAL
                    } else if active {
                        WHITE
                    } else {
                        SOFT
                    },
                );
                let text = if listening {
                    t("按下组合键…").into()
                } else {
                    b.key(i - 2)
                };
                s.label(
                    &text,
                    bounds,
                    z(13),
                    if listening { WHITE } else { TEAL },
                    true,
                );
            }
        }
        s.fill(r(0, 402, WIDTH, 66), SOFT);
        let note = if self.recording {
            t("Ctrl 或 Alt + 字母 / 数字，也可使用 F1–F11")
        } else {
            t("点击一行即可修改，按 Delete 恢复该行默认快捷键")
        };
        line(
            self.error.unwrap_or(note),
            24,
            410,
            442,
            22,
            13,
            if self.error.is_some() { bad } else { DARK },
            false,
        );
        line(
            t("修改自动保存。若其他工具也响应中键，请关闭其中一个。"),
            24,
            433,
            442,
            22,
            12,
            MUTED,
            false,
        );
        Some(s)
    }
    unsafe fn choose(&mut self, b: &mut Bindings, i: usize) {
        self.current = i;
        self.recording = i >= 2;
        self.error = if i < 2 {
            b.change_mouse(i == 1).err()
        } else {
            None
        };
    }
    unsafe fn bind(&mut self, b: &mut Bindings, key: Option<Key>) {
        let Some(k) = key else {
            self.error = Some(t("组合不可用，常用编辑键已保留。请换一组快捷键"));
            return;
        };
        self.error = b.rebind(self.current - 2, k).err();
        self.recording = self.error.is_some();
    }
}

impl App {
    pub unsafe fn wake_settings(&mut self) {
        self.hide();
        let mut work = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        let mon = MonitorFromPoint(cursor(), MONITOR_DEFAULTTONEAREST);
        if GetMonitorInfoW(mon, &mut work) == 0 {
            return;
        }
        let r = work.rcWork;
        let (mut x, mut y) = (96, 96);
        GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        let dpi = (x as i32)
            .min((r.right - r.left) * 96 / WIDTH)
            .min((r.bottom - r.top) * 96 / HEIGHT)
            .max(1);
        let h = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            wide("Snapling.Light.1").as_ptr(),
            wide(t("轻划 · 唤醒与快捷键")).as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            self.host,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if h.is_null() {
            notice(t("无法打开唤醒设置。"));
            return;
        }
        let corner = 2i32;
        DwmSetWindowAttribute(
            h,
            DWMWA_WINDOW_CORNER_PREFERENCE as _,
            (&corner as *const i32).cast(),
            4,
        );
        let mut ui = Page::default();
        let redraw = |ui: &Page, b: &Bindings| {
            if let Some(s) = ui.paint(b, dpi) {
                let (w, height) = (s.w, s.h);
                FRAME.set(Some(s));
                if IsWindowVisible(h) == 0 {
                    place(
                        h,
                        POINT {
                            x: (r.left + r.right - w) / 2,
                            y: (r.top + r.bottom - height) / 2,
                        },
                        w,
                        height,
                        0,
                    );
                    SetForegroundWindow(h);
                    SetFocus(h);
                }
                InvalidateRect(h, null(), 0);
                UpdateWindow(h);
            }
        };
        let _modal = input::Modal::begin();
        let b = &mut self.bindings;
        redraw(&ui, b);
        let mut msg = MSG::default();
        while IsWindowVisible(h) != 0 && GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            let key = msg.wParam as u16;
            match msg.message {
                QUIT | TRAY | RESTORE | bar::OPEN if msg.hwnd == self.host => {
                    input::modal_message(self.host, msg.message, msg.lParam);
                    if input::exit_pending() {
                        break;
                    }
                    continue;
                }
                HIDE | WM_CLOSE => break,
                LOST if msg.hwnd == h => {
                    ui.recording = false;
                    ui.error = None;
                }
                WM_HOTKEY if ui.recording && GetForegroundWindow() == h => {
                    let code = msg.lParam as u32;
                    ui.bind(b, Key::parse(code & 0xffff, code >> 16));
                }
                WM_HOTKEY | SHOW_PANEL | TRANSLATE => continue,
                WM_MOUSEMOVE | WM_LBUTTONDOWN if msg.hwnd == h => {
                    let p = POINT {
                        x: msg.lParam as i16 as i32,
                        y: (msg.lParam >> 16) as i16 as i32,
                    };
                    let hit = ui.hit(dpi, p);
                    if hit.is_some() {
                        SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                    }
                    if msg.message == WM_LBUTTONDOWN {
                        match hit {
                            Some(5) => break,
                            Some(i) => ui.choose(b, i),
                            _ => continue,
                        }
                    } else if ui.hover == hit {
                        continue;
                    } else {
                        ui.hover = hit;
                        TrackMouseEvent(&mut TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                            dwFlags: TME_LEAVE,
                            hwndTrack: h,
                            dwHoverTime: 0,
                        });
                    }
                }
                WM_MOUSELEAVE if msg.hwnd == h => ui.hover = None,
                WM_KEYDOWN | WM_SYSKEYDOWN if msg.hwnd == h => {
                    if msg.lParam & (1 << 30) != 0 {
                        continue;
                    }
                    if key == VK_ESCAPE {
                        if !ui.recording {
                            break;
                        }
                        ui.recording = false;
                        ui.error = None;
                    } else if key == VK_F4 && GetKeyState(VK_MENU as _) < 0 {
                        break;
                    } else if key == VK_DELETE && ui.current >= 2 {
                        let k = SHORTCUTS[ui.current - 2].default;
                        ui.bind(b, Some(k));
                    } else if ui.recording {
                        if matches!(key, VK_CONTROL | VK_SHIFT | VK_MENU | VK_LWIN | VK_RWIN) {
                            continue;
                        }
                        let mut mods = 0;
                        for (k, flag) in [
                            (VK_CONTROL, MOD_CONTROL),
                            (VK_MENU, MOD_ALT),
                            (VK_SHIFT, MOD_SHIFT),
                            (VK_LWIN, MOD_WIN),
                            (VK_RWIN, MOD_WIN),
                        ] {
                            if GetKeyState(k as _) < 0 {
                                mods |= flag;
                            }
                        }
                        ui.bind(b, Key::parse(mods, key.into()));
                    } else if matches!(key, VK_UP | VK_DOWN | VK_TAB) {
                        let up = key == VK_UP || (key == VK_TAB && GetKeyState(VK_SHIFT as _) < 0);
                        ui.current = (ui.current + if up { 4 } else { 1 }) % 5;
                        ui.error = None;
                    } else if matches!(key, VK_RETURN | VK_SPACE) {
                        let i = ui.current;
                        ui.choose(b, i);
                    } else {
                        continue;
                    }
                }
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                    continue;
                }
            }
            redraw(&ui, b);
        }
        DestroyWindow(h);
        FRAME.set(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bindings_validate_and_round_trip() {
        let p = Preferences::from_json(
            &json!({"middle":false,"panel":true,"capture":[6,90],"translate.selection":[1,99999],"other":true}),
        );
        assert!(!p.middle && p.panel);
        assert_eq!(p.keys[2].label(), "Ctrl + Shift + Z");
        assert_eq!(p.keys[1], SHORTCUTS[1].default);
        assert_eq!(Preferences::from_json(&p.json()), p);
        for (m, k) in [
            (0, 65),
            (MOD_SHIFT, 65),
            (MOD_CONTROL, 67),
            (MOD_WIN, 81),
            (MOD_CONTROL, 0),
            (0, VK_F12.into()),
        ] {
            assert_eq!(Key::parse(m, k), None);
        }
        assert_eq!(Key::parse(0, VK_F1.into()).unwrap().label(), "F1");
    }
    #[test]
    fn change_shortcut_transaction() {
        for (registered, saved, expected) in [
            (false, false, None),
            (true, false, Some(13)),
            (true, true, Some(10)),
        ] {
            let mut released = None;
            let result = exchange(
                Some(10),
                13,
                |id| {
                    assert_eq!(id, 13);
                    registered
                },
                || {
                    assert!(registered);
                    if saved { Ok(()) } else { Err("mock") }
                },
                |id| released = Some(id),
            );
            assert_eq!(result.is_ok(), registered && saved);
            assert_eq!(released, expected);
        }
    }
    #[test]
    fn wake_routes_and_render() {
        let mut b = Bindings {
            host: null_mut(),
            prefs: Preferences::default(),
            registered: [Some(10), None, Some(15)],
            hook: true,
        };
        assert_eq!(b.route(10), Some(Route::Open));
        assert_eq!(b.route(15), Some(Route::Capture));
        assert_eq!(b.route(12), None);
        assert_eq!(b.route(11), None);
        b.registered[1] = Some(11);
        assert_eq!(b.route(11), Some(Route::Selection));
        let ui = Page {
            current: 3,
            ..Default::default()
        };
        for dpi in [96, 120, 144, 192, 288] {
            let frame = ui.paint(&b, dpi).unwrap();
            for (i, y) in ROWS.into_iter().enumerate() {
                assert_eq!(
                    ui.hit(
                        dpi,
                        POINT {
                            x: 330 * dpi / 96,
                            y: (y + 25) * dpi / 96
                        }
                    ),
                    Some(i)
                );
            }
            if dpi == 144 {
                save_png(
                    "target/wake-test.png".as_ref(),
                    frame.w,
                    frame.h,
                    frame.pixels(rect(0, 0, frame.w, frame.h)).unwrap(),
                )
                .unwrap();
            }
        }
    }
}
