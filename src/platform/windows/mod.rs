#![allow(unsafe_op_in_unsafe_fn)]
mod bar;
mod compat;
mod draw;
mod input;
mod ocr;
mod panel;
mod picture;
mod provider;
mod selection;
mod smooth;
mod startup;
mod worker;
use snapling::{engine, tools, tools::Action};

use draw::*;
use input::*;
use panel::*;
use std::{
    cell::{OnceCell, RefCell},
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{Receiver, Sender},
    },
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{Dialogs::*, WM_MOUSELEAVE},
        HiDpi::*,
        Input::KeyboardAndMouse::*,
        Shell::*,
        WindowsAndMessaging::*,
    },
};
use worker::{Completion, Job, Source};
const TRAY: u32 = WM_APP + 1;
const TRANSLATE: u32 = WM_APP + 2;
const READY: u32 = WM_APP + 3;
const HIDE: u32 = WM_APP + 4;
const SCROLL: u32 = WM_APP + 5;
const QUIT: u32 = WM_APP + 6;
const RESTORE: u32 = WM_APP + 7;
const SHOW_PANEL: u32 = WM_APP + 11;
static GEN: AtomicUsize = AtomicUsize::new(0);
static TASKBAR: AtomicUsize = AtomicUsize::new(0);
thread_local! {
    static FRAME:RefCell<Option<Surface>>=const{RefCell::new(None)};
}
fn cursor() -> POINT {
    unsafe {
        let mut p = POINT::default();
        GetCursorPos(&mut p);
        p
    }
}
fn notice(s: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(s).as_ptr(),
            wide("轻划").as_ptr(),
            MB_OK | MB_ICONINFORMATION | MB_TOPMOST,
        );
    }
}

unsafe extern "system" fn window(h: HWND, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            FRAME.with_borrow(|f| {
                if let Some(s) = f {
                    let r = ps.rcPaint;
                    BitBlt(
                        dc,
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        s.dc,
                        r.left,
                        r.top,
                        SRCCOPY,
                    );
                }
            });
            EndPaint(h, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_CTLCOLOREDIT => {
            SetBkColor(w as _, WHITE);
            SetTextColor(w as _, DARK);
            GetStockObject(WHITE_BRUSH) as _
        }
        WM_COMMAND if w >> 16 == EN_CHANGE as usize => {
            PostMessageW(h, bar::CHANGED, 0, 0);
            0
        }
        WM_ACTIVATE
            if w as u16 == WA_INACTIVE as u16 && h as usize == bar::BAR.load(Ordering::Relaxed) =>
        {
            PostMessageW(h, bar::BLUR, 0, 0);
            0
        }
        WM_SETCURSOR if w != h as usize => DefWindowProcW(h, m, w, l),
        WM_MOUSEACTIVATE if h as usize == POPUP.load(Ordering::Relaxed) => MA_NOACTIVATE as _,
        WM_SETCURSOR => {
            SetCursor(LoadCursorW(
                null_mut(),
                if SHOT.load(Ordering::Relaxed) {
                    IDC_CROSS
                } else {
                    IDC_ARROW
                },
            ));
            1
        }
        WM_CLOSE => {
            PostMessageW(HOST.load(Ordering::Relaxed) as _, HIDE, 0, 0);
            0
        }
        WM_ACTIVATEAPP if w == 0 && SHOT.load(Ordering::Relaxed) => {
            PostMessageW(HOST.load(Ordering::Relaxed) as _, HIDE, 0, 0);
            0
        }
        _ if m as usize == TASKBAR.load(Ordering::Relaxed) && m != 0 => {
            PostMessageW(h, RESTORE, 0, 0);
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
unsafe fn tray(h: HWND, op: u32, icon: HICON) -> bool {
    let mut n = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as _,
        hWnd: h,
        uID: 1,
        uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
        uCallbackMessage: TRAY,
        hIcon: icon,
        ..Default::default()
    };
    let tip = wide("轻划  ·  中键打开工具搜索，划词后中键翻译");
    n.szTip[..tip.len()].copy_from_slice(&tip);
    Shell_NotifyIconW(op, &n) != 0
}
unsafe fn menu(h: HWND, hot_t: bool, hot_s: bool, hot_b: bool, low_memory: bool) -> i32 {
    let m = CreatePopupMenu();
    AppendMenuW(
        m,
        MF_STRING,
        8,
        wide(if hot_b {
            "打开轻划\tAlt + Q"
        } else {
            "打开轻划（快捷键被占用）"
        })
        .as_ptr(),
    );
    let check = if ENABLED.load(Ordering::Relaxed) {
        MF_CHECKED
    } else {
        0
    };
    AppendMenuW(m, MF_STRING | check, 1, wide("启用鼠标中键").as_ptr());
    let extra = if TOOLBAR.load(Ordering::Relaxed) {
        MF_CHECKED
    } else {
        0
    };
    AppendMenuW(
        m,
        MF_STRING | extra | if check == 0 { MF_GRAYED } else { 0 },
        7,
        wide("未划词时中键打开工具搜索").as_ptr(),
    );
    AppendMenuW(
        m,
        MF_STRING | if startup::enabled() { MF_CHECKED } else { 0 },
        11,
        wide("开机自启").as_ptr(),
    );
    AppendMenuW(m, MF_STRING, 10, wide("模型与密钥…").as_ptr());
    AppendMenuW(
        m,
        MF_STRING | if low_memory { MF_CHECKED } else { 0 },
        9,
        wide("离线省内存模式（译完即释放）").as_ptr(),
    );
    AppendMenuW(
        m,
        MF_STRING,
        2,
        wide(if hot_t {
            "翻译选区\tCtrl + Alt + T"
        } else {
            "翻译选区（快捷键被占用）"
        })
        .as_ptr(),
    );
    AppendMenuW(m, MF_STRING, 3, wide("翻译剪贴板").as_ptr());
    AppendMenuW(
        m,
        MF_STRING,
        4,
        wide(if hot_s {
            "截图\tCtrl + Alt + S"
        } else {
            "截图（快捷键被占用）"
        })
        .as_ptr(),
    );
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    AppendMenuW(m, MF_STRING, 5, wide("使用说明").as_ptr());
    AppendMenuW(m, MF_STRING, 6, wide("退出轻划").as_ptr());
    let p = cursor();
    SetForegroundWindow(h);
    let ret = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, h, null());
    DestroyMenu(m);
    PostMessageW(h, WM_NULL, 0, 0);
    ret
}
unsafe fn choose_save() -> Option<std::path::PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let mut path = vec![0u16; 32768];
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let name = wide(&format!("截图-{ts}.png"));
    path[..name.len()].copy_from_slice(&name);
    let filter = wide("PNG 图片\0*.png\0");
    let ext = wide("png");
    let mut f = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as _,
        lpstrFile: path.as_mut_ptr(),
        nMaxFile: path.len() as _,
        lpstrFilter: filter.as_ptr(),
        lpstrDefExt: ext.as_ptr(),
        Flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    if GetSaveFileNameW(&mut f) == 0 {
        return None;
    }
    Some(std::ffi::OsString::from_wide(&path[..path.iter().position(|&v| v == 0)?]).into())
}
struct App {
    bar: bar::Bar,
    host: HWND,
    popup: HWND,
    overlay: HWND,
    card: Option<Card>,
    shot: Option<Shot>,
    translator: OnceCell<(Sender<Job>, Receiver<Completion>)>,
    low_memory: bool,
}
impl App {
    fn queue(&self, job: Job) {
        let (tx, _) = self
            .translator
            .get_or_init(|| worker::start(self.host as usize, self.low_memory));
        let _ = tx.send(job);
    }
    unsafe fn hide(&mut self) {
        self.bar.close();
        GEN.fetch_add(1, Ordering::AcqRel);
        KillTimer(self.host, 1);
        KillTimer(self.host, 2);
        if self.card.take().is_some() {
            UnregisterHotKey(self.host, 3);
            ShowWindow(self.popup, SW_HIDE);
        }
        if self.shot.take().is_some() {
            SHOT.store(false, Ordering::Relaxed);
            ReleaseCapture();
            ShowWindow(self.overlay, SW_HIDE);
        }
        FRAME.set(None);
    }
    unsafe fn paint(&mut self) {
        let mut damage = None;
        let (h, p, flags) = if let Some(card) = &mut self.card {
            let Some((s, p)) = card.render() else { return };
            FRAME.set(Some(s));
            (self.popup, p, SWP_NOACTIVATE)
        } else if let Some(shot) = &mut self.shot {
            FRAME.with_borrow(|f| {
                if let Some(s) = f {
                    damage = shot.render(s);
                }
            });
            (self.overlay, shot.origin, 0)
        } else {
            return;
        };
        let (w, ht) = FRAME.with_borrow(|f| f.as_ref().map(|s| (s.w, s.h)).unwrap_or_default());
        if h == self.popup || IsWindowVisible(h) == 0 {
            place(h, p, w, ht, flags);
        }
        if let Some(d) = damage {
            InvalidateRgn(h, d.0, 0);
        } else {
            InvalidateRect(h, null(), 0);
        }
        UpdateWindow(h);
    }
    unsafe fn translate(&mut self, given: Option<String>, owner: usize) {
        self.request(given, owner, false)
    }
    unsafe fn show_panel(&mut self, p: POINT) {
        self.hide();
        self.bar.open(Some(p));
    }
    unsafe fn request(&mut self, given: Option<String>, owner: usize, middle: bool) {
        self.hide();
        let p = cursor();
        let id = GEN.load(Ordering::Acquire);
        let mut c = Card::new(p);
        c.middle = middle;
        self.card = Some(c);
        RegisterHotKey(self.host, 3, MOD_NOREPEAT, VK_ESCAPE as _);
        if middle && (owner == 0 || GetForegroundWindow() as usize != owner) {
            self.show_panel(p);
            return;
        }
        self.queue(Job {
            id,
            input: given.map(Source::Text).unwrap_or(Source::Selection {
                x: p.x,
                y: p.y,
                owner,
            }),
        });
        SetTimer(self.host, 1, 110, None);
        SetTimer(self.host, 2, 35000, None);
    }
    unsafe fn respond(&mut self, Completion { reply: r, pixels }: Completion) {
        if r.id != GEN.load(Ordering::Acquire) {
            return;
        }
        KillTimer(self.host, 1);
        KillTimer(self.host, 2);
        if self.bar.visible {
            self.bar.busy = false;
            self.bar.valid = r.result.is_ok();
            self.bar.body = r.result.unwrap_or_else(|e| e);
            self.bar.paint();
            return;
        }
        let Some(c) = &mut self.card else { return };
        if c.middle && r.src.is_empty() {
            let point = c.point;
            self.show_panel(point);
            return;
        }
        c.controls.hover = Action::None;
        c.failed = r.result.is_err();
        c.title = if r.dict {
            "英汉词典"
        } else if engine::direction(&r.src) == "zh-en" {
            "中文 → 英语"
        } else {
            "英语 → 中文"
        }
        .into();
        c.source = r.src;
        c.paste = c.source.is_empty() && !c.screenshot;
        c.valid = r.result.is_ok();
        if c.screenshot {
            c.title = format!("截图翻译  ·  {}", c.title);
            if let Some(pixels) = pixels
                && let Some(view) = &mut c.preview
            {
                view.translated = Some(pixels);
            } else {
                c.preview = None;
                if c.valid {
                    c.title = "截图翻译  ·  无法精确排版，显示文字".into();
                }
            }
        }
        c.body = r.result.unwrap_or_else(|err| {
            c.title = if c.screenshot {
                "截图翻译"
            } else {
                "轻划翻译"
            }
            .into();
            err
        });
        self.paint();
    }
    unsafe fn capture(&mut self) {
        self.hide();
        DwmFlush();
        let Some(shot) = Shot::capture() else {
            notice("无法截取当前桌面。");
            return;
        };
        let Some(frame) = Surface::new(shot.original.w, shot.original.h, None) else {
            notice("无法分配截图画布。");
            return;
        };
        FRAME.set(Some(frame));
        self.shot = Some(shot);
        SHOT.store(true, Ordering::Relaxed);
        self.paint();
        SetForegroundWindow(self.overlay);
        SetFocus(self.overlay);
    }
    unsafe fn translate_crop(&mut self, crop: ocr::Crop, origin: POINT) {
        let crop = std::sync::Arc::new(crop);
        self.hide();
        let choice = snapling::provider::Choice::read(&provider::config());
        let input = match choice {
            Some(c) if c.ocr == snapling::provider::OcrMode::Vision => {
                if !c.supports_image(std::env::current_exe().unwrap().parent().unwrap()) {
                    notice("该模型不支持图片。请在模型设置中选择本机识别。");
                    return;
                }
                let message = format!(
                    "将这次框选的图片发给 {} 的 {} 识别并翻译？\n\n图片可能包含隐私信息，并可能产生费用。",
                    c.provider, c.model
                );
                if MessageBoxW(
                    self.host,
                    wide(&message).as_ptr(),
                    wide("轻划 · 发送本次截图").as_ptr(),
                    MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION | MB_TOPMOST,
                ) != IDYES
                {
                    return;
                }
                Source::ConfirmedImage(crop.clone(), c)
            }
            local => Source::Screenshot(crop.clone(), local),
        };
        let mut card = Card::new(cursor());
        card.screenshot = true;
        card.preview = Some(picture::Preview::new(crop, origin));
        card.title = "截图翻译".into();
        card.body = "正在识别并翻译选区文字…".into();
        self.card = Some(card);
        RegisterHotKey(self.host, 3, MOD_NOREPEAT, VK_ESCAPE as _);
        self.paint();
        self.queue(Job {
            id: GEN.load(Ordering::Acquire),
            input,
        });
        SetTimer(self.host, 2, 35000, None);
    }
    unsafe fn finish(&mut self, action: ShotAction) {
        if action == ShotAction::Cancel {
            self.hide();
            return;
        }
        let Some(sh) = self.shot.as_ref() else { return };
        let r = sh.area;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w < 2 || h < 2 {
            return;
        }
        if sh.dragging {
            return;
        }
        if action == ShotAction::Translate
            && let Err(e) = ocr::Crop::check(w, h)
        {
            self.hide();
            notice(e);
            return;
        }
        let Some(pixels) = sh.original.pixels(r) else {
            self.hide();
            notice("未能提取选区。");
            return;
        };
        if action == ShotAction::Translate {
            self.translate_crop(
                ocr::Crop {
                    width: w,
                    height: h,
                    pixels,
                },
                POINT {
                    x: sh.origin.x + r.left,
                    y: sh.origin.y + r.top,
                },
            );
            return;
        }
        if action == ShotAction::Copy {
            if copy_pixels(self.host, w, h, &pixels) {
                self.hide()
            } else {
                notice("剪贴板被占用，请重试。")
            }
            return;
        }
        self.hide();
        if let Some(path) = choose_save()
            && save_png(&path, w, h, pixels).is_err()
        {
            notice("保存失败，请检查文件夹权限。")
        }
    }
    unsafe fn click(&mut self, h: HWND, m: u32, p: POINT) {
        if h == self.popup {
            if m == WM_MOUSEMOVE {
                if let Some(c) = &mut self.card {
                    let hit = c.controls.hit(p);
                    if c.controls.track(h, hit) {
                        self.paint();
                    }
                    if hit != Action::None {
                        SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                    }
                }
                return;
            }
            if m == WM_LBUTTONUP {
                return;
            }
            if let Some(c) = &mut self.card {
                match c.controls.hit(p) {
                    Action::Dismiss => self.hide(),
                    Action::Capture => self.capture(),
                    Action::Input => {
                        let point = c.point;
                        self.show_panel(point)
                    }
                    Action::Settings => self.settings(),
                    Action::Paste => {
                        self.translate(Some(clip_read(self.host).unwrap_or_default()), 0)
                    }
                    Action::Compare => {
                        if let Some(preview) = &mut c.preview {
                            preview.compare = !preview.compare;
                        }
                        self.paint();
                    }
                    Action::CopyImage | Action::SaveImage => {
                        if let Some(preview) = &mut c.preview
                            && let Some(bytes) = &mut preview.translated
                        {
                            let (w, height) = (preview.crop.width, preview.crop.height);
                            if c.controls.hit(p) == Action::CopyImage {
                                if copy_pixels(self.host, w, height, bytes) {
                                    self.hide()
                                } else {
                                    notice("剪贴板被占用，请重试。")
                                }
                            } else {
                                let pixels = std::mem::take(bytes);
                                self.hide();
                                if let Some(path) = choose_save()
                                    && save_png(&path, w, height, pixels).is_err()
                                {
                                    notice("保存失败，请检查文件夹权限。")
                                }
                            }
                        }
                    }
                    Action::CopySource => {
                        c.source_copied = copy_text(self.host, &c.source);
                        if !c.source_copied {
                            notice("剪贴板被占用，请重试。")
                        }
                        self.paint();
                    }
                    Action::Retry => {
                        let text = c.source.clone();
                        self.translate(Some(text), 0)
                    }
                    a if c.valid && (a == Action::Copy || m == WM_LBUTTONDBLCLK) => {
                        c.copied = copy_text(self.host, &c.body);
                        if !c.copied {
                            notice("剪贴板被占用，请重试。")
                        }
                        self.paint()
                    }
                    _ => (),
                }
            }
            return;
        }
        if h != self.overlay {
            return;
        }
        let Some(sh) = &mut self.shot else { return };
        match m {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                if let Some(action) = sh.hit(p) {
                    self.finish(action);
                    return;
                }
                if contains(sh.area, p) && sh.anchor.is_some() {
                    if m == WM_LBUTTONDBLCLK {
                        self.finish(ShotAction::Copy)
                    }
                    return;
                }
                sh.target(cursor());
                sh.anchor = Some(p);
                sh.dragging = true;
                sh.update(p);
                SetCapture(h);
            }
            WM_MOUSEMOVE if !sh.dragging && sh.hit(p).is_some() => {
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                return;
            }
            WM_MOUSEMOVE | WM_LBUTTONUP if sh.dragging => {
                sh.update(p);
                if m == WM_LBUTTONUP {
                    sh.dragging = false;
                    ReleaseCapture();
                    sh.target(cursor())
                }
            }
            _ => return,
        }
        self.paint();
    }
}

unsafe fn run() {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let class = wide("Snapling.Light.1");
    let title = wide("轻划");
    let previous = FindWindowW(class.as_ptr(), title.as_ptr());
    if !previous.is_null() {
        if std::env::args().any(|s| s == "--exit") {
            PostMessageW(previous, QUIT, 0, 0);
        } else if !std::env::args().any(|s| s == "--background") {
            let mut pid = 0;
            GetWindowThreadProcessId(previous, &mut pid);
            AllowSetForegroundWindow(pid);
            PostMessageW(previous, bar::OPEN, 0, 0);
        }
        return;
    }
    if std::env::args().any(|s| s == "--exit") {
        return;
    }
    let inst = GetModuleHandleW(null());
    let icon = LoadImageW(
        inst,
        1 as _,
        IMAGE_ICON,
        GetSystemMetrics(SM_CXSMICON),
        GetSystemMetrics(SM_CYSMICON),
        LR_DEFAULTCOLOR,
    );
    let icon = if icon.is_null() {
        LoadIconW(null_mut(), IDI_APPLICATION)
    } else {
        icon
    };
    let wc = WNDCLASSW {
        style: CS_DBLCLKS,
        lpfnWndProc: Some(window),
        hInstance: inst,
        hIcon: icon,
        lpszClassName: class.as_ptr(),
        ..Default::default()
    };
    RegisterClassW(&wc);
    let create = |style, name| {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | style,
            class.as_ptr(),
            name,
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            inst,
            null(),
        )
    };
    let host = create(0, title.as_ptr());
    let popup = create(WS_EX_TOPMOST | WS_EX_NOACTIVATE, wide("划词翻译").as_ptr());
    let overlay = create(WS_EX_TOPMOST, wide("框选截图").as_ptr());
    let launch = create(WS_EX_TOPMOST, wide("轻划输入栏").as_ptr());
    SetWindowLongPtrW(launch, GWL_STYLE, (WS_POPUP | WS_CLIPCHILDREN) as _);
    let Some(bar) = bar::Bar::create(launch) else {
        notice("创建输入栏失败。");
        return;
    };
    let edit = bar.edit;
    if host.is_null() || popup.is_null() || overlay.is_null() {
        notice("创建窗口失败。");
        return;
    }
    let attr = 2i32;
    DwmSetWindowAttribute(
        launch,
        DWMWA_WINDOW_CORNER_PREFERENCE as _,
        (&attr as *const i32).cast(),
        4,
    );
    DwmSetWindowAttribute(
        popup,
        DWMWA_WINDOW_CORNER_PREFERENCE as _,
        (&attr as *const i32).cast(),
        4,
    );
    let attr = 1i32;
    DwmSetWindowAttribute(
        overlay,
        DWMWA_WINDOW_CORNER_PREFERENCE as _,
        (&attr as *const i32).cast(),
        4,
    );
    HOST.store(host as usize, Ordering::Relaxed);
    POPUP.store(popup as usize, Ordering::Relaxed);
    TASKBAR.store(
        RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) as _,
        Ordering::Relaxed,
    );
    let hot_s = RegisterHotKey(host, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 83) != 0;
    let hot_t = RegisterHotKey(host, 2, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 84) != 0;
    let hot_b = RegisterHotKey(host, 4, MOD_ALT | MOD_NOREPEAT, 81) != 0;
    let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(input::hook), inst, 0);
    if hook.is_null() {
        ENABLED.store(false, Ordering::Relaxed);
    }
    let diag = std::env::args().any(|s| s == "--diagnose");
    let mut tray_ok = tray(host, NIM_ADD, icon);
    if diag {
        println!("bar={hot_b}");
        println!(
            "hook={} screenshot={} translate={} tray={} err={}",
            !hook.is_null(),
            hot_s,
            hot_t,
            tray_ok,
            GetLastError()
        );
        let key = NOTIFYICONIDENTIFIER {
            cbSize: size_of::<NOTIFYICONIDENTIFIER>() as _,
            hWnd: host,
            uID: 1,
            ..Default::default()
        };
        let mut r = RECT::default();
        let status = Shell_NotifyIconGetRect(&key, &mut r);
        println!(
            "tray rect status={status} bounds={},{},{},{}",
            r.left, r.top, r.right, r.bottom
        );
    }
    if !tray_ok {
        SetTimer(host, 4, 1500, None);
    }
    let mut retries = 0;
    let mut app = App {
        bar,
        host,
        popup,
        overlay,
        card: None,
        shot: None,
        translator: OnceCell::new(),
        low_memory: false,
    };
    if !diag && !std::env::args().any(|v| v == "--background") {
        app.open_bar();
    }
    if diag && std::env::args().any(|s| s == "--sample") {
        app.translate(
            Some("Select text and click the middle mouse button.".into()),
            0,
        );
    }
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        let (m, h, w, l) = (msg.message, msg.hwnd, msg.wParam, msg.lParam);
        if diag && matches!(m, SHOW_PANEL | TRANSLATE | bar::BLUR | HIDE | WM_HOTKEY) {
            println!(
                "input message={m} visible={} foreground={}",
                app.bar.visible,
                GetForegroundWindow() == launch
            );
        }
        match m {
            QUIT => break,
            bar::OPEN => app.open_bar(),
            bar::BLUR if app.bar.visible && (w == 1 || GetForegroundWindow() != launch) => {
                app.hide()
            }
            bar::CHANGED if app.bar.visible => app.sync_query(),
            WM_HOTKEY if w == 4 => {
                if app.bar.visible {
                    app.dismiss_bar()
                } else {
                    app.open_bar()
                }
            }
            WM_KEYDOWN
                if app.bar.visible
                    && (h == edit || h == launch)
                    && matches!(w as u16, VK_RETURN | VK_ESCAPE | VK_UP | VK_DOWN)
                    && !bar::composing(edit) =>
            {
                app.bar_key(w as u16, l & (1 << 30) != 0)
            }
            WM_MOUSEWHEEL if app.bar.visible && (h == launch || h == edit) => {
                if app.bar.wheel(w as u32 as i32 >> 16) {
                    app.bar.paint();
                }
            }
            WM_MOUSELEAVE if h == launch && app.bar.visible => {
                if app.bar.controls.track(h, Action::None) {
                    app.bar.paint();
                }
            }
            WM_MOUSELEAVE if h == popup => {
                if app
                    .card
                    .as_mut()
                    .is_some_and(|c| c.controls.track(h, Action::None))
                {
                    app.paint();
                }
            }
            WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONDBLCLK if h == launch && app.bar.visible => {
                let p = POINT {
                    x: l as i16 as i32,
                    y: (l >> 16) as i16 as i32,
                };
                let hit = app.bar.controls.hit(p);
                if m == WM_MOUSEMOVE {
                    if app.bar.controls.track(h, hit) {
                        app.bar.paint();
                    }
                    if hit != Action::None {
                        SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                    }
                } else if m == WM_LBUTTONDBLCLK && app.bar.valid && hit == Action::None {
                    app.submit()
                } else if m == WM_LBUTTONDOWN {
                    app.bar_action(hit)
                }
            }
            RESTORE if h == host => {
                tray_ok = tray(host, NIM_ADD, icon);
                if !tray_ok {
                    retries = 0;
                    SetTimer(host, 4, 1500, None);
                }
            }
            WM_TIMER if h == host && w == 4 => {
                retries += 1;
                tray_ok = tray(host, NIM_ADD, icon) || tray(host, NIM_MODIFY, icon);
                if diag {
                    println!("tray retry {retries} = {tray_ok} err={}", GetLastError());
                }
                if tray_ok || retries >= 4 {
                    KillTimer(host, 4);
                }
            }
            TRAY if l as u32 == WM_LBUTTONUP => app.open_bar(),
            WM_RBUTTONUP if h == launch => {
                PostMessageW(host, TRAY, 0, WM_RBUTTONUP as _);
            }
            TRAY if l as u32 == WM_RBUTTONUP => {
                let fg = GetForegroundWindow();
                app.hide();
                let cmd = menu(host, hot_t, hot_s, hot_b, app.low_memory);
                if !fg.is_null() && fg != popup && fg != overlay && fg != launch {
                    SetForegroundWindow(fg);
                }
                match cmd {
                    8 => app.open_bar(),
                    10 => app.settings(),
                    11 => {
                        if let Err(e) = startup::toggle() {
                            notice(e)
                        }
                    }
                    9 => {
                        app.low_memory = !app.low_memory;
                        // Disconnect the old worker so an idle model is released immediately.
                        app.translator.take();
                    }
                    1 if !hook.is_null() => {
                        ENABLED.fetch_xor(true, Ordering::Relaxed);
                    }
                    7 => {
                        TOOLBAR.fetch_xor(true, Ordering::Relaxed);
                    }
                    2 => app.translate(None, fg as usize),
                    3 => app.translate(Some(clip_read(host).unwrap_or_default()), 0),
                    4 => app.capture(),
                    5 => notice(
                        "轻划  ·  中英互译与截图\n\n点「模型设置」选择服务商和模型，填写密钥。在线翻译会发送原文。\n\nAlt + Q 打开工具搜索。上下键选择，回车打开。输入整句可直接翻译，Ctrl + Enter 强制翻译原文。\n拖选或双击选词后，在选区附近按滚轮翻译。\n也可按 Ctrl + Alt + T，双击译文复制，点外部关闭。\n若 uTools 也弹出，可将其超级面板触发键改为长按右键。\n\nCtrl + Alt + S 框选，T 翻译，回车或双击复制，S 保存，Esc 取消。\n默认在本机识别。在线翻译发送原文，视觉模型每次发送截图前都会询问。\n在工具搜索左下角或托盘菜单切换开机自启。\n未划词时按中键打开工具搜索，再按一次收起。\n按住 Alt 再按中键可跳过轻划。可在托盘菜单关闭中键面板。",
                    ),
                    6 => break,
                    _ => (),
                }
            }
            SHOW_PANEL if app.shot.is_none() => {
                let p = POINT {
                    x: w as i32,
                    y: l as i32,
                };
                if app.bar.visible
                    && app
                        .bar
                        .anchor
                        .is_some_and(|a| a.x.abs_diff(p.x) < 12 && a.y.abs_diff(p.y) < 12)
                {
                    app.dismiss_bar()
                } else {
                    app.show_panel(p)
                }
            }
            TRANSLATE if app.shot.is_none() && !app.bar.visible => {
                app.request(None, l as usize, true)
            }
            WM_HOTKEY if w == 2 => {
                if app.bar.visible {
                    app.bar_action(if app.bar.translating {
                        Action::Submit
                    } else {
                        Action::TranslateText
                    })
                } else if app.shot.is_none() {
                    app.translate(None, GetForegroundWindow() as usize)
                }
            }
            WM_HOTKEY if w == 1 => app.capture(),
            HIDE | WM_HOTKEY => app.hide(),
            WM_TIMER if h == host && w == 1 => {
                KillTimer(host, 1);
                if app.card.is_some() {
                    app.paint()
                }
            }
            WM_TIMER if h == host && w == 2 => {
                KillTimer(host, 2);
                if app.bar.visible && app.bar.busy {
                    GEN.fetch_add(1, Ordering::AcqRel);
                    app.bar.busy = false;
                    app.bar.body = "翻译超时，请按回车重试。".into();
                    app.bar.paint();
                }
                if let Some(c) = &mut app.card {
                    GEN.fetch_add(1, Ordering::AcqRel);
                    c.preview = None;
                    c.failed = !c.source.is_empty();
                    c.body = if c.screenshot {
                        "识别或翻译超时，请重新框选。"
                    } else {
                        "读取或翻译超时，请重新划选。"
                    }
                    .into();
                    app.paint();
                }
            }
            READY => {
                while let Some(r) = app.translator.get().and_then(|(_, rx)| rx.try_recv().ok()) {
                    if diag {
                        println!(
                            "ready selection={} dictionary={} translated={}",
                            !r.reply.src.is_empty(),
                            r.reply.dict,
                            r.reply.result.is_ok()
                        );
                    }
                    app.respond(r)
                }
            }
            SCROLL => {
                if let Some(c) = &mut app.card {
                    let delta = c.wheel.delta(w as u32 as i32 >> 16, c.scale / 2);
                    let next = (c.scroll + delta).clamp(0, c.max_scroll);
                    if next != c.scroll {
                        c.scroll = next;
                        app.paint();
                    }
                }
            }
            WM_KEYDOWN if h == overlay => match w as u16 {
                VK_ESCAPE => app.hide(),
                VK_RETURN | 67 => app.finish(ShotAction::Copy),
                83 => app.finish(ShotAction::Save),
                84 => app.finish(ShotAction::Translate),
                _ => (),
            },
            WM_RBUTTONDOWN if h == overlay || h == popup => app.hide(),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_LBUTTONUP | WM_MOUSEMOVE
                if h == overlay || h == popup =>
            {
                let p = POINT {
                    x: l as i16 as i32,
                    y: (l >> 16) as i16 as i32,
                };
                app.click(h, m, p)
            }
            _ => {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
    app.hide();
    tray(host, NIM_DELETE, icon);
    UnhookWindowsHookEx(hook);
    UnregisterHotKey(host, 1);
    UnregisterHotKey(host, 2);
    UnregisterHotKey(host, 4);
}
pub fn main() {
    unsafe { run() }
}
