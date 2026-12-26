use super::*;
use windows_sys::Win32::UI::{
    Controls::{EM_EMPTYUNDOBUFFER, EM_REPLACESEL, EM_SETLIMITTEXT, EM_SETSEL},
    Input::Ime::*,
};

pub static BAR: AtomicUsize = AtomicUsize::new(0);
pub const OPEN: u32 = WM_APP + 8;
pub const CHANGED: u32 = WM_APP + 9;
pub const BLUR: u32 = WM_APP + 10;

static EDIT_TRANSLATION: AtomicBool = AtomicBool::new(false);

fn single_line(s: &str) -> String {
    s.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

unsafe extern "system" fn edit_proc(
    h: HWND,
    m: u32,
    w: usize,
    l: isize,
    _sub: usize,
    _data: usize,
) -> isize {
    if m == WM_PASTE {
        if let Some(text) = clip_read(h) {
            let value = wide(&single_line(&text));
            SendMessageW(h, EM_REPLACESEL, 1, value.as_ptr() as _);
        }
        return 0;
    }
    if m == WM_CHAR && w == 1 {
        SendMessageW(h, EM_SETSEL, 0, -1);
        return 0;
    }
    let result = DefSubclassProc(h, m, w, l);
    if matches!(m, WM_SETFOCUS | WM_KILLFOCUS | WM_IME_ENDCOMPOSITION) {
        InvalidateRect(h, null(), 1);
    }
    if m == WM_PAINT && GetWindowTextLengthW(h) == 0 && !composing(h) {
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        r.left = 4;
        let dc = GetDC(h);
        let old = SelectObject(dc, SendMessageW(h, WM_GETFONT, 0, 0) as _);
        SetTextColor(dc, MUTED);
        SetBkMode(dc, TRANSPARENT as _);
        let hint = wide(if EDIT_TRANSLATION.load(Ordering::Relaxed) {
            "输入或粘贴文字，回车翻译"
        } else {
            "搜索工具，或输入文字翻译"
        });
        let mut lf = LOGFONTW::default();
        GetObjectW(
            GetCurrentObject(dc, OBJ_FONT as _),
            size_of::<LOGFONTW>() as _,
            (&mut lf as *mut LOGFONTW).cast(),
        );
        let px = lf.lfHeight.abs();
        if !smooth::label(dc, &hint, r, MUTED, (px, false), false) {
            DrawTextW(
                dc,
                hint.as_ptr(),
                -1,
                &mut r,
                DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
            );
        }
        SelectObject(dc, old);
        ReleaseDC(h, dc);
    }
    result
}
pub unsafe fn composing(h: HWND) -> bool {
    let ctx = ImmGetContext(h);
    if ctx.is_null() {
        return false;
    }
    let active = ImmGetCompositionStringW(ctx, GCS_COMPSTR, null_mut(), 0) > 0;
    ImmReleaseContext(h, ctx);
    active
}

#[derive(Default)]
pub struct Bar {
    pub hwnd: HWND,
    pub edit: HWND,
    pub visible: bool,
    font: HFONT,

    work: RECT,
    pub anchor: Option<POINT>,
    previous: HWND,
    width: i32,
    dpi: i32,
    pub controls: Controls,
    pub search: tools::Search,
    query: String,
    pub translating: bool,
    return_query: String,
    page: usize,
    pub busy: bool,
    pub valid: bool,
    pub body: String,
    pub copied: bool,
    pub scroll: i32,
    max_scroll: i32,
    wheel: Wheel,
    top: Option<i32>,
    startup: bool,
}
impl Bar {
    pub unsafe fn create(hwnd: HWND) -> Option<Self> {
        if hwnd.is_null() {
            return None;
        }
        BAR.store(hwnd as usize, Ordering::Relaxed);
        let edit = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            null(),
            WS_VISIBLE | WS_CHILD | ES_AUTOHSCROLL as u32,
            0,
            0,
            1,
            1,
            hwnd,
            11 as _,
            GetModuleHandleW(null()),
            null_mut(),
        );
        if edit.is_null() || SetWindowSubclass(edit, Some(edit_proc), 1, 0) == 0 {
            return None;
        }
        SendMessageW(edit, EM_SETLIMITTEXT, 8194, 0);
        Some(Self {
            hwnd,
            edit,
            ..Self::default()
        })
    }
    pub unsafe fn read(&self) -> String {
        let mut text = vec![0; 8195];
        let len = GetWindowTextW(self.edit, text.as_mut_ptr(), text.len() as _);
        String::from_utf16_lossy(&text[..len as usize])
            .trim()
            .to_owned()
    }
    pub fn reset(&mut self) {
        self.busy = false;
        self.body.clear();
        self.valid = false;
        self.copied = false;
        self.scroll = 0;
        self.max_scroll = 0;
        self.wheel = Wheel::default();
    }

    pub unsafe fn close(&mut self) {
        if !self.visible {
            return;
        }
        self.visible = false;
        ShowWindow(self.hwnd, SW_HIDE);
        SetWindowTextW(self.edit, wide("").as_ptr());
        SendMessageW(self.edit, EM_EMPTYUNDOBUFFER, 0, 0);
        self.reset();
        self.controls = Controls::default();
        self.return_query.clear();
        self.query.clear();
        self.translating = false;
        self.anchor = None;
        EDIT_TRANSLATION.store(false, Ordering::Relaxed);
    }
    pub unsafe fn open(&mut self, anchor: Option<POINT>) {
        let monitor = MonitorFromPoint(anchor.unwrap_or_else(cursor), MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        GetMonitorInfoW(monitor, &mut info);
        let (mut dx, mut dy) = (96, 96);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        self.dpi = (dx as i32).clamp(96, 288);
        self.anchor = anchor;
        self.top = None;
        self.startup = startup::enabled();
        self.previous = GetForegroundWindow();
        self.work = info.rcWork;
        let dpi = self.dpi;
        let z = |n: i32| (n * dpi + 48) / 96;
        self.width = z(if anchor.is_some() { 440 } else { 516 })
            .min(self.work.right - self.work.left - z(12));
        self.page = ((self.work.bottom - self.work.top - z(126)) / z(50)).clamp(1, 6) as usize;
        let font = CreateFontW(
            -z(17),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET as _,
            0,
            0,
            CLEARTYPE_QUALITY as _,
            0,
            wide("Microsoft YaHei UI").as_ptr(),
        );
        SendMessageW(self.edit, WM_SETFONT, font as usize, 0);
        if !self.font.is_null() {
            DeleteObject(self.font);
        }
        self.font = font;
        SetWindowPos(
            self.edit,
            null_mut(),
            z(57),
            z(18),
            (self.width - z(109)).max(1),
            z(26),
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        self.search.update(tools::TOOLS, "");
        self.visible = true;
        self.paint();
        // A consumed middle click may leave the source window in the foreground.
        // Only coordinate activation for a user-triggered launcher, never for results.
        if SetForegroundWindow(self.hwnd) == 0
            && anchor.is_some()
            && !self.previous.is_null()
            && GetForegroundWindow() == self.previous
            && IsHungAppWindow(self.previous) == 0
        {
            use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
            let ours = GetCurrentThreadId();
            let other = GetWindowThreadProcessId(self.previous, null_mut());
            if other != 0 && other != ours && AttachThreadInput(ours, other, 1) != 0 {
                SetForegroundWindow(self.hwnd);
                AttachThreadInput(ours, other, 0);
            }
        }
        SetFocus(self.edit);
        InvalidateRect(self.edit, null(), 1);
        UpdateWindow(self.edit);
    }
    // The native edit paints its own caret and text. Repaint the surrounding
    // frame only when visible results, translation direction or controls change.
    fn update_query(&mut self, text: String) -> bool {
        let mut repaint =
            self.busy || self.valid || !self.body.is_empty() || self.controls.hover != Action::None;
        self.controls.hover = Action::None;
        self.reset();
        if !self.translating {
            let mut next = tools::Search::default();
            next.update(tools::TOOLS, &text);
            repaint |=
                self.search != next || engine::direction(&self.query) != engine::direction(&text);
            self.search = next;
        }
        self.query = text;
        repaint
    }
    unsafe fn mode(&mut self, active: bool, text: &str) {
        self.translating = active;
        EDIT_TRANSLATION.store(active, Ordering::Relaxed);
        self.reset();
        self.controls.hover = Action::None;
        self.query = text.to_string();
        if !active {
            self.search.update(tools::TOOLS, text);
        }
        SetWindowTextW(self.edit, wide(text).as_ptr());
        SendMessageW(self.edit, EM_SETSEL, text.encode_utf16().count(), -1);
        SendMessageW(self.edit, EM_EMPTYUNDOBUFFER, 0, 0);
        InvalidateRect(self.edit, null(), 1);
        SetFocus(self.edit);
        self.paint();
    }
    pub fn step(&mut self, delta: i32) -> bool {
        if self.translating {
            self.scroll_by(delta * self.dpi / 2)
        } else {
            let old = self.search.selected;
            self.search.step(delta, self.page);
            let changed = old != self.search.selected || self.controls.hover != Action::None;
            self.controls.hover = Action::None;
            changed
        }
    }
    fn scroll_by(&mut self, delta: i32) -> bool {
        let next = (self.scroll + delta).clamp(0, self.max_scroll);
        if next == self.scroll {
            return false;
        }
        self.scroll = next;
        true
    }
    pub fn wheel(&mut self, raw: i32) -> bool {
        if self.translating {
            let pixels = self.wheel.delta(raw, self.dpi / 2);
            return self.scroll_by(pixels);
        }
        let offset = self.wheel.delta(raw, 1);
        let current = self.search.selected as i32;
        let last = self.search.results.len().saturating_sub(1) as i32;
        let next = (current + offset).clamp(0, last);
        next != current && self.step(next - current)
    }

    fn draw(&mut self, registry: &[tools::Tool]) -> Option<Surface> {
        let dpi = self.dpi;
        let z = |v: i32| (v * dpi + 48) / 96;
        let w = self.width;
        let header = z(60);
        let row = z(50);
        let pad = z(18);
        let mut full = 0;
        let content = if self.translating {
            if self.body.is_empty() {
                0
            } else {
                let tmp = Surface::new(1, 1, None)?;
                full = tmp.text(
                    &self.body,
                    rect(0, 0, w - 2 * pad, 0),
                    z(18),
                    false,
                    DARK,
                    DT_CALCRECT | DT_WORDBREAK | DT_EXTERNALLEADING,
                );
                full.clamp(
                    z(28),
                    z(224).min((self.work.bottom - self.work.top - z(156)).max(z(28))),
                ) + z(29)
            }
        } else {
            z(16) + row * self.page.min(self.search.results.len()) as i32
        };
        let foot = header + content;
        let h = foot + z(42);
        let s = Surface::frame(w, h)?;
        s.fill(rect(0, 0, w, h), WHITE);
        let controls = &mut self.controls;
        controls.clear();
        if self.translating {
            tools::TRANSLATE_ICON.paint(&s, z(16), z(15), z(30));
        } else {
            s.icon(1, z(16), z(15), z(30));
        }
        s.close_button(controls, rect(w - z(41), z(15), z(30), z(30)));
        if content > 0 {
            s.fill(rect(pad, header, w - 2 * pad, 1), HAIRLINE);
        }
        if self.translating {
            if content > 0 {
                self.max_scroll = s.paragraph(
                    &self.body,
                    rect(pad, header + z(14), w - 2 * pad, content - z(29)),
                    z(18),
                    full,
                    &mut self.scroll,
                );
            }
        } else {
            for (i, &action) in self
                .search
                .results
                .iter()
                .enumerate()
                .skip(self.search.first)
                .take(self.page)
            {
                let (name, info, icon) = match action {
                    Action::Tool(id) => {
                        let t = &registry[id];
                        (t.name, t.description, t.icon)
                    }
                    Action::TranslateText => (
                        "翻译这段文字",
                        if engine::direction(&self.query) == "zh-en" {
                            "中文 → 英语"
                        } else {
                            "英语 → 中文"
                        },
                        tools::TRANSLATE_ICON,
                    ),
                    _ => continue,
                };
                let y = header + z(8) + (i - self.search.first) as i32 * row;
                let bounds = rect(z(9), y, w - z(18), row - z(2));
                controls.add(bounds, action);
                let selected = i == self.search.selected;
                if selected || controls.hover == action {
                    s.rounded(bounds, z(8), if selected { color(0xe5f6f2) } else { SOFT });
                }
                icon.paint(&s, z(20), y + z(8), z(32));
                let text_x = z(65);
                let text_w = w - text_x - z(66);
                let style = DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS;
                s.text(
                    name,
                    rect(text_x, y + z(3), text_w, z(24)),
                    z(15),
                    true,
                    DARK,
                    style,
                );
                s.text(
                    info,
                    rect(text_x, y + z(25), text_w, z(20)),
                    z(12),
                    false,
                    if selected { color(0x376962) } else { MUTED },
                    style,
                );
                if selected {
                    let a = w - z(39);
                    let b = y + z(26);
                    s.stroke(&[(a + z(12), b - z(8)), (a + z(12), b), (a, b)], z(2), TEAL);
                    s.stroke(
                        &[(a + z(4), b - z(4)), (a, b), (a + z(4), b + z(4))],
                        z(2),
                        TEAL,
                    );
                }
            }
            let n = self.search.results.len() as i32;
            if n > self.page as i32 {
                let track = content - z(16);
                let size = (track * self.page as i32 / n).max(z(12));
                let y = header
                    + z(8)
                    + (track - size) * self.search.first as i32 / (n - self.page as i32);
                s.rounded(rect(w - z(6), y, z(3), size), z(2), color(0x97b5b2));
            }
        }
        s.fill(rect(0, foot, w, h - foot), SOFT);
        s.fill(rect(0, foot, w, 1), HAIRLINE);
        let btn = |x, width| rect(x, foot + z(6), z(width), z(30));
        if self.translating {
            controls.button(&s, btn(z(8), 74), Action::Back, "返回工具", z(13));
            controls.button(&s, btn(z(85), 70), Action::Settings, "模型设置", z(13));
            if w >= z(327) {
                controls.button(&s, btn(z(160), 48), Action::Exit, "退出", z(13));
            }
            controls.button(
                &s,
                btn(w - z(98), 85),
                Action::Submit,
                if self.busy {
                    "翻译中…"
                } else if self.copied {
                    "已复制"
                } else if self.valid {
                    "复制译文"
                } else {
                    "翻译"
                },
                z(13),
            );
        } else {
            if self.query.is_empty() && w >= z(248) {
                let toggle = btn(z(9), 98);
                controls.add(toggle, Action::Startup);
                if controls.hover == Action::Startup {
                    s.rounded(toggle, z(7), MINT);
                }
                let on = self.startup;
                let y = foot + z(13);
                s.rounded(
                    rect(pad, y, z(29), z(16)),
                    z(8),
                    if on { TEAL } else { color(0xa7b7c0) },
                );
                s.rounded(
                    rect(pad + z(if on { 15 } else { 2 }), y + z(2), z(12), z(12)),
                    z(6),
                    WHITE,
                );
                s.text(
                    "开机自启",
                    btn(z(52), 55),
                    z(12),
                    false,
                    if on { TEAL } else { MUTED },
                    DT_SINGLELINE | DT_VCENTER,
                );
            } else if w >= z(345) {
                s.text(
                    "上下键选择    回车确认",
                    btn(pad, 170),
                    z(12),
                    false,
                    MUTED,
                    DT_SINGLELINE | DT_VCENTER,
                );
            }
            controls.button(&s, btn(w - z(137), 72), Action::Settings, "模型设置", z(13));
            s.fill(rect(w - z(61), foot + z(14), 1, z(14)), color(0xd5dfe2));
            controls.button(&s, btn(w - z(57), 48), Action::Exit, "退出", z(13));
        }
        Some(s)
    }

    pub unsafe fn paint(&mut self) {
        if !self.visible {
            return;
        }
        let Some(s) = self.draw(tools::TOOLS) else {
            return;
        };
        let (w, h) = (s.w, s.h);
        let a = self.work;
        let mut p = if let Some(pt) = self.anchor {
            near_cursor(a, pt, w, h, self.dpi / 16)
        } else {
            POINT {
                x: (a.left + a.right - w) / 2,
                y: (a.top + (a.bottom - a.top) / 4)
                    .min(a.bottom - h - self.dpi / 16)
                    .max(a.top),
            }
        };
        // Keep the edit and caret anchored while filtering near the bottom.
        let top = self.top.get_or_insert(p.y);
        *top = (*top).min(a.bottom - h - self.dpi / 16).max(a.top);
        p.y = *top;
        FRAME.set(Some(s));
        place(
            self.hwnd,
            p,
            w,
            h,
            if IsWindowVisible(self.hwnd) == 0 {
                0
            } else {
                SWP_NOACTIVATE
            },
        );
        InvalidateRect(self.hwnd, null(), 0);
        UpdateWindow(self.hwnd);
    }
}

impl App {
    pub unsafe fn open_bar(&mut self) {
        self.hide();
        self.bar.open(None);
    }
    pub unsafe fn dismiss_bar(&mut self) {
        let previous = self.bar.previous;
        let restore = self.bar.visible && GetForegroundWindow() == self.bar.hwnd;
        self.hide();
        if restore && !previous.is_null() && IsWindow(previous) != 0 {
            SetForegroundWindow(previous);
        }
    }
    pub unsafe fn settings(&mut self) {
        let b = &self.bar;
        let state = b.visible.then(|| {
            (
                b.anchor,
                b.translating,
                b.read(),
                b.return_query.clone(),
                b.previous,
            )
        });
        let retry_text = self
            .card
            .as_ref()
            .filter(|c| c.failed && !c.source.is_empty())
            .map(|c| (c.point, c.source.clone()));
        self.hide();
        self.translator.take();
        provider::settings(self.host);
        if let Some((anchor, active, text, query, previous)) = state {
            self.bar.open(anchor);
            self.bar.previous = previous;
            self.bar.return_query = query;
            self.bar.mode(active, &text);
        } else if let Some((point, source)) = retry_text {
            self.bar.open(Some(point));
            self.bar.mode(true, &source);
        }
    }
    pub unsafe fn enter_translation(&mut self) {
        self.bar.return_query = self.bar.read();
        self.bar.mode(true, "");
    }
    pub unsafe fn bar_action(&mut self, action: Action) {
        match action {
            Action::Tool(index) => {
                if let Some(tool) = tools::TOOLS.get(index) {
                    match tool.command {
                        tools::Command::Translate => self.enter_translation(),
                        tools::Command::Capture => self.capture(),
                    }
                }
            }
            Action::TranslateText => {
                let text = self.bar.read();
                self.bar.return_query = text.clone();
                self.bar.mode(true, &text);
                self.submit()
            }
            Action::Submit => self.submit(),
            Action::Back => {
                GEN.fetch_add(1, Ordering::AcqRel);
                KillTimer(self.host, 2);
                let query = std::mem::take(&mut self.bar.return_query);
                self.bar.mode(false, &query);
                SendMessageW(self.bar.edit, EM_SETSEL, 0, -1);
            }
            Action::Dismiss => self.dismiss_bar(),
            Action::Settings => self.settings(),
            Action::Startup => match startup::toggle() {
                Ok(on) => {
                    self.bar.startup = on;
                    self.bar.paint();
                }
                Err(msg) => notice(msg),
            },
            Action::Exit => {
                PostMessageW(self.host, QUIT, 0, 0);
            }
            _ => {
                SetFocus(self.bar.edit);
            }
        }
    }
    pub unsafe fn sync_query(&mut self) {
        let text = self.bar.read();
        if text == self.bar.query {
            return;
        }
        GEN.fetch_add(1, Ordering::AcqRel);
        KillTimer(self.host, 2);
        if self.bar.update_query(text) {
            self.bar.paint();
        }
    }
    pub unsafe fn bar_key(&mut self, key: u16, repeated: bool) {
        // EN_CHANGE posts a notification. A quick Enter can reach us first.
        self.sync_query();
        match key {
            VK_UP | VK_DOWN => {
                if self.bar.step(if key == VK_UP { -1 } else { 1 }) {
                    self.bar.paint();
                }
            }
            _ if repeated => (),
            VK_ESCAPE if self.bar.translating => self.bar_action(Action::Back),
            VK_ESCAPE => self.dismiss_bar(),
            VK_RETURN if self.bar.translating => self.submit(),
            VK_RETURN if GetKeyState(VK_CONTROL as i32) < 0 && !self.bar.read().is_empty() => {
                self.bar_action(Action::TranslateText)
            }
            VK_RETURN => self.bar_action(self.bar.search.current()),
            _ => (),
        }
    }
    pub unsafe fn submit(&mut self) {
        let b = &mut self.bar;
        if !b.visible || b.busy {
            return;
        }
        if b.valid {
            b.copied = copy_text(self.host, &b.body);
            if !b.copied {
                notice("剪贴板被占用，请重试。")
            }
            b.paint();
            return;
        }
        let src = b.read();
        if src.is_empty() {
            SetFocus(b.edit);
            return;
        }
        b.reset();
        b.busy = true;
        b.paint();
        let id = GEN.fetch_add(1, Ordering::AcqRel) + 1;
        self.queue(Job {
            id,
            input: worker::Source::Text(src),
        });
        SetTimer(self.host, 2, 35000, None);
    }
}

#[test]
fn paste_lines() {
    assert_eq!(single_line("  Hello\r\nworld!\n\n"), "Hello world!");
}

#[test]
fn dynamic_rows_and_scroll() {
    use tools::{Icon, TOOLS, Tool};
    let mut demo: Vec<Tool> = TOOLS.iter().map(|t| Tool { ..*t }).collect();
    for (name, description, mark, tint) in [
        ("文字识别", "提取图片中的文字", "文", 0x985633),
        ("颜色拾取", "读取屏幕颜色", "色", 0xa44971),
        ("计算器", "计算表达式", "算", 0x426295),
        ("笔记", "快速记录想法", "记", 0x347360),
        ("单位换算", "常用单位换算", "换", 0x914e3c),
    ] {
        demo.push(Tool {
            name,
            description,
            aliases: &[],
            icon: Icon::Letter(mark, color(tint)),
            command: tools::Command::Translate,
        });
    }
    for dpi in [96, 120, 144, 168, 192, 216, 240, 264, 288] {
        let z = |v: i32| (v * dpi + 48) / 96;
        let mut bar = Bar {
            dpi,
            width: z(516),
            page: 6,
            ..Default::default()
        };
        if dpi == 96 || dpi == 120 {
            bar.search.update(TOOLS, "");
            let s = bar.draw(TOOLS).unwrap();
            s.text(
                "搜索工具，或输入文字翻译",
                rect(z(60), z(16), z(375), z(27)),
                z(17),
                false,
                MUTED,
                DT_SINGLELINE | DT_VCENTER,
            );
            save_png(
                format!("target/launcher-{dpi}.png").as_ref(),
                s.w,
                s.h,
                s.pixels(rect(0, 0, s.w, s.h)).unwrap(),
            )
            .unwrap();
        }
        bar.search.update(&demo, "");
        let s = bar.draw(&demo).unwrap();
        assert_eq!(
            bar.controls.hit(POINT {
                x: z(36),
                y: s.h - z(21)
            }),
            Action::Startup
        );
        for row in 0..6 {
            assert_eq!(
                bar.controls.hit(POINT {
                    x: z(74),
                    y: z(92 + row * 50)
                }),
                Action::Tool(row as usize)
            );
        }
        assert_eq!(
            bar.controls.hit(POINT {
                x: s.w - z(32),
                y: s.h - z(21)
            }),
            Action::Exit
        );
        if dpi == 144 {
            s.text(
                "搜索工具，或输入文字翻译",
                rect(z(60), z(16), z(375), z(27)),
                z(17),
                false,
                MUTED,
                DT_SINGLELINE | DT_VCENTER,
            );
            save_png(
                "target/extended-demo.png".as_ref(),
                s.w,
                s.h,
                s.pixels(rect(0, 0, s.w, s.h)).unwrap(),
            )
            .unwrap();
        }
        bar.step(-1);
        bar.draw(&demo).unwrap();
        assert_eq!(
            bar.controls.hit(POINT {
                x: z(90),
                y: z(342)
            }),
            Action::Tool(6)
        );
        bar.search.update(&demo, "some text to translate");
        bar.draw(&demo).unwrap();
        assert_eq!(
            bar.controls.hit(POINT { x: z(90), y: z(92) }),
            Action::TranslateText
        );
        assert_eq!(
            bar.controls.hit(POINT {
                x: z(90),
                y: z(342)
            }),
            Action::None
        );
    }
}

#[test]
#[ignore = "native rendering benchmark"]
fn render_bench() {
    let mut bar = Bar {
        dpi: 144,
        width: 774,
        page: 6,
        ..Default::default()
    };
    bar.search.update(tools::TOOLS, "");
    let mut samples = vec![];
    for i in 0..210 {
        let start = std::time::Instant::now();
        bar.step(1);
        let frame = bar.draw(tools::TOOLS).unwrap();
        FRAME.set(Some(frame));
        unsafe {
            GdiFlush();
        }
        if i >= 10 {
            samples.push(start.elapsed().as_micros());
        }
    }
    samples.sort_unstable();
    println!("Launcher us: median {} p95 {}", samples[100], samples[189]);
}

#[test]
fn icons_have_transparent_corners_and_smooth_edges() {
    for dpi in (96..=288).step_by(24) {
        for (id, logical) in [(1, 16), (1, 30), (2, 22), (2, 30), (2, 32), (3, 32)] {
            let size = (dpi * logical + 48) / 96;
            let s = Surface::new(size, size, None).unwrap();
            let r = rect(0, 0, size, size);
            let draw = |bg| {
                s.fill(r, bg);
                s.icon(id, 0, 0, size);
                s.pixels(r).unwrap()
            };
            // A partially transparent pixel changes by less than 255 between backgrounds.
            let light = draw(WHITE);
            let dark = draw(0);
            let delta = |i: usize| light[i].abs_diff(dark[i]);
            assert_eq!(delta(0), 255);
            assert_eq!(delta(((size / 2) * size + size / 2) as usize * 4), 0);
            assert!(
                (0..light.len())
                    .step_by(4)
                    .filter(|&i| (1..255).contains(&delta(i)))
                    .count()
                    >= 4,
                "icon {id} at {dpi} dpi"
            );
        }
    }
}

#[test]
fn typing_and_precision_wheel() {
    let mut b = Bar {
        dpi: 144,
        page: 6,
        ..Default::default()
    };
    b.search.update(tools::TOOLS, "");
    for _ in 0..3 {
        assert!(!b.wheel(-30));
    }
    assert!(b.wheel(-30));
    assert_eq!(b.search.current(), Action::Tool(1));
    assert!(!b.wheel(-240));
    assert!(b.wheel(120));
    assert!(b.update_query("hello".into()));
    assert!(!b.update_query("hello world".into()));
    assert_eq!(b.query, "hello world");
    assert!(b.update_query("你好".into()));
    b.translating = true;
    b.max_scroll = 90;
    assert!(b.wheel(-30));
    assert_eq!(b.scroll, 18);
    assert!(b.wheel(-240));
    assert_eq!(b.scroll, 90);
    assert!(!b.wheel(-120));
    b.busy = true;
    assert!(b.update_query("轻".into()));
    assert!(!b.busy);
    assert!(!b.update_query("轻划".into()));
}
