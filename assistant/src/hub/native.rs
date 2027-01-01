//! Windows task panel. The OS owns editing, IME and accessibility. No browser
//! profile, page, idle timer or message pump beside the existing Tao loop.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{Ui, tr};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
    time::Instant,
};
use tao::{event_loop::EventLoopProxy, platform::windows::WindowExtWindows, window::Window};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{
        Controls::{
            DRAWITEMSTRUCT, EM_GETSEL, EM_REPLACESEL, EM_SETLIMITTEXT, EM_SETREADONLY, EM_SETSEL,
            ODS_FOCUS, ODS_SELECTED,
        },
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::*,
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};
const DRAFT: u32 = 101;
const OUT: u32 = 102;
const MIC: u32 = 103;
const GO: u32 = 104;
const MODE: u32 = 105;
const MCP: u32 = 106;
const SKILL: u32 = 107;
const RELOAD: u32 = 108;
const PREV: u32 = 109;
const NEXT: u32 = 110;
const BACK: u32 = 111;
const ACCEPT: u32 = 112;
const USE: u32 = 113;
const STATUS: u32 = 114;
const TITLE: u32 = 115;
const COUNT: u32 = 116;
const FIRST: u32 = 120;
const LAST: u32 = 125;
const ESC: u32 = 201;
const CHANGE: u32 = 202;
const DICTATE: u32 = 203;
const END: u32 = 204;
const TAB: u32 = 205;
const REVERSE: u32 = 206;
thread_local! {
 static PROXY:RefCell<Option<EventLoopProxy<Ui>>>=const{RefCell::new(None)};
 static HELD:Cell<Option<Instant>>=const{Cell::new(None)};
 static DARK:Cell<bool>=const{Cell::new(false)};
 static COMPOSING:Cell<bool>=const{Cell::new(false)};
}
fn dispatch(id: u32) {
    PROXY.with_borrow(|p| {
        if let Some(p) = p {
            let _ = p.send_event(Ui::Control(id));
        }
    })
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn text(h: HWND) -> String {
    // SAFETY: owned control on this UI thread. Always reserve a terminator.
    unsafe {
        let mut buf = vec![0; GetWindowTextLengthW(h).clamp(0, 196608) as usize + 1];
        let len = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..len.max(0) as usize]).replace("\r\n", "\n")
    }
}
fn set(h: HWND, s: &str) {
    unsafe {
        SetWindowTextW(
            h,
            wide(&s.replace("\r\n", "\n").replace('\n', "\r\n")).as_ptr(),
        );
        InvalidateRect(h, null(), 0);
    }
}
fn color(light: u32, dark: u32) -> u32 {
    let rgb = if DARK.get() { dark } else { light };
    rgb.swap_bytes() >> 8
}
fn bg() -> u32 {
    color(0xf5f8f8, 0x121e22)
}
fn paper() -> u32 {
    color(0xffffff, 0x203035)
}
fn ink() -> u32 {
    color(0x142d36, 0xf4fafa)
}
fn muted() -> u32 {
    color(0x526b74, 0xb2c9cf)
}
fn accent() -> u32 {
    color(0x00776e, 0x62e7d1)
}
fn scaled(h: HWND, n: i32) -> i32 {
    (n * unsafe { GetDpiForWindow(h) }.max(96) as i32 + 48) / 96
}
unsafe fn font(h: HWND, size: i32, bold: bool, family: &str) -> HFONT {
    CreateFontW(
        -scaled(h, size),
        0,
        0,
        0,
        if bold { 600 } else { 400 },
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide(family).as_ptr(),
    )
}
unsafe fn label(dc: HDC, h: HWND, s: &str, mut r: RECT, style: (i32, bool, u32), center: bool) {
    let icon = s.starts_with(|c: char| ('\u{e000}'..='\u{f8ff}').contains(&c));
    let f = font(
        h,
        style.0,
        style.1,
        if icon {
            "Segoe MDL2 Assets"
        } else {
            snapling::locale::ui().font()
        },
    );
    let old = SelectObject(dc, f);
    SetTextColor(dc, style.2);
    SetBkMode(dc, TRANSPARENT as i32);
    DrawTextW(
        dc,
        wide(s).as_ptr(),
        -1,
        &mut r,
        DT_VCENTER
            | DT_SINGLELINE
            | DT_END_ELLIPSIS
            | DT_NOPREFIX
            | if center { DT_CENTER } else { 0 },
    );
    SelectObject(dc, old);
    DeleteObject(f);
}
unsafe fn rounded(dc: HDC, r: RECT, radius: i32, fill: u32, line: u32) {
    let brush = SelectObject(dc, GetStockObject(DC_BRUSH));
    let pen = SelectObject(dc, GetStockObject(DC_PEN));
    SetDCBrushColor(dc, fill);
    SetDCPenColor(dc, line);
    RoundRect(dc, r.left, r.top, r.right, r.bottom, radius, radius);
    SelectObject(dc, brush);
    SelectObject(dc, pen);
}
unsafe fn draw(item: &DRAWITEMSTRUCT) {
    let id = item.CtlID;
    let r = item.rcItem;
    let h = item.hwndItem;
    let dc = item.hDC;
    let z = |n| scaled(h, n);
    let value = text(h);
    let mut parts = value.split('\t');
    let title = parts.next().unwrap_or_default();
    let hot = item.itemState & (ODS_SELECTED | ODS_FOCUS) != 0;
    let card = (FIRST..=LAST).contains(&id);
    let primary = matches!(id, GO | ACCEPT);
    let fill = if primary {
        color(0x00776e, 0x00776e)
    } else if hot {
        color(0xe1f7f0, 0x18463f)
    } else if card || id == MIC {
        paper()
    } else {
        bg()
    };
    let edge = if hot {
        accent()
    } else if card || id == MIC {
        color(0xdce7e7, 0x324950)
    } else {
        fill
    };
    SetDCBrushColor(dc, bg());
    FillRect(dc, &r, GetStockObject(DC_BRUSH));
    rounded(dc, r, z(if card { 22 } else { 15 }), fill, edge);
    if card {
        let hint = parts.next().unwrap_or("");
        let glyph = parts.next().unwrap_or("\u{e74c}");
        let small = r.right < z(200);
        let top = (r.bottom - z(34)) / 2;
        let iconrect = RECT {
            left: z(10),
            top,
            right: z(44),
            bottom: top + z(34),
        };
        if !small {
            rounded(
                dc,
                iconrect,
                z(16),
                color(0xdff5f0, 0x113e3b),
                color(0xdff5f0, 0x113e3b),
            );
            label(dc, h, glyph, iconrect, (17, false, accent()), true);
        }
        let mut line = RECT {
            left: z(if small { 9 } else { 54 }),
            top: r.bottom / 2 - z(22),
            right: r.right - z(9),
            bottom: r.bottom / 2 + z(1),
        };
        label(dc, h, title, line, (15, true, ink()), false);
        line.top = line.bottom;
        line.bottom += z(21);
        label(dc, h, hint, line, (12, false, muted()), false)
    } else {
        let fg = if primary {
            0xffffff
        } else if id == TITLE {
            ink()
        } else if id == STATUS || id == COUNT {
            muted()
        } else {
            accent()
        };
        label(
            dc,
            h,
            title,
            r,
            (
                if id == TITLE {
                    17
                } else if id == STATUS {
                    13
                } else {
                    14
                },
                id == TITLE || primary,
                fg,
            ),
            !matches!(id, STATUS | TITLE),
        )
    }
}
// SAFETY: subclass callbacks retain no pointer into mutable Rust state.
// All state changes are queued to the window owner to avoid nested borrows.
unsafe extern "system" fn parent(h: HWND, m: u32, w: usize, l: isize, _: usize, _: usize) -> isize {
    match m {
        WM_COMMAND if l != 0 => {
            let id = (w & 0xffff) as u32;
            if id == DRAFT && (w >> 16) as u32 == EN_CHANGE {
                dispatch(CHANGE)
            } else if w >> 16 == 0 && id != MIC {
                dispatch(id)
            }
            return 0;
        }
        WM_DRAWITEM if l != 0 && w > 0 => {
            draw(&*(l as *const DRAWITEMSTRUCT));
            return 1;
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let dc = w as HDC;
            SetBkColor(dc, paper());
            SetTextColor(dc, ink());
            SetDCBrushColor(dc, paper());
            return GetStockObject(DC_BRUSH) as isize;
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            SetDCBrushColor(dc, bg());
            FillRect(dc, &ps.rcPaint, GetStockObject(DC_BRUSH));
            let mut r = RECT::default();
            GetClientRect(h, &mut r);
            let z = |n| scaled(h, n);
            let field = RECT {
                left: z(16),
                top: z(51),
                right: r.right - z(16),
                bottom: z(143),
            };
            rounded(
                dc,
                field,
                z(20),
                paper(),
                if GetFocus() == GetDlgItem(h, DRAFT as i32) {
                    accent()
                } else {
                    color(0xd7e4e5, 0x30484a)
                },
            );
            EndPaint(h, &ps);
            return 0;
        }
        WM_MOUSEWHEEL => {
            dispatch(if (w as i32) >> 16 > 0 { PREV } else { NEXT });
            return 0;
        }
        _ => (),
    }
    DefSubclassProc(h, m, w, l)
}
unsafe extern "system" fn child(h: HWND, m: u32, w: usize, l: isize, id: usize, _: usize) -> isize {
    let id = id as u32;
    match m {
        WM_IME_STARTCOMPOSITION => COMPOSING.set(true),
        WM_IME_ENDCOMPOSITION | WM_KILLFOCUS => COMPOSING.set(false),
        WM_LBUTTONDOWN if id == MIC => {
            HELD.set(Some(Instant::now()));
            SetCapture(h);
            dispatch(DICTATE);
            return 0;
        }
        WM_LBUTTONUP if id == MIC => {
            let held = HELD.take();
            ReleaseCapture();
            if held.is_some_and(|t| t.elapsed().as_millis() > 360) {
                dispatch(END)
            }
            return 0;
        }
        WM_CAPTURECHANGED if id == MIC && HELD.take().is_some() => dispatch(ESC),
        WM_KEYDOWN if !COMPOSING.get() => {
            let code = match w as u16 {
                VK_ESCAPE => ESC,
                VK_TAB => {
                    if GetKeyState(VK_SHIFT as i32) < 0 {
                        REVERSE
                    } else {
                        TAB
                    }
                }
                VK_M if GetKeyState(VK_CONTROL as i32) < 0 => DICTATE,
                VK_RETURN if id == DRAFT && GetKeyState(VK_SHIFT as i32) >= 0 => GO,
                VK_RETURN if id != DRAFT && id != OUT => id,
                VK_SPACE if id == MIC => DICTATE,
                _ => 0,
            };
            if code != 0 {
                if l & (1 << 30) == 0 {
                    dispatch(code)
                }
                return 0;
            }
        }
        WM_CHAR
            if !COMPOSING.get()
                && (matches!(w, 9 | 27) || (w == 13 && GetKeyState(VK_SHIFT as i32) >= 0)) =>
        {
            return 0;
        }
        _ => (),
    }
    DefSubclassProc(h, m, w, l)
}

pub(super) struct Panel {
    hwnd: HWND,
    controls: Vec<(u32, HWND)>,
    fonts: Vec<HFONT>,
    page: usize,
    tools: Vec<Value>,
    mode: String,
    busy: bool,
    voice: bool,
    has_voice: bool,
    ticket: Option<u64>,
    shown: bool,
    original: String,
    selection: (u32, u32),
    ready: bool,
}
fn send(data: Value) {
    PROXY.with_borrow(|p| {
        if let Some(p) = p {
            let _ = p.send_event(Ui::Message(0, data.to_string()));
        }
    })
}
fn name(item: &Value) -> String {
    let id = item["id"].as_str().unwrap_or_default();
    if matches!(id, "system.translate" | "system.answer") {
        tr(id).into()
    } else {
        item["name"].as_str().unwrap_or(id).into()
    }
}
fn glyph(id: &str) -> &'static str {
    match id {
        "capture" => "\u{e722}",
        "system.translate" => "\u{e8c1}",
        "system.calculator" => "\u{e8ef}",
        "studio.sheets" => "\u{e80a}",
        "system.units" => "\u{e8ab}",
        "system.answer" => "\u{e8bd}",
        "system.save" => "\u{e74e}",
        "system.read" => "\u{e8e5}",
        "system.files" => "\u{e8b7}",
        "system.windows" => "\u{e737}",
        "studio.voiceover" => "\u{e767}",
        _ if id.starts_with("mcp.") => "\u{e774}",
        _ => "\u{e74c}",
    }
}
impl Panel {
    pub fn new(
        window: &Window,
        proxy: &EventLoopProxy<Ui>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let hwnd = window.hwnd() as HWND;
        PROXY.set(Some(proxy.clone()));
        DARK.set(matches!(window.theme(), tao::window::Theme::Dark));
        let mut p = Self {
            hwnd,
            controls: vec![],
            fonts: vec![],
            tools: vec![],
            page: 0,
            mode: String::new(),
            busy: false,
            voice: false,
            has_voice: false,
            ticket: None,
            shown: false,
            original: String::new(),
            selection: (0, 0),
            ready: false,
        };
        // SAFETY: the Tao owner outlives the panel. Children are removed on drop.
        unsafe {
            if SetWindowSubclass(hwnd, Some(parent), 1, 0) == 0 {
                return Err("panel".into());
            }
            SetWindowLongW(
                hwnd,
                GWL_STYLE,
                GetWindowLongW(hwnd, GWL_STYLE) | WS_CLIPCHILDREN as i32,
            );
            for id in (DRAFT..=COUNT).chain(FIRST..=LAST) {
                let (class, style) = match id {
                    DRAFT | OUT => (
                        "EDIT",
                        (ES_MULTILINE
                            | ES_AUTOVSCROLL
                            | ES_WANTRETURN
                            | ES_NOHIDESEL
                            | if id == OUT { ES_READONLY } else { 0 })
                            as u32
                            | WS_VSCROLL,
                    ),
                    _ => ("BUTTON", BS_OWNERDRAW as u32),
                };
                let button = CreateWindowExW(
                    0,
                    wide(class).as_ptr(),
                    null(),
                    style | WS_CHILD,
                    0,
                    0,
                    1,
                    1,
                    hwnd,
                    id as usize as HMENU,
                    null_mut(),
                    null(),
                );
                if button.is_null() {
                    return Err("control".into());
                }
                p.controls.push((id, button));
                if SetWindowSubclass(button, Some(child), id as usize, 0) == 0 {
                    return Err("input".into());
                }
            }
            SendMessageW(p.h(DRAFT), EM_SETLIMITTEXT, 16384, 0);
            SendMessageW(p.h(OUT), EM_SETLIMITTEXT, 196608, 0);
        }
        p.layout();
        send(json!({"op":"init"}));
        Ok(p)
    }
    fn h(&self, id: u32) -> HWND {
        self.controls.iter().find(|p| p.0 == id).unwrap().1
    }
    pub fn focus(&self) {
        unsafe {
            SetFocus(self.h(DRAFT));
        }
    }
    pub fn layout(&mut self) {
        let h = self.hwnd;
        // SAFETY: child handles are owned by this window, with no external mutation.
        unsafe {
            let mut r = RECT::default();
            GetClientRect(h, &mut r);
            if r.right < 10 || r.bottom < 10 {
                return;
            }
            let z = |n| scaled(h, n);
            let dpi = GetDpiForWindow(h).max(96) as i32;
            let w = r.right * 96 / dpi;
            let height = r.bottom * 96 / dpi;
            let place = |id, x, y, dx: i32, dy: i32| {
                MoveWindow(self.h(id), z(x), z(y), z(dx.max(1)), z(dy.max(1)), 1);
            };
            place(TITLE, 17, 8, w - 213, 36);
            place(MCP, w - 195, 10, 55, 31);
            place(SKILL, w - 137, 10, 69, 31);
            place(RELOAD, w - 66, 10, 51, 31);
            place(DRAFT, 28, 61, w - 56, 72);
            place(MIC, 16, 154, 83, 34);
            place(MODE, 104, 154, w - 224, 34);
            place(GO, w - 115, 154, 99, 34);
            place(STATUS, 17, 193, w - 34, 30);
            let cell = (w - 42) / 2;
            let size = ((height - 285) / 3).max(52);
            for i in 0..6 {
                place(
                    FIRST + i,
                    16 + (i % 2) as i32 * (cell + 10),
                    228 + (i / 2) as i32 * (size + 7),
                    cell,
                    size,
                )
            }
            place(PREV, w - 140, height - 40, 40, 31);
            place(COUNT, w - 100, height - 40, 45, 31);
            place(NEXT, w - 55, height - 40, 40, 31);
            place(OUT, 18, 226, w - 36, height - 282);
            place(BACK, 14, height - 46, 90, 34);
            place(USE, w - 220, height - 46, 105, 34);
            place(ACCEPT, w - 112, height - 46, 96, 34);
            for (id, size) in [(DRAFT, 17), (OUT, 15)] {
                let f = font(h, size, false, snapling::locale::ui().font());
                SendMessageW(self.h(id), WM_SETFONT, f as usize, 1);
                self.fonts.push(f)
            }
            while self.fonts.len() > 2 {
                DeleteObject(self.fonts.remove(0));
            }
            InvalidateRect(h, null(), 1);
        }
    }

    fn note(&self, s: &str) {
        set(self.h(STATUS), s)
    }
    fn title(&self, id: &str) -> String {
        self.tools
            .iter()
            .find(|t| t["id"] == id)
            .map(name)
            .unwrap_or_else(|| id.to_owned())
    }
    fn refresh(&self) {
        let paused = self.busy || self.voice;
        let review = self.ticket.is_some();
        let pages = self.tools.len().div_ceil(6).max(1);
        let mode = if self.mode.is_empty() {
            tr("automatic").to_owned()
        } else {
            format!("{}  ×", self.title(&self.mode))
        };
        for (id, s) in [
            (TITLE, tr("brand")),
            (MCP, "+ MCP"),
            (SKILL, "+ Skill"),
            (RELOAD, "⟳"),
            (
                MIC,
                if self.voice {
                    tr("finish")
                } else {
                    tr("dictate")
                },
            ),
            (GO, if paused { tr("stop") } else { tr("start") }),
            (MODE, &mode),
            (PREV, "‹"),
            (NEXT, "›"),
            (COUNT, &format!("{} / {}", self.page + 1, pages)),
            (BACK, tr("back")),
            (USE, tr("next")),
        ] {
            set(self.h(id), s)
        }
        for (id, h) in self.controls.iter().copied() {
            let mut visible = true;
            let enabled = match id {
                FIRST..=LAST => {
                    visible = !self.shown;
                    if let Some(item) = self.tools.get(self.page * 6 + (id - FIRST) as usize) {
                        let code = item["id"].as_str().unwrap_or_default();
                        let hint = match code {
                            "system.translate" => tr("translateInfo"),
                            "system.answer" => tr("answerInfo"),
                            _ => item["description"].as_str().unwrap_or_default(),
                        };
                        set(
                            h,
                            &format!(
                                "{}\t{}\t{}",
                                name(item).replace(char::is_control, " "),
                                hint.replace(char::is_control, " "),
                                glyph(code)
                            ),
                        );
                    } else {
                        visible = false
                    }
                    !paused
                }
                OUT | BACK | ACCEPT | USE => {
                    visible = self.shown
                        && (id != USE
                            || (!review && unsafe { GetWindowTextLengthW(self.h(OUT)) } <= 16384));
                    true
                }
                PREV | NEXT | COUNT => {
                    visible = !self.shown && pages > 1;
                    !paused && id != COUNT
                }
                GO => !review,
                MIC => !self.busy && !review,
                DRAFT => true,
                TITLE | STATUS => false,
                _ => !review && !paused,
            };
            unsafe {
                EnableWindow(h, enabled as i32);
                ShowWindow(h, if visible { SW_SHOWNA } else { SW_HIDE });
            }
        }
        unsafe {
            SendMessageW(
                self.h(DRAFT),
                EM_SETREADONLY,
                (paused || review) as usize,
                0,
            );
        }
    }
    fn reset(&mut self) {
        if self.ticket.take().is_some() {
            send(json!({"op":"dismiss"}))
        }
        self.shown = false;
        set(self.h(OUT), "");
        self.note(tr("hint"));
    }
    fn request(&mut self, v: Value) {
        self.busy = true;
        self.shown = false;
        self.note(tr("run"));
        self.refresh();
        send(v)
    }
    pub fn control(&mut self, id: u32) {
        if !self.ready {
            return;
        }
        let input = self.h(DRAFT);
        let out = self.h(OUT);
        if matches!(id, TAB | REVERSE) {
            unsafe {
                let mut list: Vec<_> = self
                    .controls
                    .iter()
                    .filter_map(|&(_, h)| {
                        (IsWindowVisible(h) != 0 && IsWindowEnabled(h) != 0).then_some(h)
                    })
                    .collect();
                if id == REVERSE {
                    list.reverse()
                }
                if let Some(i) = list.iter().position(|&h| h == GetFocus()) {
                    SetFocus(list[(i + 1) % list.len()]);
                } else {
                    self.focus()
                }
            }
            return;
        }
        if self.busy || self.voice {
            if matches!(id, ESC | GO) {
                send(json!({"op":"cancel"}))
            } else if self.voice && matches!(id, MIC | DICTATE | END) {
                send(json!({"op":"finish"}))
            }
            return;
        }
        if self.ticket.is_some() && !matches!(id, ACCEPT | BACK | ESC) {
            return;
        }
        match id {
            ESC if !self.shown && self.mode.is_empty() => send(json!({"op":"close"})),
            ESC | BACK | MODE => {
                if !self.shown || id == MODE {
                    self.mode.clear()
                }
                self.reset();
                self.refresh();
                self.focus()
            }
            CHANGE if self.shown && text(input) != self.original => {
                self.reset();
                self.refresh()
            }
            PREV | NEXT if !self.shown => {
                let n = self.tools.len().div_ceil(6).max(1);
                self.page = (self.page + if id == PREV { n - 1 } else { 1 }) % n;
                self.refresh()
            }
            RELOAD => {
                self.mode.clear();
                self.request(json!({"op":"refresh"}))
            }
            SKILL => self.request(json!({"op":"run","text":"import skill"})),
            MCP => {
                let s = text(input);
                let port = s.trim().strip_prefix("mcp ").unwrap_or(s.trim());
                if port.parse::<u16>().is_ok() {
                    self.request(json!({"op":"run","text":format!("mcp {port}")}))
                } else {
                    self.reset();
                    self.mode.clear();
                    self.refresh();
                    if s.is_empty() {
                        set(input, "mcp ");
                        unsafe {
                            SendMessageW(input, EM_SETSEL, 4, 4);
                        }
                    }
                    self.note(tr("mcpPort"));
                    self.focus()
                }
            }
            MIC | DICTATE => {
                if !self.has_voice {
                    self.request(json!({"op":"importVoice"}));
                    return;
                }
                self.reset();
                self.voice = true;
                unsafe {
                    SendMessageW(
                        input,
                        EM_GETSEL,
                        (&mut self.selection.0 as *mut u32) as usize,
                        (&mut self.selection.1 as *mut u32) as isize,
                    );
                }
                self.refresh();
                self.note(tr("listening"));
                send(json!({"op":"listen"}))
            }
            FIRST..=LAST if !self.shown => {
                if let Some(t) = self.tools.get(self.page * 6 + (id - FIRST) as usize) {
                    self.mode = t["id"].as_str().unwrap_or_default().to_owned();
                    let run = t["empty"] == true || !text(input).trim().is_empty();
                    let hint = t["hint"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .or_else(|| t["description"].as_str())
                        .unwrap_or_default();
                    self.note(if hint.is_empty() { tr("empty") } else { hint });
                    self.refresh();
                    self.focus();
                    if self.mode == "capture" {
                        self.request(json!({"op":"run","text":"","tool":"capture"}))
                    } else if run {
                        self.control(GO)
                    }
                }
            }
            GO => self.request(json!({"op":"run","text":text(input),"tool":self.mode})),
            USE if self.shown && unsafe { GetWindowTextLengthW(out) } <= 16384 => {
                set(input, &text(out));
                self.mode.clear();
                self.reset();
                self.refresh();
                self.focus();
                unsafe {
                    SendMessageW(input, EM_SETSEL, 0, -1);
                }
            }
            ACCEPT if self.shown => {
                if let Some(ticket) = self.ticket.take() {
                    self.request(json!({"op":"approve","ticket":ticket}))
                } else {
                    unsafe {
                        SendMessageW(out, EM_SETSEL, 0, -1);
                        SendMessageW(out, WM_COPY, 0, 0);
                    }
                    self.note(tr("copied"))
                }
            }
            _ => (),
        }
    }
    pub fn receive(&mut self, v: Value) {
        if let Some(k) = v["notice"].as_str() {
            self.note(tr(k));
            return;
        }
        if let Some(k) = v["type"].as_str() {
            match k {
                "partial" => self.note(v["text"].as_str().unwrap_or("")),
                "recording" => self.note(tr("listening")),
                "decoding" => self.note(tr("decoding")),
                _ => (),
            }
            return;
        }
        let voice = std::mem::take(&mut self.voice);
        self.busy = false;
        if let Some(items) = v["catalog"].as_array().or_else(|| v["updated"].as_array()) {
            self.tools = items.clone();
            self.page = 0;
            self.mode.clear();
            self.tools.sort_by_key(|t| {
                [
                    "system.translate",
                    "capture",
                    "studio.sheets",
                    "system.calculator",
                    "system.units",
                    "system.answer",
                    "system.windows",
                    "system.clean",
                    "system.files",
                    "system.read",
                    "system.save",
                ]
                .iter()
                .position(|&k| t["id"] == k)
                .unwrap_or(100)
            });
        }
        if v["catalog"].is_array() {
            self.has_voice = !v["voice"].is_null();
            self.reset();
            self.refresh();
            self.focus();
            if !self.ready {
                set(self.h(DRAFT), v["draft"].as_str().unwrap_or_default())
            }
            self.ready = true;
            if let Some(e) = v["initialError"].as_str() {
                self.note(tr(e))
            } else if v["submit"] == true && !v["draft"].as_str().unwrap_or_default().is_empty() {
                self.control(GO)
            } else if v["invalid"] == true {
                self.note(tr("broken"))
            }
            return;
        }
        if let Some(e) = v["error"].as_str() {
            self.refresh();
            self.focus();
            self.note(match e {
                "modelKey" => tr("noModel"),
                _ if tr(e) != "Snapling" => tr(e),
                _ if voice => tr("microphone"),
                _ => tr("invalid"),
            });
            return;
        }
        if v["voiceReady"].is_string() {
            self.has_voice = true;
            self.refresh();
            self.note(tr("voiceReady"));
            self.focus();
            return;
        }
        if let Some(s) = v["heard"].as_str() {
            self.refresh();
            self.focus();
            let (a, b) = self.selection;
            unsafe {
                let h = self.h(DRAFT);
                if GetWindowTextLengthW(h) as usize + s.encode_utf16().count()
                    > 16384 + (b - a) as usize
                {
                    self.note(tr("tooBig"));
                    return;
                }
                SendMessageW(h, EM_SETSEL, a as usize, b as isize);
                SendMessageW(h, EM_REPLACESEL, 1, wide(s).as_ptr() as isize);
            }
            self.note(tr("heard"));
            return;
        }
        if let Some(id) = v["opened"].as_str() {
            self.mode.clear();
            self.refresh();
            self.note(&format!("{} · {}", tr("opened"), self.title(id)));
            return;
        }
        self.original = text(self.h(DRAFT));
        self.ticket = v["ticket"].as_u64();
        self.shown = true;
        let kind = v["review"].as_str().unwrap_or("result");
        self.note(tr(kind));
        let mut parts = vec![];
        if let Some(s) = v["provider"].as_str() {
            parts.push(format!("{} {s}", tr("notice")))
        }
        if let Some(s) = v["progress"].as_str() {
            parts.push(s.to_owned())
        }
        if let Some(s) = v["detail"].as_str() {
            parts.push(s.into())
        }
        if let Some(steps) = v["steps"].as_array() {
            parts.push(
                steps
                    .iter()
                    .filter_map(Value::as_str)
                    .map(|id| format!("{} ({id})", self.title(id)))
                    .collect::<Vec<_>>()
                    .join(" → "),
            )
        }
        if kind == "route" {
            parts.push(tr("routeNotice").into())
        }
        if let Some(s) = v["input"].as_str().or_else(|| v["output"].as_str()) {
            parts.push(s.into())
        }
        if let Some(s) = v["instruction"].as_str() {
            parts.push(format!("{}\n{s}", tr("details")))
        }
        if let Some(tools) = v["tools"].as_array() {
            parts.extend(tools.iter().map(Value::to_string))
        }
        let result = parts.join("\n\n");
        if result.contains('\0') || result.len() > 196608 {
            self.reset();
            self.refresh();
            self.note(tr("tooBig"));
            return;
        }
        set(self.h(OUT), &result);
        set(
            self.h(ACCEPT),
            tr(if self.ticket.is_none() {
                "copy"
            } else if matches!(kind, "route" | "call" | "external") {
                "send"
            } else {
                "confirm"
            }),
        );
        self.refresh();
        unsafe {
            SetFocus(self.h(if self.ticket.is_some() { BACK } else { OUT }));
        }
    }
}
impl Drop for Panel {
    fn drop(&mut self) {
        PROXY.set(None);
        unsafe {
            RemoveWindowSubclass(self.hwnd, Some(parent), 1);
            for (id, h) in self.controls.drain(..) {
                RemoveWindowSubclass(h, Some(child), id as usize);
                DestroyWindow(h);
            }
            for f in self.fonts.drain(..) {
                DeleteObject(f);
            }
        }
    }
}
