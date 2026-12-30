#![allow(unsafe_op_in_unsafe_fn)]
mod about;
mod bar;
mod compat;
#[cfg(test)]
mod desktop_test;
mod draw;
mod files;
mod input;
mod inventory;
mod lan;
mod lan_files;
mod languages;
mod local;
mod ocr;
#[path = "../../windows_package.rs"]
mod package;
mod panel;
mod pick;
mod picture;
mod provider;
mod reading;
mod region;
mod selection;
mod sheet;
mod smooth;
mod startup;
mod store;
mod update;
mod wake;
mod worker;
use snapling::{engine, tools, tools::Action};

use draw::*;
use input::*;
use panel::*;
use snapling::locale::{self, t};
use std::{
    cell::{OnceCell, RefCell},
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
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
const CAPTURE_LOST: u32 = WM_APP + 13;
const FOREGROUND: u32 = WM_APP + 12;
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
            wide(t(s)).as_ptr(),
            wide(t("轻划")).as_ptr(),
            MB_OK | MB_ICONINFORMATION | MB_TOPMOST,
        );
    }
}

unsafe extern "system" fn window(h: HWND, m: u32, w: usize, l: isize) -> isize {
    match m {
        bar::REFRESH => {
            bar::invalidate_catalog();
            0
        }
        QUIT | TRAY | bar::OPEN | RESTORE
            if input::in_settings() && h as usize == HOST.load(Ordering::Relaxed) =>
        {
            input::modal_message(h, m, l);
            0
        }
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
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            SetBkColor(w as _, WHITE);
            SetTextColor(w as _, DARK);
            GetStockObject(WHITE_BRUSH) as _
        }
        WM_COMMAND if w >> 16 == EN_CHANGE as usize => {
            PostMessageW(h, bar::CHANGED, 0, l);
            0
        }
        WM_ACTIVATE
            if w as u16 == WA_INACTIVE as u16 && h as usize == bar::BAR.load(Ordering::Relaxed) =>
        {
            PostMessageW(h, bar::BLUR, 0, 0);
            0
        }
        WM_ACTIVATE if w as u16 == WA_INACTIVE as u16 && input::in_settings() => {
            PostMessageW(h, wake::LOST, 0, 0);
            DefWindowProcW(h, m, w, l)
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
        WM_CAPTURECHANGED if SHOT.load(Ordering::Relaxed) => {
            PostMessageW(HOST.load(Ordering::Relaxed) as _, CAPTURE_LOST, 0, 0);
            0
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
    let tip = wide(t("轻划  ·  中键打开工具搜索，划词后中键翻译"));
    n.szTip[..tip.len()].copy_from_slice(&tip);
    Shell_NotifyIconW(op, &n) != 0
}
unsafe fn menu(h: HWND, bindings: &wake::Bindings) -> i32 {
    let m = CreatePopupMenu();
    AppendMenuW(m, MF_STRING, 8, wide(&bindings.label(0)).as_ptr());
    let check = if ENABLED.load(Ordering::Relaxed) {
        MF_CHECKED
    } else {
        0
    };
    AppendMenuW(
        m,
        MF_STRING | check | if bindings.hook { 0 } else { MF_GRAYED },
        1,
        wide(t("启用鼠标中键")).as_ptr(),
    );
    let lang_menu = CreatePopupMenu();
    if !lang_menu.is_null() {
        languages::append(lang_menu);
        AppendMenuW(
            m,
            MF_POPUP,
            lang_menu as usize,
            wide(t("语言与阅读")).as_ptr(),
        );
    }
    AppendMenuW(m, MF_STRING, 13, wide(t("插件管理…")).as_ptr());
    AppendMenuW(m, MF_STRING, 12, wide(t("唤醒与快捷键…")).as_ptr());
    let extra = if TOOLBAR.load(Ordering::Relaxed) {
        MF_CHECKED
    } else {
        0
    };
    AppendMenuW(
        m,
        MF_STRING | extra | if check == 0 { MF_GRAYED } else { 0 },
        7,
        wide(t("未划词时中键打开工具搜索")).as_ptr(),
    );
    AppendMenuW(
        m,
        MF_STRING | if startup::enabled() { MF_CHECKED } else { 0 },
        11,
        wide(t("开机自启")).as_ptr(),
    );
    AppendMenuW(m, MF_STRING, 10, wide(t("模型与密钥…")).as_ptr());
    AppendMenuW(m, MF_STRING, 2, wide(&bindings.label(1)).as_ptr());
    AppendMenuW(m, MF_STRING, 3, wide(t("翻译剪贴板")).as_ptr());
    AppendMenuW(m, MF_STRING, 4, wide(&bindings.label(2)).as_ptr());
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    AppendMenuW(m, MF_STRING, 5, wide(t("使用说明")).as_ptr());
    if store::packaged() {
        let privacy = CreatePopupMenu();
        if !privacy.is_null() {
            AppendMenuW(privacy, MF_STRING, 17, wide(t("隐私政策")).as_ptr());
            AppendMenuW(
                privacy,
                MF_STRING,
                15,
                wide(t("举报不当 AI 内容…")).as_ptr(),
            );
            let flags = if provider::current().is_some() {
                MF_STRING
            } else {
                MF_GRAYED
            };
            AppendMenuW(privacy, flags, 16, wide(t("撤回在线处理授权")).as_ptr());
            AppendMenuW(
                m,
                MF_POPUP,
                privacy as usize,
                wide(t("隐私与 AI 反馈")).as_ptr(),
            );
        }
    }
    AppendMenuW(m, MF_STRING, 14, wide(t("关于轻划")).as_ptr());
    AppendMenuW(m, MF_STRING, 6, wide(t("退出轻划")).as_ptr());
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
    let name = wide(&locale::render("截图-{}.png", &[&ts.to_string()]));
    path[..name.len()].copy_from_slice(&name);
    let filter = wide(&format!("{}\0*.png\0", t("PNG 图片")));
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
// Already-posted WM_TIMER messages survive KillTimer. Bind both timers
// to the operation, and retire them when its result has been consumed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pending(usize);
impl Pending {
    fn spinner(self) -> usize {
        8 + (self.0 & (usize::MAX >> 2)) * 2
    }
    fn deadline(self) -> usize {
        self.spinner() + 1
    }
}
// Opt-in lab build only. A preview must never register a second middle
// button hook or take the installed copy's hotkeys, tray or startup entry.
fn menu_preview() -> bool {
    option_env!("SNAPLING_LAB").is_some()
        && !store::packaged()
        && std::env::args_os()
            .nth(1)
            .is_some_and(|v| v == "--menu-preview")
}
struct App {
    waiting_hub: bool,
    pending: Option<Pending>,
    inventory: Option<languages::Inventory>,
    foreground: Option<ForegroundWatch>,
    bar: bar::Bar,
    host: HWND,
    popup: HWND,
    overlay: HWND,
    card: Option<Card>,
    shot: Option<Shot>,
    translator: OnceCell<worker::Worker>,
    bindings: wake::Bindings,
}
impl App {
    unsafe fn queue(&mut self, job: Job) {
        let pending = Pending(job.id);
        self.pending = Some(pending);
        if matches!(job.input, Source::Selection { .. } | Source::Text(_)) && !self.bar.visible {
            SetTimer(self.host, pending.spinner(), 110, None);
        }
        // OCR and translation have their own cancellable deadlines. The UI
        // watchdog allows both stages to finish, including fallback OCR.
        let timeout = match job.input {
            Source::Screenshot(..) | Source::ConfirmedImage(..) => 85000,
            _ => 50000,
        };
        SetTimer(self.host, pending.deadline(), timeout, None);
        let worker = self
            .translator
            .get_or_init(|| worker::start(self.host as usize));
        worker.submit(job);
    }
    unsafe fn clear_timers(&mut self) {
        if let Some(pending) = self.pending.take() {
            KillTimer(self.host, pending.spinner());
            KillTimer(self.host, pending.deadline());
        }
    }
    unsafe fn cancel_current(&mut self) {
        self.clear_timers();
        GEN.fetch_add(1, Ordering::AcqRel);
        if let Some(worker) = self.translator.get() {
            worker.cancel();
        }
    }
    unsafe fn hide(&mut self) {
        self.bar.close();
        self.cancel_current();
        self.foreground = None;
        HAS_CARD.store(false, Ordering::Relaxed);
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
    unsafe fn paint_controls(&mut self) {
        let damage = self.card.as_mut().and_then(|card| {
            let preview = card.preview.as_ref()?;
            FRAME.with_borrow(|frame| {
                preview.draw_controls(
                    frame.as_ref()?,
                    &mut card.controls,
                    card.copied,
                    card.source_copied,
                )
            })
        });
        if let Some(r) = damage {
            InvalidateRect(self.popup, &r, 0);
            UpdateWindow(self.popup);
        } else {
            self.paint();
        }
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
        // A delayed gesture belongs to its original foreground window.
        if given.is_none() && (owner == 0 || GetForegroundWindow() as usize != owner) {
            return;
        }
        self.hide();
        let p = cursor();
        let id = GEN.load(Ordering::Acquire);
        let mut c = Card::new(p);
        c.middle = middle;
        c.owner = given.is_none().then_some(owner);
        if c.owner.is_some() {
            self.foreground = ForegroundWatch::start();
        }
        HAS_CARD.store(true, Ordering::Relaxed);
        self.card = Some(c);
        RegisterHotKey(self.host, 3, MOD_NOREPEAT, VK_ESCAPE as _);
        self.queue(Job {
            id,
            input: given.map(Source::Text).unwrap_or(Source::Selection {
                x: p.x,
                y: p.y,
                owner,
            }),
        });
    }
    unsafe fn respond(
        &mut self,
        Completion {
            reply: r,
            image,
            miss,
        }: Completion,
    ) {
        if self.pending != Some(Pending(r.id)) || r.id != GEN.load(Ordering::Acquire) {
            return;
        }
        self.clear_timers();
        if self.bar.visible {
            self.bar.busy = false;
            self.bar.valid = r.result.is_ok();
            self.bar.body = r.result.unwrap_or_else(|e| t(&e).to_string());
            self.bar.paint();
            return;
        }
        let Some(c) = &mut self.card else { return };
        if c.lost_focus() || miss == Some(selection::Miss::Abandoned) {
            self.hide();
            return;
        }
        if miss.is_some_and(|reason| {
            reason.show_panel(
                c.middle,
                ENABLED.load(Ordering::Relaxed) && TOOLBAR.load(Ordering::Relaxed),
            )
        }) {
            let point = c.point;
            self.show_panel(point);
            return;
        }
        c.controls.hover = Action::None;
        c.failed = r.result.is_err();
        if c.extract {
            c.valid = r.result.is_ok();
            c.body = r.result.unwrap_or_else(|e| t(&e).to_string());
            c.title = t("提取文字  ·  本机识别").into();
            self.paint();
            return;
        }
        c.title = engine::label(&r.src);
        c.source = r.src;
        c.paste = c.source.is_empty() && !c.screenshot;
        c.valid = r.result.is_ok();
        if c.screenshot {
            c.title = format!("{}  ·  {}", t("截图翻译"), c.title);
            if let Some(view) = &mut c.preview
                && let Some(Ok(pixels)) = image
            {
                view.translated = Some(pixels);
            } else {
                c.preview = None;
                if c.valid {
                    c.title = image
                        .and_then(Result::err)
                        .unwrap_or(picture::Fallback::Position)
                        .title()
                        .into();
                }
            }
        }
        c.body = r.result.unwrap_or_else(|err| {
            c.title = if c.screenshot {
                t("截图翻译")
            } else {
                t("轻划翻译")
            }
            .into();
            t(&err).to_string()
        });
        self.paint();
    }
    unsafe fn capture(&mut self) {
        self.capture_mode(false);
    }
    unsafe fn capture_mode(&mut self, extract: bool) {
        self.hide();
        DwmFlush();
        let Some(mut shot) = Shot::capture() else {
            notice(t("无法截取当前桌面。"));
            return;
        };
        let Some(frame) = Surface::new(shot.original.w, shot.original.h, None) else {
            notice(t("无法分配截图画布。"));
            return;
        };
        FRAME.set(Some(frame));
        shot.extract = extract;
        self.shot = Some(shot);
        SHOT.store(true, Ordering::Relaxed);
        self.paint();
        SetForegroundWindow(self.overlay);
        SetFocus(self.overlay);
    }
    unsafe fn extract_crop(&mut self, crop: ocr::Crop) {
        self.hide();
        let mut c = Card::new(cursor());
        c.extract = true;
        c.title = t("提取文字  ·  本机识别").into();
        c.body = t("正在本机识别选区文字…").into();
        self.card = Some(c);
        HAS_CARD.store(true, Ordering::Relaxed);
        RegisterHotKey(self.host, 3, MOD_NOREPEAT, VK_ESCAPE as _);
        self.paint();
        self.queue(Job {
            id: GEN.load(Ordering::Acquire),
            input: Source::Extract(crop),
        });
    }
    unsafe fn translate_crop(&mut self, crop: ocr::Crop, origin: POINT) {
        let crop = std::sync::Arc::new(crop);
        self.hide();
        let choice = provider::current();
        let input = match choice {
            Some(c) if c.ocr == snapling::provider::OcrMode::Vision => {
                if !c.supports_image(std::env::current_exe().unwrap().parent().unwrap()) {
                    notice(t("该模型不支持图片。请在模型设置中选择本机识别。"));
                    return;
                }
                let message = locale::render(
                    "将这次框选的图片发给 {} 的 {} 识别并翻译？\n\n图片可能包含隐私信息，并可能产生费用。",
                    &[&c.provider, &c.model],
                );
                if MessageBoxW(
                    self.host,
                    wide(&message).as_ptr(),
                    wide(t("轻划 · 发送本次截图")).as_ptr(),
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
        card.title = t("截图翻译").into();
        card.body = t("正在识别并翻译选区文字…").into();
        HAS_CARD.store(true, Ordering::Relaxed);
        self.card = Some(card);
        RegisterHotKey(self.host, 3, MOD_NOREPEAT, VK_ESCAPE as _);
        self.paint();
        self.queue(Job {
            id: GEN.load(Ordering::Acquire),
            input,
        });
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
        if sh.drag.is_some() {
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
            notice(t("未能提取选区。"));
            return;
        };
        if action == ShotAction::Translate {
            if sh.extract {
                self.extract_crop(ocr::Crop {
                    width: w,
                    height: h,
                    pixels,
                });
                return;
            }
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
                notice(t("剪贴板被占用，请重试。"))
            }
            return;
        }
        self.hide();
        if let Some(path) = choose_save()
            && save_png(&path, w, h, pixels).is_err()
        {
            notice(t("保存失败，请检查文件夹权限。"))
        }
    }
    unsafe fn click(&mut self, h: HWND, m: u32, p: POINT) {
        if h == self.popup {
            if m == WM_MOUSEMOVE {
                if let Some(c) = &mut self.card {
                    let hit = c.controls.hit(p);
                    if c.controls.track(h, hit) {
                        self.paint_controls();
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
                    Action::Capture => {
                        let extract = c.extract;
                        self.capture_mode(extract)
                    }
                    Action::Input => {
                        let point = c.point;
                        self.show_panel(point)
                    }
                    Action::Settings => self.settings(),
                    Action::Paste => {
                        self.translate(Some(clip_read(self.host).unwrap_or_default()), 0)
                    }
                    Action::Original => {
                        c.flip();
                        self.paint();
                    }
                    Action::Zoom(by) => {
                        if languages::zoom(by) {
                            self.paint()
                        }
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
                                    notice(t("剪贴板被占用，请重试。"))
                                }
                            } else {
                                let pixels = std::mem::take(bytes);
                                self.hide();
                                if let Some(path) = choose_save()
                                    && save_png(&path, w, height, pixels).is_err()
                                {
                                    notice(t("保存失败，请检查文件夹权限。"))
                                }
                            }
                        }
                    }
                    action
                        if action == Action::CopySource
                            || (c.original && m == WM_LBUTTONDBLCLK) =>
                    {
                        c.source_copied = copy_text(self.host, &c.source);
                        if !c.source_copied {
                            notice(t("剪贴板被占用，请重试。"))
                        }
                        self.paint_controls();
                    }
                    Action::Retry => {
                        let text = c.source.clone();
                        self.translate(Some(text), 0)
                    }
                    a if c.valid && (a == Action::Copy || m == WM_LBUTTONDBLCLK) => {
                        c.copied = copy_text(self.host, &c.body);
                        if !c.copied {
                            notice(t("剪贴板被占用，请重试。"))
                        }
                        self.paint_controls()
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
                if contains(sh.area, p) && m == WM_LBUTTONDBLCLK {
                    let extract = sh.extract;
                    self.finish(if extract {
                        ShotAction::Translate
                    } else {
                        ShotAction::Copy
                    });
                    return;
                }
                sh.target(cursor());
                sh.begin(p);
                SetCapture(h);
            }
            WM_MOUSEMOVE if sh.drag.is_none() => {
                let shape = if sh.hit(p).is_some() {
                    IDC_HAND
                } else {
                    region::hit(sh.area, p, sh.factor).cursor()
                };
                SetCursor(LoadCursorW(null_mut(), shape));
                return;
            }
            WM_MOUSEMOVE | WM_LBUTTONUP if sh.drag.is_some() => {
                sh.update(p);
                if m == WM_LBUTTONUP {
                    sh.drag = None;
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
    let check_package = std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--check-msix");
    let Ok(_runtime) = store::initialize() else {
        if check_package {
            std::process::exit(10);
        }
        notice("无法访问 Windows 应用数据。请在系统设置中修复轻划。");
        return;
    };
    if check_package {
        if !store::packaged() {
            std::process::exit(11);
        }
        if !std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(snapling::provider::check_runtime))
            .unwrap_or(false)
        {
            std::process::exit(12);
        }
        return;
    }
    languages::init();
    if !store::packaged()
        && std::env::args_os()
            .nth(1)
            .is_some_and(|s| s == "--assistant")
    {
        if let Err(e) = crate::assistant::open("") {
            notice(e);
        }
        return;
    }
    let preview = menu_preview();
    if !preview && !store::packaged() {
        update::cleanup_after_restart();
    }
    let class = wide(if preview {
        "Snapling.Lab.Menu"
    } else {
        "Snapling.Light.1"
    });
    let (own, other) = if store::packaged() {
        ("轻划 · Microsoft Store", "轻划")
    } else {
        ("轻划", "轻划 · Microsoft Store")
    };
    let title = wide(own);
    if !FindWindowW(class.as_ptr(), wide(other).as_ptr()).is_null() {
        if !std::env::args_os().any(|s| s == "--background" || s == "--exit") {
            notice("另一个版本的轻划正在运行，请先从托盘退出该版本。");
        }
        return;
    }
    let Ok(plugin) = store::plugin_arg(std::env::args_os().skip(1), store::packaged()) else {
        return;
    };
    let installing = plugin.is_some();
    if let Some(path) = plugin
        && !bar::install_file(&path)
    {
        return;
    }
    let previous = FindWindowW(class.as_ptr(), title.as_ptr());
    if !previous.is_null() {
        if std::env::args().any(|s| s == "--exit") {
            PostMessageW(previous, QUIT, 0, 0);
        } else if !std::env::args().any(|s| s == "--background") {
            let mut pid = 0;
            GetWindowThreadProcessId(previous, &mut pid);
            AllowSetForegroundWindow(pid);
            PostMessageW(
                previous,
                if installing { bar::REFRESH } else { bar::OPEN },
                0,
                0,
            );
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
    let _drawing = smooth::Session::start();
    let Some(bar) = bar::Bar::create(launch) else {
        notice(t("创建输入栏失败。"));
        return;
    };
    let edit = bar.edit;
    if host.is_null() || popup.is_null() || overlay.is_null() {
        notice(t("创建窗口失败。"));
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
    if !preview {
        startup::request(host, false);
    }
    let mut bindings = if preview {
        wake::Bindings::passive(host)
    } else {
        wake::Bindings::load(host)
    };
    let [hot_b, hot_t, hot_s] = bindings.active();
    let hook = if preview {
        null_mut()
    } else {
        SetWindowsHookExW(WH_MOUSE_LL, Some(input::hook), inst, 0)
    };
    bindings.hook = !hook.is_null();
    if hook.is_null() {
        ENABLED.store(false, Ordering::Relaxed);
    }
    let diag = std::env::args().any(|s| s == "--diagnose");
    let mut tray_ok = preview || tray(host, NIM_ADD, icon);
    if diag {
        println!(
            "bar={hot_b} startup={} language={} font={}",
            startup::enabled(),
            locale::ui().tag(),
            locale::prefs().font
        );
        println!(
            "hook={} screenshot={} translate={} tray={}",
            !hook.is_null(),
            hot_s,
            hot_t,
            tray_ok,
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
        waiting_hub: false,
        pending: None,
        inventory: None,
        foreground: None,
        bar,
        host,
        popup,
        overlay,
        card: None,
        shot: None,
        translator: OnceCell::new(),
        bindings,
    };
    #[cfg(test)]
    desktop_test::reading_sample();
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
    while (!preview
        || app.bar.visible
        || app.waiting_hub
        || app.shot.is_some()
        || app.card.is_some()
        || app.pending.is_some())
        && GetMessageW(&mut msg, null_mut(), 0, 0) > 0
    {
        let (m, h, w, l) = (msg.message, msg.hwnd, msg.wParam, msg.lParam);
        if diag && matches!(m, SHOW_PANEL | TRANSLATE | bar::BLUR | HIDE | WM_HOTKEY) {
            println!(
                "input message={m} visible={} foreground={}",
                app.bar.visible,
                GetForegroundWindow() == launch
            );
        }
        let shortcut = if m == WM_HOTKEY && w != 3 {
            let Some(route) = app.bindings.route(w) else {
                continue;
            };
            Some(route)
        } else {
            None
        };
        match m {
            #[cfg(test)]
            desktop_test::LANGUAGE => app.language_choice(w as i32),
            #[cfg(test)]
            desktop_test::DROP_PLUGINS => desktop_test::drop_plugins(launch),
            QUIT if lan::defer_exit() => continue,
            QUIT => break,
            bar::OPEN => app.open_bar(),
            bar::HANDOFF if h == host => app.handoff(),
            bar::TASK_EVENT if h == host => app.task_event(),
            bar::STORE_DONE if h == launch => app.store_done(),
            bar::REFRESH => app.refresh_catalog(),
            bar::BLUR
                if app.bar.visible
                    && !app.bar.task_dialog()
                    && (w == 1 || GetForegroundWindow() != launch) =>
            {
                app.hide()
            }
            bar::CHANGED if app.bar.visible => app.sync_query(),
            languages::REFRESH => {
                tray(host, NIM_MODIFY, icon);
            }
            WM_HOTKEY if shortcut == Some(wake::Route::Open) => {
                if app.bar.visible {
                    app.dismiss_bar()
                } else {
                    app.open_bar()
                }
            }
            WM_KEYDOWN
                if app.bar.visible
                    && (h == edit || h == launch)
                    && app.bar_handles(w as u16)
                    && !bar::composing(edit) =>
            {
                app.bar_key(w as u16, l & (1 << 30) != 0)
            }
            WM_MOUSEWHEEL if app.bar.visible && (h == launch || h == edit) => {
                let delta = w as u32 as i32 >> 16;
                let changed = if app.bar.valid && GetKeyState(VK_CONTROL as i32) < 0 {
                    app.bar.zoom_wheel(delta)
                } else {
                    app.bar.wheel(delta)
                };
                if changed {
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
                    app.paint_controls();
                }
            }
            WM_LBUTTONUP if h == launch && app.bar.visible => {
                let p = POINT {
                    x: l as i16 as i32,
                    y: (l >> 16) as i16 as i32,
                };
                if let Some(action) = app.bar.release_tile(p) {
                    app.bar_action(action);
                }
            }
            WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONDBLCLK if h == launch && app.bar.visible => {
                let p = POINT {
                    x: l as i16 as i32,
                    y: (l >> 16) as i16 as i32,
                };
                let hit = app.bar.controls.hit(p);
                if m == WM_MOUSEMOVE {
                    let moving = app.bar.tile_motion(p);
                    if app.bar.controls.track(h, hit) {
                        app.bar.paint();
                    }
                    if moving || hit != Action::None {
                        SetCursor(LoadCursorW(
                            null_mut(),
                            if moving { IDC_SIZEALL } else { IDC_HAND },
                        ));
                    }
                } else if m == WM_LBUTTONDBLCLK && app.bar.valid && hit == Action::None {
                    app.submit()
                } else if m == WM_LBUTTONDOWN && !app.bar.press_tile(hit, p) {
                    app.bar_action(hit)
                }
            }
            startup::CHANGED if h == host => {
                if app.bar.visible {
                    app.bar.startup = startup::enabled();
                    app.bar.paint();
                }
                if w != 0 {
                    notice("无法更新开机自启，请检查 Windows 启动应用设置。");
                }
            }
            RESTORE if h == host && !preview => {
                tray_ok = tray(host, NIM_ADD, icon);
                if !tray_ok {
                    retries = 0;
                    SetTimer(host, 4, 1500, None);
                }
            }
            WM_TIMER if h == host && w == languages::INVENTORY_TIMER => app.poll_ocr(),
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
            WM_DROPFILES if h == launch => {
                let paths = files::dropped(w as HDROP);
                if app.bar.visible && app.bar.managing && !app.bar.translating {
                    app.import_selection(Some(paths));
                }
            }
            WM_RBUTTONUP
                if h == launch
                    && (app.bar.managing || app.bar.grid())
                    && !app.bar.translating
                    && app.bar.visible =>
            {
                app.context_plugin(POINT {
                    x: l as i16 as i32,
                    y: (l >> 16) as i16 as i32,
                });
            }
            WM_RBUTTONUP if h == launch => {
                PostMessageW(host, TRAY, 0, WM_RBUTTONUP as _);
            }
            TRAY if l as u32 == WM_RBUTTONUP => {
                let fg = if app.bar.visible && GetForegroundWindow() == launch {
                    app.bar.previous()
                } else {
                    GetForegroundWindow()
                };
                app.hide();
                let cmd = menu(host, &app.bindings);
                if !fg.is_null() && fg != popup && fg != overlay && fg != launch {
                    SetForegroundWindow(fg);
                }
                match cmd {
                    languages::CHECK_OCR => app.check_ocr(),
                    100..=156 => {
                        if languages::select(cmd) {
                            tray(host, NIM_MODIFY, icon);
                        }
                    }
                    8 => app.open_bar(),
                    10 => app.settings(),
                    12 => app.wake_settings(),
                    17 if store::packaged() => about::privacy(host),
                    15 if store::packaged() => about::report(host),
                    16 if store::packaged() => provider::revoke(),
                    14 => {
                        about::show(host);
                    }
                    13 => {
                        app.open_bar();
                        app.manage_plugins();
                    }
                    11 => {
                        if let Err(e) = startup::toggle(host) {
                            notice(e)
                        }
                    }
                    1 | 7 => app.bindings.toggle(cmd == 7),
                    2 => app.translate(None, fg as usize),
                    3 => app.translate(Some(clip_read(host).unwrap_or_default()), 0),
                    4 => app.capture(),
                    5 => notice(&locale::render(
                        "{} 打开工具，选中文字后按中键或 {} 翻译。双击译文复制。\n{} 截图，T 翻译，Enter 复制，S 保存。\nF2 调整语言和字号。在线翻译发送原文，使用视觉模型时每次确认截图。",
                        &[
                            &app.bindings.key(0),
                            &app.bindings.key(1),
                            &app.bindings.key(2),
                        ],
                    )),
                    6 => {
                        PostMessageW(host, QUIT, 0, 0);
                    }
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
            WM_HOTKEY if shortcut == Some(wake::Route::Selection) => {
                // A translation shortcut must never execute a different action,
                // such as saving or clearing the note in the active editor.
                if app.bar.plugin.is_some() {
                    continue;
                }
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
            WM_HOTKEY if shortcut == Some(wake::Route::Capture) => app.capture(),
            FOREGROUND if app.card.as_ref().is_some_and(Card::lost_focus) => app.hide(),
            HIDE | WM_HOTKEY => app.hide(),
            WM_TIMER if h == host && app.pending.is_some_and(|p| w == p.spinner()) => {
                KillTimer(host, w);
                if app.card.as_ref().is_some_and(Card::lost_focus) {
                    app.hide()
                } else if app.card.is_some() {
                    app.paint()
                }
            }
            WM_TIMER if h == host && app.pending.is_some_and(|p| w == p.deadline()) => {
                app.cancel_current();
                if app.card.as_ref().is_some_and(Card::lost_focus) {
                    app.hide();
                    continue;
                }
                if app.bar.visible && app.bar.busy {
                    app.bar.busy = false;
                    app.bar.body = t("处理超时，请按回车重试。").into();
                    app.bar.paint();
                }
                if let Some(c) = &mut app.card {
                    c.preview = None;
                    c.failed = !c.source.is_empty();
                    c.body = if c.extract {
                        t("文字识别超时，请重新框选。")
                    } else if c.screenshot {
                        t("识别或翻译超时，请重新框选。")
                    } else {
                        t("读取或翻译超时，请重新划选。")
                    }
                    .into();
                    app.paint();
                }
            }
            READY => {
                if let Some(r) = app.translator.get().and_then(worker::Worker::take_result) {
                    if diag {
                        println!(
                            "ready selection={} translated={}",
                            !r.reply.src.is_empty(),
                            r.reply.result.is_ok()
                        );
                    }
                    app.respond(r)
                }
            }
            SCROLL => {
                if let Some(c) = &mut app.card {
                    if c.valid && l != 0 && c.preview.is_none() {
                        let by = c.zoom_wheel.delta(w as u32 as i32 >> 16, 1);
                        if by != 0 && languages::zoom((-by).clamp(-12, 12) as i8) {
                            app.paint();
                        }
                        continue;
                    }
                    let delta = c.wheel.delta(w as u32 as i32 >> 16, c.scale / 2);
                    let next = (c.scroll + delta).clamp(0, c.max_scroll);
                    if next != c.scroll {
                        c.scroll = next;
                        app.paint();
                    }
                }
            }
            CAPTURE_LOST
                if app.shot.as_ref().is_some_and(|sh| sh.drag.is_some())
                    && GetCapture() != overlay =>
            {
                app.hide()
            }
            WM_KEYDOWN if h == overlay => match w as u16 {
                VK_ESCAPE => app.hide(),
                VK_RETURN if app.shot.as_ref().is_some_and(|s| s.extract) => {
                    app.finish(ShotAction::Translate)
                }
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
    if !preview {
        tray(host, NIM_DELETE, icon);
    }
    if !hook.is_null() {
        UnhookWindowsHookEx(hook);
    }
    app.bindings.unregister();
    if let Some(worker) = app.translator.take() {
        worker.shutdown();
    }
    for window in [launch, overlay, popup, host] {
        DestroyWindow(window);
    }
}
pub fn main() {
    unsafe { run() }
}

#[test]
fn posted_timer_never_targets_the_next_operation() {
    let a = Pending(73);
    let b = Pending(74);
    assert_ne!(a.deadline(), b.deadline());
    assert_ne!(a.deadline(), b.spinner());
    assert_ne!(a.spinner(), b.spinner());
    assert!(Pending(0).spinner() > 4);
}
