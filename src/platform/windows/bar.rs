#[path = "home.rs"]
mod home;
#[path = "inline.rs"]
mod inline;
pub(crate) use inline::EVENT as TASK_EVENT;
#[path = "market.rs"]
mod market;
use super::*;
pub use market::STORE_DONE;
use snapling::plugins::{Catalog, Change, Kind, Plugin, builtins};
#[path = "plugin_browser.rs"]
mod plugin_browser;
#[path = "plugins_ui.rs"]
mod plugins_ui;
pub use plugins_ui::{REFRESH, install_file, invalidate_catalog};
use tools::Filter;
thread_local! { static CUE:RefCell<String>=const{RefCell::new(String::new())}; }

use windows_sys::Win32::UI::{
    Controls::{EM_EMPTYUNDOBUFFER, EM_GETSEL, EM_REPLACESEL, EM_SETLIMITTEXT, EM_SETSEL},
    Input::Ime::*,
};

pub static BAR: AtomicUsize = AtomicUsize::new(0);
pub const OPEN: u32 = WM_APP + 8;
pub const CHANGED: u32 = WM_APP + 9;
pub const BLUR: u32 = WM_APP + 10;

static EDIT_TRANSLATION: AtomicBool = AtomicBool::new(false);

// Settings are local to this shell. Exact aliases keep them off the
// default list and out of ordinary sentences and the Unix tool registry.
fn search_entries(
    catalog: &Catalog,
    search: &mut tools::Search,
    text: &str,
    filter: Option<Filter>,
) {
    catalog.search_scoped(search, text, filter);
    if filter.is_some() {
        return;
    }
    let q = text.trim();
    if q.is_empty() {
        return;
    }
    let available = crate::assistant::enabled() && !store::packaged();
    let command = match q.to_ascii_lowercase().as_str() {
        _ if available && crate::assistant::shortcut(q) => Some(Action::Assistant),
        "关于"
        | "关于轻划"
        | "轻划官网"
        | "联系作者"
        | "about"
        | "contact"
        | "about snapling"
        | "snapling"
        | "snapling について"
        | "snaplingについて"
        | "お問い合わせ"
        | "snapling 정보"
        | "개발자 문의" => Some(Action::About),
        "插件"
        | "插件管理"
        | "插件中心"
        | "plugin"
        | "plugins"
        | "manage plugins"
        | "拡張"
        | "プラグイン"
        | "プラグイン管理"
        | "플러그인"
        | "플러그인 관리" => Some(Action::Manage),
        "导入插件" | "import" | "読み込む" | "가져오기" => Some(Action::Install),
        "语言" | "界面语言" | "language" | "languages" | "言語" | "언어" | "字号" | "font" => {
            Some(Action::Languages)
        }
        "插件库"
        | "插件商店"
        | "plugin store"
        | "store"
        | "플러그인 스토어"
        | "스토어"
        | "插件市场"
        | "library"
        | "ストア"
        | "資料室"
        | "자료실"
            if search.results.first() == Some(&Action::TranslateText) =>
        {
            Some(Action::Library)
        }
        _ => None,
    };
    if let Some(action) = command {
        // A pre-0.9 plugin may own an exact alias introduced by a translation.
        let keep = matches!(search.current(), Action::Plugin(i)
            if !catalog.entries[i].system() && catalog.entries[i].exact_match(q));
        search.results.insert(usize::from(keep), action);
    }
    let both = matches!(q, "设置" | "設定" | "설정") || q.eq_ignore_ascii_case("settings");
    for (action, words) in [
        (
            Action::Wake,
            [
                "唤醒",
                "快捷键",
                "鼠标中键",
                "中键",
                "hotkey",
                "唤醒与快捷键",
            ],
        ),
        (
            Action::Settings,
            ["模型", "模型设置", "服务商", "密钥", "model", "截图识别"],
        ),
    ] {
        let translated = match action {
            Action::Wake => [
                "shortcuts",
                "キー",
                "起動とキー設定",
                "단축키",
                "호출 및 단축키",
            ],
            _ => ["models", "モデル", "モデル設定", "모델", "모델 설정"],
        };
        if both
            || translated
                .iter()
                .chain(words.iter())
                .any(|word| q.eq_ignore_ascii_case(word))
        {
            // Keep the literal translation shortcut last.
            search.results.insert(search.results.len() - 1, action);
        }
    }
    if available
        && command.is_none()
        && (search.results == [Action::TranslateText]
            || matches!(search.current(),Action::Plugin(i) if catalog.entries[i].direct_action(q)
                || (crate::assistant::task(q) && !catalog.entries[i].exact_match(q))))
    {
        search.results.insert(0, Action::Assistant);
    }
}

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
        let cue = CUE.with_borrow(Clone::clone);
        let hint = wide(if !cue.is_empty() {
            &cue
        } else if EDIT_TRANSLATION.load(Ordering::Relaxed) {
            t("输入或粘贴文字，回车翻译")
        } else if crate::assistant::enabled() && !store::packaged() {
            t("搜索工具，或描述任务")
        } else {
            t("搜索工具，或输入文字翻译")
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
    font_key: Option<(i32, &'static str)>,

    work: RECT,
    pub anchor: Option<POINT>,
    previous: HWND,
    width: i32,
    dpi: i32,
    pub controls: Controls,
    pub search: tools::Search,
    pub catalog: Catalog,
    home: home::Home,
    market: market::Market,
    pub(super) managing: bool,
    filter: Filter,
    pub(super) plugin: Option<usize>,
    pending_search: tools::Search,
    previous_row: Option<usize>,
    query: String,
    inline: Option<inline::Task>,
    pub translating: bool,
    return_query: String,
    page: usize,
    pub busy: bool,
    pub valid: bool,
    pub body: String,
    paragraph: reading::Paragraph,
    zoom_wheel: Wheel,
    pub copied: bool,
    pub scroll: i32,
    max_scroll: i32,
    viewport: i32,
    wheel: Wheel,
    top: Option<i32>,
    pub(super) startup: bool,
}

// Only retained on the stack while a modal settings window is open.
struct Resume {
    anchor: Option<POINT>,
    previous: HWND,
    work: RECT,
    top: Option<i32>,
    translating: bool,
    text: String,
    return_query: String,
    position: tools::Position,
    plugin: Option<usize>,
    managing: bool,
    filter: Filter,
    store_tab: Option<u8>,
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
            home: home::Home::load(),
            ..Self::default()
        })
    }
    unsafe fn raw_input(&self) -> String {
        let length = GetWindowTextLengthW(self.edit).clamp(0, 8194);
        if length == 0 {
            return String::new();
        }
        let mut text = vec![0; length as usize + 1];
        let len = GetWindowTextW(self.edit, text.as_mut_ptr(), text.len() as _);
        String::from_utf16_lossy(&text[..len as usize])
    }
    pub unsafe fn read(&self) -> String {
        let value = self.raw_input();
        if self.plugin.is_some() || value.trim().len() == value.len() {
            value
        } else {
            value.trim().to_owned()
        }
    }
    unsafe fn snapshot(&self) -> Option<Resume> {
        self.visible.then(|| Resume {
            anchor: self.anchor,
            previous: self.previous,
            work: self.work,
            top: self.top,
            translating: self.translating,
            text: self.read(),
            return_query: self.return_query.clone(),
            position: self.search.position(tools::TOOLS),
            plugin: self.plugin,
            managing: self.managing,
            filter: self.filter,
            store_tab: self.market.tab,
        })
    }
    pub fn reset(&mut self) {
        self.inline = None;
        self.previous_row = None;
        self.busy = false;
        self.body.clear();
        self.paragraph = reading::Paragraph::default();
        self.zoom_wheel = Wheel::default();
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
        self.home.cancel();
        self.market.leave();
        self.visible = false;
        DragAcceptFiles(self.hwnd, 0);
        ShowWindow(self.hwnd, SW_HIDE);
        SetWindowTextW(self.edit, wide("").as_ptr());
        SendMessageW(self.edit, EM_EMPTYUNDOBUFFER, 0, 0);
        self.reset();
        self.controls = Controls::default();
        self.return_query.clear();
        self.query.clear();
        self.translating = false;
        self.plugin = None;
        self.managing = false;
        self.filter = Filter::All;
        CUE.with_borrow_mut(String::clear);
        self.anchor = None;
        EDIT_TRANSLATION.store(false, Ordering::Relaxed);
    }
    pub unsafe fn open(&mut self, anchor: Option<POINT>) {
        self.refresh_plugins();
        self.open_with(anchor, None);
    }
    unsafe fn edit_font(&mut self) {
        let key = (self.dpi, locale::ui().font());
        if self.font_key == Some(key) {
            return;
        }
        let font = CreateFontW(
            -((17 * self.dpi + 48) / 96),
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
            wide(locale::ui().font()).as_ptr(),
        );
        if font.is_null() {
            return;
        }
        SendMessageW(self.edit, WM_SETFONT, font as usize, 0);
        if !self.font.is_null() {
            DeleteObject(self.font);
        }
        self.font = font;
        self.font_key = Some(key);
    }
    unsafe fn open_with(&mut self, anchor: Option<POINT>, resume: Option<Resume>) {
        let monitor = match &resume {
            Some(saved) if anchor.is_none() => {
                MonitorFromRect(&saved.work, MONITOR_DEFAULTTONEAREST)
            }
            _ => MonitorFromPoint(anchor.unwrap_or_else(cursor), MONITOR_DEFAULTTONEAREST),
        };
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
        self.edit_font();
        self.visible = true;
        // Paint the restored view directly, without briefly flashing the home list.
        if let Some(saved) = resume {
            self.previous = saved.previous;
            self.top = saved.top;
            self.return_query = saved.return_query;
            self.plugin = saved.plugin;
            self.managing = saved.managing;
            self.filter = saved.filter;
            self.market.tab = saved.store_tab;
            self.mode(saved.translating, &saved.text, saved.position);
        } else {
            self.prepare_mode(false, "", tools::Position::default());
            self.paint();
        }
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
        let mut repaint = self.query.is_empty() != text.is_empty()
            || self.busy
            || self.valid
            || !self.body.is_empty()
            || self.controls.hover != Action::None;
        self.controls.hover = Action::None;
        self.reset();
        if !self.translating {
            self.build_results(&text);
            repaint |= self.search != self.pending_search
                || engine::direction(&self.query) != engine::direction(&text)
                || self.search.results.iter().any(|action| match *action {
                    Action::Tool(i) => {
                        let tool = &tools::TOOLS[i];
                        tool.hint(&self.query) != tool.hint(&text)
                    }
                    _ => false,
                });
            std::mem::swap(&mut self.search, &mut self.pending_search);
        }
        self.query = text;
        repaint
    }
    fn build_results(&mut self, text: &str) {
        if self.market.tab.is_some() {
            self.market
                .search(&mut self.pending_search, &self.catalog, text);
        } else {
            search_entries(
                &self.catalog,
                &mut self.pending_search,
                text,
                self.managing.then_some(self.filter),
            );
            if !self.managing && text.is_empty() {
                self.home
                    .arrange(&self.catalog, &mut self.pending_search.results);
            }
        }
    }
    fn prepare_mode(&mut self, active: bool, text: &str, position: tools::Position) {
        self.translating = active;
        if !active {
            self.plugin = None;
        }
        self.reset();
        self.controls.hover = Action::None;
        self.query = text.to_string();
        if active {
            let previous = self.return_query.clone();
            self.build_results(&previous);
        } else {
            self.build_results(text);
        }
        std::mem::swap(&mut self.search, &mut self.pending_search);
        self.search.restore(tools::TOOLS, position, self.page);
        self.align_page();
    }
    unsafe fn mode(&mut self, active: bool, text: &str, position: tools::Position) {
        self.prepare_mode(active, text, position);
        DragAcceptFiles(self.hwnd, i32::from(self.managing && !active));
        self.cue();
        EDIT_TRANSLATION.store(active, Ordering::Relaxed);
        SetWindowTextW(self.edit, wide(text).as_ptr());
        SendMessageW(self.edit, EM_SETSEL, text.encode_utf16().count(), -1);
        SendMessageW(self.edit, EM_EMPTYUNDOBUFFER, 0, 0);
        InvalidateRect(self.edit, null(), 1);
        self.paint();
        SetFocus(self.edit);
    }
    fn cue(&self) {
        CUE.set(if let Some(p) = self.active_plugin() {
            p.summary().to_owned()
        } else if self.shopping() {
            t("在插件商店搜索").into()
        } else if self.managing && !self.translating {
            t(plugin_browser::PLACEHOLDER).into()
        } else {
            String::new()
        });
    }
    // Preserve the edit selection, undo history and any in-flight or finished result.
    unsafe fn refresh_language(&mut self) {
        self.previous_row = None;
        self.controls.hover = Action::None;
        self.edit_font();
        self.cue();
        if !self.translating {
            let position = self.search.position(tools::TOOLS);
            self.build_results(&self.query.clone());
            std::mem::swap(&mut self.search, &mut self.pending_search);
            self.search.restore(tools::TOOLS, position, self.page);
            self.align_page();
        }
        InvalidateRect(self.edit, null(), 1);
    }
    pub fn step(&mut self, delta: i32) -> bool {
        if self.translating {
            self.scroll_by(delta * self.dpi / 2)
        } else {
            let old = self.search.selected;
            let first = self.search.first;
            self.search.step(delta, self.page);
            self.align_page();
            let changed = old != self.search.selected || self.controls.hover != Action::None;
            // With no page or hover change, only two rows need repainting.
            self.previous_row = (self.previous_row.is_none()
                && self.controls.hover == Action::None
                && first == self.search.first
                && old != self.search.selected)
                .then_some(old);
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
    pub fn zoom_wheel(&mut self, raw: i32) -> bool {
        let delta = self.zoom_wheel.delta(raw, 1);
        delta != 0 && languages::zoom((-delta).clamp(-12, 12) as i8)
    }
    pub fn wheel(&mut self, raw: i32) -> bool {
        if self.translating {
            let pixels = self.wheel.delta(raw, self.dpi / 2);
            return self.scroll_by(pixels);
        }
        let offset = self.wheel.delta(raw, 1);
        if (self.managing || self.grid()) && self.pages().total() > 1 {
            let mut changed = false;
            for _ in 0..offset.unsigned_abs().min(self.pages().total() as u32) {
                changed |= self.turn_page(offset > 0);
            }
            return changed;
        }
        let current = self.search.selected as i32;
        let last = self.search.results.len().saturating_sub(1) as i32;
        let next = (current + offset).clamp(0, last);
        next != current && self.step(next - current)
    }

    fn draw(&mut self, registry: &[tools::Tool]) -> Option<Surface> {
        let dpi = self.dpi;
        let z = |v: i32| (v * dpi + 48) / 96;
        let w = self.width;
        if self.shopping() {
            return self.draw_market();
        }
        let grid = self.grid();
        let managing = self.managing && !self.translating;
        let header = z(60) + if managing { z(plugin_browser::TABS) } else { 0 };
        let (slots, visible) = if managing {
            let pages = self.pages();
            let range = pages.range(pages.page_of(self.search.selected));
            self.search.first = range.start;
            (pages.rows().max(1), range.len())
        } else {
            (self.page.min(self.search.results.len().max(1)), self.page)
        };
        let row = z(50);
        let pad = z(18);
        let voice_panel = self.voice_panel();
        let has_progress = self
            .inline
            .as_ref()
            .is_some_and(|task| !task.progress.is_empty());
        let strip = if voice_panel || has_progress {
            z(36)
        } else {
            0
        };
        let content = if self.translating {
            if self.body.is_empty() {
                0
            } else {
                let code = self
                    .active_plugin()
                    .is_some_and(|p| matches!(p.icon, tools::Icon::Plugin(108 | 115)));
                let font = if self.valid { locale::prefs().font } else { 15 };
                let style = if !self.valid {
                    reading::Style::Message
                } else if code {
                    reading::Style::Code
                } else {
                    reading::Style::Body
                };
                let full = self
                    .paragraph
                    .measure(&self.body, z(font), w - 2 * pad, style);
                let available = (self.work.bottom - self.work.top - z(156) - strip).max(z(28));
                let body = if voice_panel {
                    z(50).min(available)
                } else {
                    full.clamp(z(28), z(282).min(available))
                };
                body + z(29) + strip
            }
        } else {
            if grid {
                z(self.grid_height())
            } else {
                z(16) + row * slots as i32
            }
        };
        let foot = header + content;
        let h = foot + z(42);
        let previous = self.previous_row.take().filter(|_| {
            !grid
                && !self.translating
                && FRAME.with_borrow(|f| f.as_ref().is_some_and(|s| s.w == w && s.h == h))
        });
        let s = Surface::frame(w, h)?;
        if previous.is_none() {
            s.fill(rect(0, 0, w, h), WHITE);
            self.controls.clear();
            if self.inline.is_some() {
                s.icon(1, z(16), z(15), z(30));
            } else if self.translating {
                self.plugin
                    .and_then(|i| self.catalog.entries.get(i))
                    .map_or(tools::TRANSLATE_ICON, |p| p.icon)
                    .paint(&s, z(16), z(15), z(30));
            } else if self.managing {
                s.icon(106, z(16), z(15), z(30));
            } else {
                let logo = rect(z(10), z(9), z(42), z(42));
                self.controls.add(logo, Action::About);
                if self.controls.hover == Action::About {
                    s.rounded(logo, z(10), MINT);
                }
                s.icon(1, z(16), z(15), z(30));
            }
            if !self.managing && !self.translating && self.query.is_empty() {
                self.layout_button(&s);
            }
            if self.voice_available() || self.listening() {
                self.mic(&s);
            }
            languages::globe(&s, &mut self.controls, w - z(76), z(15), dpi);
            s.close_button(&mut self.controls, rect(w - z(41), z(15), z(30), z(30)));
            if managing {
                self.tabs(&s, z(60));
                s.fill(rect(pad, z(60), w - 2 * pad, 1), HAIRLINE);
            } else if content > 0 {
                s.fill(rect(pad, header, w - 2 * pad, 1), HAIRLINE);
            }
        }
        if grid {
            self.draw_grid(&s, header, foot);
        }
        if voice_panel {
            self.draw_meter(&s);
        } else if let Some(task) = &self.inline
            && has_progress
        {
            let progress = task.progress.as_str();
            let area = rect(pad, header + z(8), w - 2 * pad, z(28));
            s.rounded(area, z(8), MINT);
            s.text(
                progress,
                rect(pad + z(10), area.top, w - 2 * pad - z(20), z(28)),
                z(13),
                true,
                TEAL,
                DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
            );
        }
        let controls = &mut self.controls;
        if self.translating {
            if content > 0 {
                self.viewport = content - z(29) - strip;
                self.max_scroll = self.paragraph.paint(
                    &s,
                    rect(pad, header + z(14) + strip, w - 2 * pad, self.viewport),
                    &mut self.scroll,
                );
            }
        } else if !grid {
            if self.search.results.is_empty() {
                s.label(
                    if self.query.is_empty() && self.filter == Filter::Imported {
                        t("还没有导入插件，去插件库挑一个吧")
                    } else {
                        t("没有匹配的插件，试试其他关键词或分类")
                    },
                    rect(pad, header, w - 2 * pad, content),
                    z(14),
                    MUTED,
                    false,
                );
            }
            for (i, &action) in self
                .search
                .results
                .iter()
                .enumerate()
                .skip(self.search.first)
                .take(visible)
            {
                let selected = i == self.search.selected;
                if previous.is_some_and(|old| !selected && i != old) {
                    continue;
                }
                let subtitle;
                let (name, info, icon) = match action {
                    Action::Plugin(index) => {
                        let p = self.catalog.entries.get(index)?;
                        let info = if self.managing {
                            subtitle = if p.system() {
                                format!("{}  ·  {}", t("系统插件"), p.summary())
                            } else {
                                format!("v{}  ·  {}", p.version, p.permission())
                            };
                            subtitle.as_str()
                        } else if matches!(p.kind, Kind::LanTransfer) {
                            t("打开传文件小窗，手机扫码互传")
                        } else if matches!(p.kind, Kind::Model(_)) {
                            subtitle = format!("{}  ·  {}", t("在线模型"), p.summary());
                            subtitle.as_str()
                        } else {
                            p.summary()
                        };
                        (p.display_name(), info, p.icon)
                    }
                    Action::Assistant => (
                        if crate::assistant::management(&self.query) {
                            t("轻划助手")
                        } else {
                            t("执行任务")
                        },
                        t("自动选择工具"),
                        tools::Icon::Plugin(109),
                    ),
                    Action::About => (
                        t("关于轻划"),
                        t("官网、插件库、源代码与联系方式"),
                        tools::Icon::Plugin(1),
                    ),
                    Action::Languages => (
                        t("语言与阅读"),
                        t("界面语言、翻译目标、识别语言和字号"),
                        tools::Icon::Sliders,
                    ),
                    Action::Manage => (
                        t("插件管理"),
                        t("查看系统插件，导入或管理自己的插件"),
                        tools::Icon::Plugin(106),
                    ),
                    Action::Library => (
                        t("插件商店"),
                        t("搜索、安装和更新插件"),
                        tools::Icon::Plugin(106),
                    ),
                    Action::Install => (
                        t("导入插件"),
                        t("选择一个或多个 .snapling 文件"),
                        tools::Icon::Plugin(106),
                    ),
                    Action::Tool(id) => {
                        let t = registry.get(id)?;
                        match t.hint(&self.query) {
                            Some(hint) => {
                                (locale::t(hint.name), locale::t(hint.description), t.icon)
                            }
                            None => (locale::t(t.name), locale::t(t.description), t.icon),
                        }
                    }
                    Action::Wake => (
                        t("唤醒与快捷键"),
                        t("调整中键行为、查看或修改快捷键"),
                        tools::Icon::Keyboard,
                    ),
                    Action::Settings => (
                        t("模型设置"),
                        t("选择服务商、模型和截图识别方式"),
                        tools::Icon::Sliders,
                    ),
                    Action::TranslateText => {
                        subtitle = engine::label(&self.query);
                        (t("翻译这段文字"), subtitle.as_str(), tools::TRANSLATE_ICON)
                    }
                    _ => continue,
                };
                let y = header + z(8) + (i - self.search.first) as i32 * row;
                let bounds = rect(z(9), y, w - z(18), row - z(2));
                if previous.is_some() {
                    s.fill(rect(z(7), y, w - 2 * z(7), row), WHITE);
                } else {
                    let mut hit = bounds;
                    if self.managing {
                        hit.right = w - z(130);
                    }
                    controls.add(hit, action);
                }
                if selected || controls.hover == action {
                    s.rounded(bounds, z(8), if selected { color(0xe5f6f2) } else { SOFT });
                }
                icon.paint(&s, z(20), y + z(8), z(32));
                let text_x = z(65);
                // The literal action is always available, even if a tool has
                // the same name. Teach the shortcut only when it disambiguates.
                let literal_hint = !selected && action == Action::TranslateText && w >= z(315);
                let text_w = w
                    - text_x
                    - z(if self.managing {
                        132
                    } else if literal_hint {
                        112
                    } else {
                        66
                    });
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
                if self.managing {
                    if let Action::Plugin(index) = action {
                        let p = &self.catalog.entries[index];
                        let pin = rect(
                            w - z(if p.system() { 89 } else { 128 }),
                            y + z(9),
                            z(72),
                            z(30),
                        );
                        let a = Action::Pin(index);
                        let over = controls.hover == a;
                        if previous.is_none() {
                            controls.add(pin, a);
                        }
                        s.rounded(
                            pin,
                            z(7),
                            if over {
                                TEAL
                            } else if p.pinned {
                                MINT
                            } else {
                                SOFT
                            },
                        );
                        s.label(
                            if p.pinned {
                                if over {
                                    t("移出首页")
                                } else {
                                    t("已在首页")
                                }
                            } else {
                                t("加到首页")
                            },
                            pin,
                            z(12),
                            if over { WHITE } else { TEAL },
                            true,
                        );
                        if !p.system() {
                            let r = rect(w - z(51), y + z(9), z(34), z(30));
                            let a = Action::More(index);
                            if previous.is_none() {
                                controls.add(r, a);
                            }
                            let over = controls.hover == a;
                            if over {
                                s.rounded(r, z(7), MINT);
                            }
                            let d = z(3);
                            for offset in [27, 34, 41] {
                                s.rounded(
                                    rect(w - z(offset) - d / 2, y + z(24) - d / 2, d, d),
                                    d / 2 + 1,
                                    if over { TEAL } else { MUTED },
                                );
                            }
                        }
                    } else {
                        s.label(
                            t("系统核心"),
                            rect(w - z(89), y + z(9), z(72), z(30)),
                            z(12),
                            MUTED,
                            false,
                        );
                    }
                } else if selected {
                    let a = w - z(39);
                    let b = y + z(26);
                    s.rounded(rect(a - z(8), b - z(13), z(29), z(22)), z(6), WHITE);
                    s.stroke(&[(a + z(12), b - z(8)), (a + z(12), b), (a, b)], z(2), TEAL);
                    s.stroke(
                        &[(a + z(4), b - z(4)), (a, b), (a + z(4), b + z(4))],
                        z(2),
                        TEAL,
                    );
                } else if literal_hint {
                    let key = rect(w - z(103), y + z(13), z(80), z(22));
                    s.rounded(key, z(6), color(0xeff4f5));
                    s.label("Ctrl + Enter", key, z(12), MUTED, false);
                }
            }
            if previous.is_some() {
                return Some(s);
            }
            let n = self.search.results.len() as i32;
            if !managing && n > self.page as i32 {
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
        if managing {
            self.footer(&s, foot);
        } else if let Some(task) = &self.inline {
            let (back, label, action) = inline::footer(self.busy, self.valid, self.copied, task);
            controls.button(&s, btn(z(8), 82), Action::Back, back, z(13));
            if !task.details.is_empty() && w >= z(340) {
                controls.button(
                    &s,
                    btn(z(96), 104),
                    Action::ReviewDetails,
                    t(if task.expanded {
                        "返回摘要"
                    } else if !task.progress.is_empty() {
                        "步骤详情"
                    } else {
                        "发送详情"
                    }),
                    z(12),
                );
            }
            if task.reusable && w >= z(404) {
                controls.button(&s, btn(z(92), 84), Action::UseResult, t("接着用"), z(13));
            }
            if self.valid
                && task.progress.is_empty()
                && !task.tool.is_empty()
                && w >= z(if task.reusable { 478 } else { 410 })
            {
                s.text(
                    &task.tool,
                    if task.reusable {
                        btn(z(180), w * 96 / dpi - 414)
                    } else {
                        btn(z(94), w * 96 / dpi - 328)
                    },
                    z(12),
                    false,
                    MUTED,
                    DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
                );
            }
            if !label.is_empty() {
                controls.button(&s, btn(w - z(130), 120), action, &label, z(13));
            }
            if self.valid && w >= z(370) {
                reading::zoom_controls(&s, controls, w - z(228), foot + z(6), dpi);
            }
        } else if self.translating {
            let plugin = self.plugin.and_then(|i| self.catalog.entries.get(i));
            controls.button(
                &s,
                btn(z(8), 74),
                Action::Back,
                if self.managing {
                    t("返回插件")
                } else {
                    t("返回工具")
                },
                z(13),
            );
            if let Some(p) = plugin {
                let online = matches!(p.kind, Kind::Model(_));
                let caption = if online {
                    format!("{}  ·  {}", p.display_name(), t("在线模型"))
                } else {
                    if self.valid && matches!(p.kind, Kind::Notes) {
                        format!("{}  ·  {}", p.display_name(), t("已保存在本机"))
                    } else {
                        format!("{}  ·  {}", p.display_name(), t("本机"))
                    }
                };
                s.text(
                    &caption,
                    rect(
                        z(94),
                        foot + z(6),
                        w - z(if online { 278 } else { 201 }),
                        z(30),
                    ),
                    z(12),
                    false,
                    MUTED,
                    DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
                );
                if online {
                    controls.button(
                        &s,
                        btn(w - z(177), 70),
                        Action::Settings,
                        t("模型设置"),
                        z(13),
                    );
                }
            } else {
                controls.button(&s, btn(z(85), 70), Action::Settings, t("模型设置"), z(13));
            }
            if self.valid && plugin.is_none() && w >= z(360) {
                reading::zoom_controls(&s, controls, w - z(194), foot + z(6), dpi);
            } else if plugin.is_none() && w >= z(327) {
                controls.button(&s, btn(z(160), 48), Action::Exit, t("退出"), z(13));
            }
            controls.button(
                &s,
                btn(w - z(98), 85),
                Action::Submit,
                if self.busy {
                    if plugin.is_some() {
                        t("处理中…")
                    } else {
                        t("翻译中…")
                    }
                } else if self.copied {
                    t("已复制")
                } else if self.valid {
                    if plugin.is_some() {
                        t("复制结果")
                    } else {
                        t("复制译文")
                    }
                } else if let Some(p) = plugin {
                    match p.kind {
                        Kind::Notes => t("保存"),
                        Kind::Calculator => t("计算"),
                        Kind::Units => t("换算"),
                        Kind::Model(_) => t("确认运行"),
                        _ => t("运行"),
                    }
                } else {
                    t("翻译")
                },
                z(13),
            );
        } else {
            let assistant = w >= z(440) && crate::assistant::enabled() && !store::packaged();
            if assistant && self.query.is_empty() && !menu_preview() {
                controls.button(&s, btn(w - z(322), 63), Action::Assistant, t("助手"), z(13));
            }
            if self.query.is_empty() && w >= z(304) && !menu_preview() {
                let label = (w - z(if assistant {
                    378
                } else if w >= z(365) {
                    310
                } else {
                    244
                }))
                .clamp(z(52), z(90));
                let toggle = rect(z(9), foot + z(6), label + z(43), z(30));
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
                    t("开机自启"),
                    rect(z(52), toggle.top, label, toggle.bottom - toggle.top),
                    z(12),
                    false,
                    if on { TEAL } else { MUTED },
                    DT_SINGLELINE | DT_VCENTER,
                );
            } else if assistant {
                let hint = format!("{}   Ctrl+Shift+↵", t("助手"));
                controls.button(&s, btn(z(9), 156), Action::Assistant, &hint, z(12));
            } else if !self.query.is_empty() && w >= z(449) {
                s.text(
                    t("上下键选择    回车确认"),
                    btn(pad, 170),
                    z(12),
                    false,
                    MUTED,
                    DT_SINGLELINE | DT_VCENTER,
                );
            }
            if w >= z(365) && !self.search.results.contains(&Action::Manage) {
                controls.button(&s, btn(w - z(255), 61), Action::Manage, t("插件"), z(13));
            }
            if !menu_preview() && w >= z(200) && !self.search.results.contains(&Action::Wake) {
                controls.button(&s, btn(w - z(189), 48), Action::Wake, t("唤醒"), z(13));
            }
            if !self.search.results.contains(&Action::Settings) {
                controls.button(
                    &s,
                    btn(w - z(137), 72),
                    Action::Settings,
                    t("模型设置"),
                    z(13),
                );
            }
            s.fill(rect(w - z(61), foot + z(14), 1, z(14)), color(0xd5dfe2));
            controls.button(&s, btn(w - z(57), 48), Action::Exit, t("退出"), z(13));
        }
        Some(s)
    }

    unsafe fn fit_edit(&self) {
        let z = |n: i32| (n * self.dpi + 48) / 96;
        let mut current = RECT::default();
        GetClientRect(self.edit, &mut current);
        let width = (self.width
            - z(if self.managing
                || (self.translating && !self.listening())
                || !self.query.is_empty()
            {
                139
            } else {
                174
            } + if self.voice_available() || self.listening() {
                35
            } else {
                0
            }))
        .max(1);
        if current.right != width || current.bottom != z(26) {
            SetWindowPos(
                self.edit,
                null_mut(),
                z(57),
                z(18),
                width,
                z(26),
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
    pub unsafe fn paint(&mut self) {
        if !self.visible {
            return;
        }
        self.fit_edit();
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

impl Bar {
    pub(super) fn previous(&self) -> HWND {
        self.previous
    }
}
pub(super) const HANDOFF: u32 = WM_APP + 57;
static TOOL: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
fn handoff(id: String) {
    if let Ok(mut slot) = TOOL.lock()
        && slot.is_none()
    {
        *slot = Some(id);
        // SAFETY: no pointers cross the message boundary, including for a stale HWND.
        if unsafe { PostMessageW(HOST.load(Ordering::Acquire) as HWND, HANDOFF, 0, 0) } == 0 {
            *slot = None;
        }
    }
}
impl App {
    pub(super) unsafe fn handoff(&mut self) {
        let Some(id) = TOOL.lock().ok().and_then(|mut slot| slot.take()) else {
            return;
        };
        self.waiting_hub = false;
        if id.is_empty()
            || self.shot.is_some()
            || self.bar.visible
            || self.pending.is_some()
            || input::in_settings()
        {
            return;
        }
        self.receive_tool(&id)
    }
    unsafe fn receive_tool(&mut self, id: &str) {
        if id == "capture" {
            self.capture();
            return;
        }
        invalidate_catalog();
        self.bar.refresh_plugins();
        if let Some(i) = self.bar.catalog.find(id)
            && self.bar.catalog.entries[i].host_window()
        {
            self.run_plugin(i);
        }
    }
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
        self.open_settings(Action::Settings);
    }
    unsafe fn open_settings(&mut self, action: Action) {
        let state = self.bar.snapshot().or_else(|| {
            let card = self.card.as_ref()?;
            (card.failed && !card.source.is_empty()).then(|| Resume {
                anchor: Some(card.point),
                previous: GetForegroundWindow(),
                work: RECT::default(),
                top: None,
                translating: true,
                text: card.source.clone(),
                return_query: String::new(),
                position: tools::Position::default(),
                plugin: None,
                managing: false,
                filter: Filter::All,
                store_tab: None,
            })
        });
        if action == Action::Wake {
            self.wake_settings();
        } else {
            self.hide();
            if let Some(worker) = self.translator.get() {
                worker.reset_selection();
            }
            if action == Action::About {
                if about::show(self.host) {
                    return; // Leave the browser or mail client in the foreground.
                }
            } else {
                provider::settings(self.host);
            }
        }
        if !input::exit_pending()
            && let Some(saved) = state
        {
            self.bar.open_with(saved.anchor, Some(saved));
        }
    }
    pub unsafe fn enter_translation(&mut self) {
        self.bar.return_query = self.bar.read();
        let position = self.bar.search.position(tools::TOOLS);
        self.bar.mode(true, "", position);
    }
    unsafe fn translate_query(&mut self) {
        let text = self.bar.read();
        self.bar.return_query = text.clone();
        let position = self.bar.search.position(tools::TOOLS);
        self.bar.mode(true, &text, position);
        self.submit()
    }
    unsafe fn language_menu(&mut self) {
        let z = |v: i32| (v * self.bar.dpi + 48) / 96;
        let mut p = POINT {
            x: self.bar.width - z(48),
            y: z(48),
        };
        ClientToScreen(self.bar.hwnd, &mut p);
        let id = languages::menu(self.bar.hwnd, p);
        self.language_choice(id);
        SetFocus(self.bar.edit);
    }
    pub(super) unsafe fn language_choice(&mut self, id: i32) {
        if id == languages::CHECK_OCR {
            self.check_ocr();
        } else if languages::select(id) {
            PostMessageW(self.host, languages::REFRESH, 0, 0);
            if self.bar.visible && (100..=104).contains(&id) {
                self.bar.refresh_language();
            }
            self.bar.paint();
        }
    }
    pub unsafe fn bar_action(&mut self, action: Action) {
        if menu_preview() && matches!(action, Action::Wake | Action::Startup) {
            notice(match locale::ui().tag() {
                "zh-CN" => "请在正式版轻划中设置中键、快捷键和开机自启。",
                "ja-JP" => "起動方法とショートカットは通常版で設定してください。",
                "ko-KR" => "시작 설정과 단축키는 정식 버전에서 변경하세요.",
                _ => "Change activation shortcuts and startup in your installed copy of Snapling.",
            });
            return;
        }
        if matches!(
            action,
            Action::Tool(_)
                | Action::Plugin(_)
                | Action::TranslateText
                | Action::Settings
                | Action::Wake
                | Action::About
        ) {
            // A mouse hit can differ from the keyboard highlight. Restore the
            // invoked row, including a literal result below an exact match.
            self.bar.search.select(action, self.bar.page);
            self.bar.align_page();
        }
        match action {
            Action::Layout => self.bar.layout(),
            Action::Listing(i) => self.view_listing(i),
            Action::GetPlugin(i) => self.get_listing(i),
            Action::StoreTab(tab) => self.bar.store_tab(tab),
            Action::Reload => self.bar.reload(),
            Action::Manage => self.manage_plugins(),
            Action::Languages => self.language_menu(),
            Action::Zoom(delta) => {
                if languages::zoom(delta) {
                    self.bar.paint();
                }
            }
            Action::Page(forward) if self.bar.turn_page(forward) => self.bar.paint(),
            Action::Filter(f) => self.bar.filter(f),
            Action::Library => self.open_library(),
            Action::More(index) => self.plugin_menu(index),
            Action::Plugin(index) => self.run_plugin(index),
            Action::Pin(index) => self.change_plugin(Change::Pin(index)),
            Action::Remove(index) => self.change_plugin(Change::Remove(index)),
            Action::Install => self.import_plugin(),
            Action::Tool(index) => {
                if let Some(tool) = tools::TOOLS.get(index) {
                    match tool.command {
                        tools::Command::Translate => self.enter_translation(),
                        tools::Command::Capture => self.capture(),
                    }
                }
            }
            Action::Assistant => self.start_task(false),
            Action::Dictate if self.bar.retry_voice() => {
                self.bar.leave_task();
                self.start_task(true)
            }
            Action::Dictate if self.bar.inline.is_some() => self.advance_task(false),
            Action::Dictate => self.start_task(true),
            Action::UseResult => self.use_result(),
            Action::ReviewDetails => self.review_details(),
            Action::Approve => self.advance_task(true),
            Action::Back if self.bar.inline.is_some() => {
                self.bar.leave_task();
                self.bar.paint();
            }
            Action::TranslateText => self.translate_query(),
            Action::Submit => self.submit(),
            Action::Back if self.bar.shopping() => self.bar.leave_market(),
            Action::Back if !self.bar.translating && self.bar.managing => {
                self.bar.managing = false;
                self.bar.filter = Filter::All;
                self.bar.mode(false, "", tools::Position::default());
            }
            Action::Back => {
                self.cancel_current();
                let position = self.bar.search.position(tools::TOOLS);
                let query = std::mem::take(&mut self.bar.return_query);
                self.bar.mode(false, &query, position);
                SendMessageW(self.bar.edit, EM_SETSEL, 0, -1);
            }
            Action::Dismiss => self.dismiss_bar(),
            Action::Settings | Action::Wake | Action::About => self.open_settings(action),
            Action::Startup => match startup::toggle(self.host) {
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
        let task = self.bar.inline.is_some();
        let text = if task {
            // Inserting even a space invalidates a dictation's replacement
            // offsets and any outstanding approval for the previous input.
            let raw = self.bar.raw_input();
            if raw == self.bar.return_query {
                return;
            }
            raw.trim().to_owned()
        } else {
            let text = self.bar.read();
            if text == self.bar.query {
                return;
            }
            text
        };
        self.cancel_current();
        if task {
            self.bar.leave_task();
        }
        if self.bar.update_query(text) || task {
            self.bar.paint();
        }
    }
    pub unsafe fn context_plugin(&mut self, p: POINT) {
        if let Action::Listing(i) | Action::GetPlugin(i) = self.bar.controls.hit(p) {
            self.bar.search.select(Action::Listing(i), self.bar.page);
            self.listing_key(i, VK_APPS);
        } else if let Action::Plugin(i) | Action::Pin(i) | Action::More(i) =
            self.bar.controls.hit(p)
        {
            self.plugin_menu(i);
        }
    }
    pub unsafe fn bar_handles(&self, key: u16) -> bool {
        let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
        if matches!(
            key,
            VK_RETURN | VK_ESCAPE | VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT
        ) || (ctrl && matches!(key, VK_HOME | VK_END | VK_L))
        {
            return true;
        }
        if self.bar.grid() && matches!(key, VK_LEFT | VK_RIGHT | VK_APPS | VK_F1) {
            return true;
        }
        if self.bar.shopping() && key == VK_F5 {
            return true;
        }
        if key == VK_F2
            || (self.bar.valid
                && ctrl
                && matches!(
                    key,
                    VK_OEM_PLUS | VK_ADD | VK_OEM_MINUS | VK_SUBTRACT | VK_0 | VK_NUMPAD0
                ))
        {
            return true;
        }
        if ctrl && key == VK_J && self.bar.inline.as_ref().is_some_and(|task| task.reusable) {
            return true;
        }
        if ctrl && key == VK_M && (self.bar.voice_available() || self.bar.inline.is_some()) {
            return true;
        }
        if !self.bar.translating && ctrl && key == VK_I {
            return true;
        }
        (self.bar.managing || (self.bar.grid() && ctrl && matches!(key, VK_D | VK_DELETE | VK_S)))
            && !self.bar.translating
            && (matches!(key, VK_TAB | VK_F1 | VK_APPS)
                || (ctrl
                    && (matches!(key, VK_D | VK_DELETE | VK_1..=VK_4 | VK_S)
                        || (key == VK_V && files::has_files()))))
    }
    pub unsafe fn bar_key(&mut self, key: u16, repeated: bool) {
        // EN_CHANGE posts a notification. A quick Enter can reach us first.
        self.sync_query();
        let managing = self.bar.managing && !self.bar.translating;
        let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
        match key {
            VK_PRIOR | VK_NEXT => {
                if self.bar.turn_page(key == VK_NEXT) {
                    self.bar.paint()
                }
            }
            VK_END | VK_HOME if ctrl => {
                if self.bar.edge(key == VK_END) {
                    self.bar.paint()
                }
            }
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if self.bar.grid() => {
                let cols = self.bar.columns() as i32;
                let delta = match key {
                    VK_LEFT => -1,
                    VK_RIGHT => 1,
                    VK_DOWN => cols,
                    _ => -cols,
                };
                if self.bar.step(delta) {
                    self.bar.paint();
                }
            }
            VK_UP | VK_DOWN => {
                if self.bar.step(if key == VK_UP { -1 } else { 1 }) {
                    self.bar.paint();
                }
            }
            _ if repeated => (),
            VK_J if ctrl => self.use_result(),
            VK_M if ctrl => self.bar_action(Action::Dictate),
            VK_F5 if self.bar.shopping() => self.bar.reload(),
            VK_RETURN | VK_F1 | VK_D | VK_DELETE | VK_S | VK_APPS if self.bar.shopping() => {
                if let Action::Listing(i) = self.bar.search.current() {
                    self.listing_key(i, key);
                }
            }
            VK_TAB | VK_1..=VK_4 if self.bar.shopping() => {
                let index = if key == VK_TAB {
                    (self.bar.market.tab.unwrap_or_default()
                        + if GetKeyState(VK_SHIFT as i32) < 0 {
                            3
                        } else {
                            1
                        })
                        % 4
                } else {
                    (key - VK_1) as u8
                };
                self.bar.store_tab(index)
            }
            VK_F2 => self.language_menu(),
            VK_OEM_PLUS | VK_ADD => self.bar_action(Action::Zoom(1)),
            VK_OEM_MINUS | VK_SUBTRACT => self.bar_action(Action::Zoom(-1)),
            VK_0 | VK_NUMPAD0 => self.bar_action(Action::Zoom(0)),
            VK_L if ctrl => {
                SendMessageW(self.bar.edit, EM_SETSEL, 0, -1);
            }
            VK_I if ctrl && !self.bar.translating => self.import_plugin(),
            VK_V if ctrl && managing => self.import_selection(Some(files::paste(self.bar.hwnd))),
            VK_TAB | VK_1..=VK_4 if managing => {
                let filters = Filter::LIST;
                let current = filters
                    .iter()
                    .position(|t| *t == self.bar.filter)
                    .unwrap_or_default();
                let at = if key == VK_TAB {
                    (current
                        + if GetKeyState(VK_SHIFT as i32) < 0 {
                            3
                        } else {
                            1
                        })
                        % 4
                } else {
                    usize::from(key - VK_1)
                };
                self.bar.filter(filters[at]);
            }
            VK_F1 | VK_APPS | VK_S | VK_D | VK_DELETE if managing || self.bar.grid() => {
                if let Action::Plugin(i) = self.bar.search.current() {
                    match key {
                        VK_APPS => self.plugin_menu(i),
                        VK_D => self.change_plugin(Change::Pin(i)),
                        VK_DELETE if !self.bar.catalog.entries[i].system() => {
                            self.change_plugin(Change::Remove(i))
                        }
                        VK_F1 | VK_S => self.inspect_plugin(i, key == VK_S),
                        _ => {}
                    }
                }
            }
            VK_ESCAPE if managing && !self.bar.query.is_empty() => {
                self.bar.mode(false, "", tools::Position::default())
            }
            VK_ESCAPE if self.bar.translating || self.bar.managing => self.bar_action(Action::Back),
            VK_ESCAPE => self.dismiss_bar(),
            VK_RETURN if self.bar.voice_panel() => self.advance_task(false),
            VK_RETURN
                if ctrl
                    && self.bar.inline.is_some()
                    && !self.bar.query.is_empty()
                    && GetKeyState(VK_SHIFT as i32) >= 0 =>
            {
                self.translate_query()
            }
            VK_RETURN if self.bar.translating => self.submit(),
            VK_RETURN
                if ctrl
                    && !managing
                    && GetKeyState(VK_SHIFT as i32) < 0
                    && crate::assistant::enabled()
                    && !store::packaged() =>
            {
                self.bar_action(Action::Assistant)
            }
            VK_RETURN if ctrl && !managing && !self.bar.query.is_empty() => self.translate_query(),
            VK_RETURN => self.bar_action(self.bar.search.current()),
            _ => (),
        }
    }
    pub unsafe fn submit(&mut self) {
        self.sync_query();
        let b = &mut self.bar;
        if !b.visible {
            return;
        }
        if b.inline.is_some() && !b.valid {
            self.advance_task(false);
            return;
        }
        if b.busy {
            return;
        }
        if b.valid {
            b.copied = copy_text(self.host, &b.body);
            if !b.copied {
                notice(t("剪贴板被占用，请重试。"))
            }
            b.paint();
            return;
        }
        let src = b.read();
        if b.plugin.is_some() {
            self.submit_plugin(src);
            return;
        }
        if src.is_empty() {
            SetFocus(b.edit);
            return;
        }
        b.reset();
        b.busy = true;
        b.paint();
        self.cancel_current();
        let id = GEN.load(Ordering::Acquire);
        self.queue(Job {
            id,
            input: worker::Source::Text(src),
        });
    }
}

#[test]
fn paste_lines() {
    assert_eq!(single_line("  Hello\r\nworld!\n\n"), "Hello world!");
}

#[test]
fn dynamic_rows_and_scroll() {
    use tools::TOOLS;
    for dpi in [96, 120, 144, 168, 192, 216, 240, 264, 288] {
        let z = |v: i32| (v * dpi + 48) / 96;
        let mut bar = Bar {
            dpi,
            width: z(516),
            home: home::Home {
                list: true,
                ..Default::default()
            },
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
        for p in &mut bar.catalog.entries {
            p.pinned = true;
        }
        bar.catalog.search(&mut bar.search, "", false);
        let s = bar.draw(TOOLS).unwrap();
        assert_eq!(
            bar.controls.hit(POINT {
                x: z(36),
                y: s.h - z(21)
            }),
            Action::Startup
        );
        for (right, action) in [
            (215, Action::Manage),
            (165, Action::Wake),
            (100, Action::Settings),
            (32, Action::Exit),
        ] {
            assert_eq!(
                bar.controls.hit(POINT {
                    x: s.w - z(right),
                    y: s.h - z(21)
                }),
                action
            );
        }
        for row in 0..6 {
            assert_eq!(
                bar.controls.hit(POINT {
                    x: z(74),
                    y: z(92 + row * 50)
                }),
                if row < 2 {
                    Action::Tool(row as usize)
                } else {
                    Action::Plugin(row as usize - 2)
                }
            );
        }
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
        bar.draw(TOOLS).unwrap();
        assert_eq!(
            bar.controls.hit(POINT {
                x: z(90),
                y: z(342)
            }),
            Action::Plugin(4)
        );
        // A click on a different visible row must become the return target.
        let hit = bar.controls.hit(POINT {
            x: z(90),
            y: z(242),
        });
        assert!(bar.search.select(hit, bar.page));
        let saved = bar.search.position(TOOLS);
        bar.catalog.search(&mut bar.search, "", false);
        bar.search.restore(TOOLS, saved, bar.page);
        assert_eq!((bar.search.current(), bar.search.first), (hit, 1));
        bar.catalog
            .search(&mut bar.search, "some text to translate", false);
        bar.draw(TOOLS).unwrap();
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
fn back_restores_literal_even_after_editing_and_reopening_settings() {
    let mut b = Bar {
        page: 2,
        ..Default::default()
    };
    assert!(b.update_query("翻译".into()));
    b.step(-1);
    assert_eq!(b.search.current(), Action::TranslateText);
    assert_eq!(b.search.first, 1);
    b.return_query = b.query.clone();
    b.prepare_mode(true, "翻译", b.search.position(tools::TOOLS));
    b.update_query("a new sentence".into());
    // Modal restoration rebuilds the search behind the current translation.
    let saved = b.search.position(tools::TOOLS);
    b.search = tools::Search::default();
    b.prepare_mode(true, "a new sentence", saved);
    assert_eq!(b.query, "a new sentence");
    let original = std::mem::take(&mut b.return_query);
    b.prepare_mode(false, &original, b.search.position(tools::TOOLS));
    assert_eq!(b.query, "翻译");
    assert_eq!(
        (b.search.current(), b.search.first),
        (Action::TranslateText, 1)
    );
    assert!(b.update_query("截图".into()));
    assert_eq!((b.search.current(), b.search.first), (Action::Tool(1), 0));
}

#[test]
fn about_is_discoverable_without_adding_a_home_row() {
    let mut bar = Bar {
        page: 6,
        width: 516,
        dpi: 96,
        ..Default::default()
    };
    bar.prepare_mode(false, "", tools::Position::default());
    bar.draw(tools::TOOLS).unwrap();
    assert_eq!(bar.controls.hit(POINT { x: 30, y: 30 }), Action::About);
    assert!(!bar.search.results.contains(&Action::About));
    for alias in [
        "关于轻划",
        "About Snapling",
        "Snapling について",
        "Snapling 정보",
        "关于",
        "about",
    ] {
        bar.update_query(alias.into());
        assert_eq!(bar.search.current(), Action::About);
        assert_eq!(bar.search.results.last(), Some(&Action::TranslateText));
    }
    bar.update_query("a question about Snapling".into());
    assert!(!bar.search.results.contains(&Action::About));
    assert_eq!(bar.search.results.last(), Some(&Action::TranslateText));
    assert_eq!(
        bar.search.current(),
        if bar.voice_available() {
            Action::Assistant
        } else {
            Action::TranslateText
        }
    );
}

#[test]
fn find_settings_without_changing_the_empty_launcher_or_submitting_text() {
    let mut bar = Bar {
        page: 6,
        width: 516,
        dpi: 96,
        ..Default::default()
    };
    bar.update_query("设置".into());
    assert_eq!(
        bar.search.results,
        [Action::Wake, Action::Settings, Action::TranslateText]
    );
    bar.step(1);
    let saved = bar.search.position(tools::TOOLS);
    bar.prepare_mode(false, "设置", saved);
    assert_eq!(bar.search.current(), Action::Settings);
    let frame = bar.draw(tools::TOOLS).unwrap();
    assert_eq!(bar.controls.hit(POINT { x: 90, y: 90 }), Action::Wake);
    assert_eq!(bar.controls.hit(POINT { x: 90, y: 140 }), Action::Settings);
    frame.text(
        "设置",
        rect(60, 16, 300, 27),
        17,
        false,
        DARK,
        DT_SINGLELINE | DT_VCENTER,
    );
    save_png(
        "target/find-settings.png".as_ref(),
        frame.w,
        frame.h,
        frame.pixels(rect(0, 0, frame.w, frame.h)).unwrap(),
    )
    .unwrap();
    for (text, first) in [
        ("快捷键", Action::Wake),
        ("Model", Action::Settings),
        (
            "怎么设置模型",
            if bar.voice_available() {
                Action::Assistant
            } else {
                Action::TranslateText
            },
        ),
        ("", Action::Tool(0)),
    ] {
        bar.update_query(text.into());
        assert_eq!(bar.search.current(), first);
    }
    assert_eq!(bar.search.results.len(), tools::TOOLS.len() + 2);
}

#[test]
fn changing_an_alias_updates_the_visible_hint_and_hit_zones() {
    let mut b = Bar {
        page: 6,
        width: 440,
        dpi: 96,
        ..Default::default()
    };
    assert!(b.update_query("截图".into()));
    assert!(b.update_query("截图翻译".into()));
    assert!(!b.update_query("截屏翻译".into()));
    let s = b.draw(tools::TOOLS).unwrap();
    s.text(
        &b.query,
        rect(60, 16, 300, 27),
        17,
        false,
        DARK,
        DT_SINGLELINE | DT_VCENTER,
    );
    save_png(
        "target/launcher-capture.png".as_ref(),
        s.w,
        s.h,
        s.pixels(rect(0, 0, s.w, s.h)).unwrap(),
    )
    .unwrap();
    assert_eq!(b.controls.hit(POINT { x: 360, y: 92 }), Action::Tool(1));
    assert_eq!(
        b.controls.hit(POINT { x: 360, y: 142 }),
        Action::TranslateText
    );
    assert_eq!(
        b.controls.hit(POINT {
            x: 275,
            y: s.h - 21
        }),
        Action::Wake
    );
    assert!(b.update_query("截屏".into()));
}

#[test]
fn moving_highlight_matches_a_full_frame() {
    for dpi in [96, 120, 144, 192, 288] {
        let z = |v: i32| (v * dpi + 48) / 96;
        let mut bar = Bar {
            dpi,
            width: z(440),
            page: 3,
            ..Default::default()
        };
        bar.update_query("翻译".into());
        let frame = bar.draw(tools::TOOLS).unwrap();
        let area = rect(0, 0, frame.w, frame.h);
        FRAME.set(Some(frame));
        for delta in [1, 1, -1] {
            assert!(bar.step(delta));
            let updated = bar.draw(tools::TOOLS).unwrap();
            assert_eq!(
                bar.controls.hit(POINT {
                    x: z(75),
                    y: z(92 + 50 * bar.search.selected as i32)
                }),
                bar.search.current()
            );
            let full = bar.draw(tools::TOOLS).unwrap();
            let a = updated.pixels(area).unwrap();
            let b = full.pixels(area).unwrap();
            assert!(a == b, "partial redraw differs at {dpi} DPI");
            FRAME.set(Some(updated));
        }
        FRAME.set(None);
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
