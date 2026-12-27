//! Native LAN controller. The private pipe is the only command channel.
//! Guest HTTP requests cannot choose a path on this computer.
use super::*;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
    time::{Duration, Instant},
};

#[path = "lan_view.rs"]
mod view;
use view::{HEIGHT, WIDTH};

const CHANGED: u32 = WM_APP + 61;
const CLOSE: u32 = WM_APP + 62;
const RESCALE: u32 = WM_APP + 63;
const RESTORED: u32 = WM_APP + 64;
const RELABEL: u32 = WM_APP + 65;
const MINIMIZED: u32 = WM_APP + 66;
const CLOSE_APP: u32 = WM_APP + 67;
const NAME: &str = "Snapling.Transfer.1";
static RUNNING: AtomicBool = AtomicBool::new(false);
static WINDOW: AtomicUsize = AtomicUsize::new(0);

// Exit goes through the same confirmation as the transfer window's own
// close button. The UI thread remains responsive while a transfer finishes.
pub fn defer_exit() -> bool {
    let h = WINDOW.load(Ordering::Acquire) as HWND;
    !h.is_null() && unsafe { PostMessageW(h, CLOSE_APP, 0, 0) != 0 }
}

pub fn is_open() -> bool {
    RUNNING.load(Ordering::Acquire)
}

pub fn relabel() {
    let h = WINDOW.load(Ordering::Acquire) as HWND;
    if !h.is_null() {
        unsafe {
            PostMessageW(h, RELABEL, 0, 0);
        }
    }
}

struct Helper {
    child: Child,
    commands: SyncSender<Value>,
    events: Receiver<Value>,
}
impl Helper {
    fn start(hwnd: HWND) -> std::io::Result<Self> {
        let dir = std::env::current_exe()?.with_file_name("kernel");
        let mut child = Command::new(dir.join("node.exe"))
            .arg("--no-addons")
            .arg(dir.join("lan.cjs"))
            .current_dir(dir)
            .env_remove("NODE_OPTIONS")
            .env_remove("NODE_PATH")
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut input = child.stdin.take().unwrap();
        let output = child.stdout.take().unwrap();
        let (commands, requests) = mpsc::sync_channel::<Value>(8);
        let (replies, events) = mpsc::sync_channel(64);
        let handle = hwnd as usize;
        thread::Builder::new()
            .name("lan-writer".into())
            .spawn(move || {
                for req in requests {
                    if writeln!(input, "{req}").is_err() {
                        break;
                    }
                }
            })?;
        thread::Builder::new()
            .name("lan-reader".into())
            .spawn(move || {
                for line in BufReader::new(output).lines().map_while(Result::ok) {
                    let Ok(value) = serde_json::from_str::<Value>(&line) else {
                        break;
                    };
                    if replies.send(value).is_err() {
                        return;
                    }
                    unsafe {
                        PostMessageW(handle as HWND, CHANGED, 0, 0);
                    }
                }
                drop(replies);
                unsafe {
                    PostMessageW(handle as HWND, CHANGED, 0, 0);
                }
            })?;
        Ok(Self {
            child,
            commands,
            events,
        })
    }
}
impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.commands.try_send(json!({"op":"close"}));
        // Let the helper remove its private temporary files before retiring.
        for _ in 0..70 {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(30));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hit {
    Exit,
    Minimize,
    Network,
    Start,
    Stop,
    Copy,
    Choose,
    Cancel,
    Save(usize),
    Remove(usize),
}

#[derive(Default)]
struct Panel {
    state: Value,
    ip: String,
    waiting: bool,
    dead: bool,
    sending: bool,
    progress: Option<(String, u64)>,
    queue: VecDeque<String>,
    status: Option<(String, bool, Instant)>,
    offset: usize,
    wheel: Wheel,
    focus: Option<Hit>,
    hover: Option<Hit>,
    zones: Vec<(RECT, Hit)>,
    dpi: i32,
}

impl Panel {
    fn active(&self) -> bool {
        self.state["active"] == true
    }
    // Never retire a helper between sending start and receiving its response.
    fn idle(&self) -> bool {
        !self.active()
            && !self.waiting
            && !self.sending
            && self.queue.is_empty()
            && self.progress.is_none()
    }
    fn files(&self) -> &[Value] {
        self.state["files"].as_array().map_or(&[], Vec::as_slice)
    }
    fn interfaces(&self) -> &[Value] {
        self.state["interfaces"]
            .as_array()
            .map_or(&[], Vec::as_slice)
    }
    fn tip(&mut self, s: &str, error: bool) {
        self.status = Some((
            t(s).to_owned(),
            error,
            Instant::now() + Duration::from_secs(if error { 6 } else { 3 }),
        ));
    }
    fn disconnected(&mut self) {
        self.dead = true;
        self.state = Value::Null;
        self.waiting = false;
        self.sending = false;
        self.queue.clear();
        self.progress = None;
    }
    fn command(&mut self, helper: &Helper, v: Value) -> bool {
        match helper.commands.try_send(v) {
            Ok(()) => true,
            Err(mpsc::TrySendError::Disconnected(_)) => {
                self.disconnected();
                false
            }
            Err(_) => {
                self.tip(t("正在处理上一项，请稍后重试。"), true);
                false
            }
        }
    }
    fn next(&mut self, helper: &Helper) {
        if self.sending || !self.active() {
            return;
        }
        if let Some(path) = self.queue.pop_front() {
            self.sending = self.command(helper, json!({"op":"send","path":path}));
        }
    }
    fn enqueue(&mut self, helper: &Helper, input: Result<Vec<String>, String>) {
        match input {
            Err(e) => self.tip(&e, true),
            Ok(items) if items.is_empty() => {}
            Ok(_) if !self.active() || self.waiting => {
                self.tip(t("请先开始共享，再拖入文件。"), true)
            }
            Ok(items) if items.len() + self.queue.len() + self.files().len() > 64 => {
                self.tip(t("最多共享 64 个文件，请先移除部分文件。"), true)
            }
            Ok(items) => {
                self.queue.extend(items);
                self.next(helper);
            }
        }
    }
    fn event(&mut self, helper: &Helper, value: Value) {
        let msg = value["message"].as_str().unwrap_or_default();
        match value["type"].as_str() {
            Some("state") => {
                let changed = self.active() != (value["active"] == true);
                if changed || self.state["files"] != value["files"] {
                    self.focus = None;
                    self.hover = None;
                    self.offset = 0;
                }
                if changed {
                    self.status = None;
                }
                self.state = value;
                self.waiting = false;
                if !self.active() {
                    self.queue.clear();
                    self.progress = None;
                    self.sending = false;
                    if changed {
                        self.tip(t("共享已结束，旧链接已失效。"), false);
                    }
                }
                if !self.interfaces().iter().any(|n| n["ip"] == self.ip) {
                    self.ip = self
                        .interfaces()
                        .first()
                        .and_then(|n| n["ip"].as_str())
                        .unwrap_or_default()
                        .into()
                }
            }
            Some("error") => {
                self.waiting = false;
                self.tip(msg, true);
            }
            Some("progress") => {
                self.progress = Some((
                    value["name"].as_str().unwrap_or_default().into(),
                    value["percent"].as_u64().unwrap_or(0).min(100),
                ))
            }
            Some("done") => {
                self.progress = None;
                self.sending = false;
                if value["ok"] != true {
                    self.queue.clear();
                    self.tip(msg, true)
                } else if self.queue.is_empty() {
                    self.tip(msg, false)
                }
                self.next(helper);
            }
            _ => (),
        }
    }
    fn hit(&self, p: POINT) -> Option<Hit> {
        self.zones
            .iter()
            .find_map(|(r, k)| contains(*r, p).then_some(*k))
    }
    fn tab(&mut self, back: bool) {
        let count = self.zones.len();
        if count == 0 {
            return;
        }
        let next = self
            .zones
            .iter()
            .position(|z| Some(z.1) == self.focus)
            .map(|i| {
                if back {
                    (i + count - 1) % count
                } else {
                    (i + 1) % count
                }
            })
            .unwrap_or_else(|| {
                self.zones
                    .iter()
                    .position(|z| {
                        z.1 == if self.active() {
                            Hit::Choose
                        } else {
                            Hit::Start
                        }
                    })
                    .unwrap_or(0)
            });
        self.focus = Some(self.zones[next].1);
    }
    fn scroll(&mut self, delta: i32) {
        self.offset = (self.offset as i32 + delta)
            .clamp(0, self.files().len().saturating_sub(view::ROWS) as i32)
            as usize;
        self.focus = None;
        self.hover = None;
    }

    unsafe fn ask(&self, h: HWND, text: &str) -> bool {
        MessageBoxW(
            h,
            wide(text).as_ptr(),
            wide(t("轻划 · 局域网传文件")).as_ptr(),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
        ) == IDYES
    }
    unsafe fn act(&mut self, h: HWND, helper: &Helper, k: Hit) -> bool {
        match k {
            Hit::Exit | Hit::Stop => {
                if self.active()
                    && (!self.files().is_empty()
                        || self.sending
                        || self.state["used"].as_u64().unwrap_or(0) > 0)
                    && !self.ask(h, t("结束共享并清除临时文件？\n\n未另存的文件将无法恢复。"))
                {
                    return false;
                }
                self.queue.clear();
                if k == Hit::Exit {
                    return true;
                }
                self.waiting = self.command(helper, json!({"op":"stop"}));
            }
            Hit::Minimize => {
                ShowWindow(h, SW_MINIMIZE);
            }
            Hit::Start if !self.waiting && !self.active() && !self.ip.is_empty() => {
                self.waiting = self.command(helper, json!({"op":"start","ip":self.ip}));
            }
            Hit::Network => {
                let menu = CreatePopupMenu();
                if menu.is_null() {
                    return false;
                }
                for (i, n) in self.interfaces().iter().enumerate() {
                    let name = network_name(n).replace('&', "&&");
                    let flags = if n["ip"] == self.ip { MF_CHECKED } else { 0 };
                    AppendMenuW(menu, flags, i + 1, wide(&name).as_ptr());
                }
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
                AppendMenuW(menu, 0, 900, wide(t("刷新网络")).as_ptr());
                let mut p = POINT {
                    x: self.z(21),
                    y: self.z(189),
                };
                ClientToScreen(h, &mut p);
                let id = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, p.x, p.y, 0, h, null());
                DestroyMenu(menu);
                if id == 900 {
                    self.command(helper, json!({"op":"state"}));
                } else if id > 0
                    && let Some(n) = self.interfaces().get(id as usize - 1)
                {
                    self.ip = n["ip"].as_str().unwrap_or_default().to_owned();
                }
            }
            Hit::Copy if self.active() => {
                let ok = copy_text(h, self.state["url"].as_str().unwrap_or_default());
                self.tip(
                    if ok {
                        t("共享链接已复制")
                    } else {
                        t("剪贴板正忙，请重试。")
                    },
                    !ok,
                );
            }
            Hit::Choose if self.active() && !self.sending => {
                self.enqueue(helper, lan_files::select(h));
            }
            Hit::Cancel => {
                self.queue.clear();
                self.command(helper, json!({"op":"cancel"}));
            }
            Hit::Save(i) | Hit::Remove(i) => {
                let Some(f) = self.files().get(i) else {
                    return false;
                };
                let name = f["name"].as_str().unwrap_or_default();
                let id = f["id"].clone();
                if k == Hit::Remove(i) {
                    if self.ask(
                        h,
                        &locale::render("从共享列表移除「{}」？\n已保存的副本会保留。", &[name]),
                    ) {
                        self.command(helper, json!({"op":"remove","id":id}));
                    }
                } else if !self.sending {
                    match lan_files::save(h, name) {
                        Ok(Some(path)) => {
                            self.sending =
                                self.command(helper, json!({"op":"save","id":id,"path":path}))
                        }
                        Ok(None) => (),
                        Err(e) => self.tip(&e, true),
                    }
                }
            }
            _ => {}
        }
        false
    }
}

fn network_name(n: &Value) -> String {
    format!(
        "{}   ·   {}",
        n["name"].as_str().unwrap_or_default(),
        n["ip"].as_str().unwrap_or_default()
    )
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_PAINT | WM_ERASEBKGND => super::window(h, m, w, l),
        WM_CLOSE => {
            PostMessageW(h, CLOSE, 0, 0);
            0
        }
        WM_DPICHANGED => {
            PostMessageW(h, RESCALE, 0, 0);
            0
        }
        WM_SIZE if w == SIZE_MINIMIZED as usize => {
            PostMessageW(h, MINIMIZED, 0, 0);
            0
        }
        WM_SIZE if w == SIZE_RESTORED as usize => {
            // Sent directly to the window procedure, including when sharing
            // expired while the window was minimized.
            PostMessageW(h, RESTORED, 0, l);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        WM_NCHITTEST => {
            let mut pt = point(l);
            ScreenToClient(h, &mut pt);
            let mut bounds = RECT::default();
            GetClientRect(h, &mut bounds);
            if pt.y * WIDTH < bounds.right * 53 && pt.x * WIDTH < bounds.right * (WIDTH - 94) {
                HTCAPTION as _
            } else {
                HTCLIENT as _
            }
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
fn point(l: isize) -> POINT {
    POINT {
        x: l as i16 as i32,
        y: (l >> 16) as i16 as i32,
    }
}

unsafe fn adjust(h: HWND, panel: &mut Panel, init: bool) {
    let mon = if init {
        MonitorFromPoint(cursor(), MONITOR_DEFAULTTONEAREST)
    } else {
        MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST)
    };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as _,
        ..Default::default()
    };
    GetMonitorInfoW(mon, &mut info);
    let r = info.rcWork;
    let (mut x, mut y) = (96, 96);
    GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    panel.dpi = (x as i32)
        .min((r.right - r.left) * 96 / WIDTH)
        .min((r.bottom - r.top) * 96 / HEIGHT)
        .max(1);
    let (w, ht) = (
        panel.z(WIDTH),
        panel.z(if panel.active() {
            HEIGHT
        } else {
            view::COMPACT
        }),
    );
    let mut old = RECT::default();
    GetWindowRect(h, &mut old);
    let x = if init {
        (r.left + r.right - w) / 2
    } else {
        old.left
    };
    let y = if init {
        (r.top + r.bottom - ht) / 2
    } else {
        old.top
    };
    SetWindowPos(
        h,
        null_mut(),
        x.min(r.right - w).max(r.left),
        y.min(r.bottom - ht).max(r.top),
        w,
        ht,
        SWP_NOACTIVATE | SWP_NOZORDER,
    );
}
unsafe fn repaint(h: HWND, panel: &mut Panel) {
    if IsIconic(h) == 0
        && let Some(s) = panel.paint()
    {
        FRAME.set(Some(s));
        InvalidateRect(h, null(), 0);
        UpdateWindow(h);
    }
}

unsafe fn run() {
    let _drawing = smooth::Session::start();
    let class = wide(NAME);
    let instance = GetModuleHandleW(null());
    let wc = WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: instance,
        hIcon: LoadIconW(instance, 111usize as _),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        lpszClassName: class.as_ptr(),
        ..Default::default()
    };
    RegisterClassW(&wc);
    let h = CreateWindowExW(
        WS_EX_APPWINDOW | WS_EX_ACCEPTFILES,
        class.as_ptr(),
        wide(t("轻划 · 局域网传文件")).as_ptr(),
        WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
        0,
        0,
        1,
        1,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if h.is_null() {
        notice(t("无法创建传文件窗口。"));
        return;
    }
    WINDOW.store(h as usize, Ordering::Release);
    let corner = 2i32;
    DwmSetWindowAttribute(
        h,
        DWMWA_WINDOW_CORNER_PREFERENCE as _,
        (&corner as *const i32).cast(),
        4,
    );
    let mut ui = Panel::default();
    adjust(h, &mut ui, true);
    repaint(h, &mut ui);
    ShowWindow(h, SW_SHOWNORMAL);
    SetForegroundWindow(h);
    SetFocus(h);
    let Ok(first) = Helper::start(h) else {
        DestroyWindow(h);
        notice(t("无法打开传文件服务，请检查轻划的 kernel 目录。"));
        return;
    };
    let mut service = Some(first);
    let mut timer = false;
    let mut quit_after_cleanup = false;
    let mut msg = MSG::default();
    let mut pressed = None;
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        if msg.hwnd != h {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
            continue;
        }
        if service.is_none() {
            match msg.message {
                CLOSE | WM_CLOSE | CLOSE_APP => {
                    quit_after_cleanup = msg.message == CLOSE_APP;
                    break;
                }
                WM_KEYDOWN if msg.wParam as u16 == VK_ESCAPE => break,
                RELABEL => {
                    SetWindowTextW(h, wide(t("轻划 · 局域网传文件")).as_ptr());
                    ui.status = None;
                    continue;
                }
                RESTORED if IsIconic(h) == 0 => {
                    let Ok(new) = Helper::start(h) else {
                        notice(t("无法打开传文件服务，请检查轻划的 kernel 目录。"));
                        break;
                    };
                    service = Some(new);
                    ui.dead = false;
                    ui.waiting = true;
                    ui.state = Value::Null;
                    ui.status = None;
                }
                WM_DROPFILES => {
                    DragFinish(msg.wParam as HDROP);
                    continue;
                }
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                    continue;
                }
            }
        }
        let Some(helper) = &service else { continue };
        let mut action = None;
        match msg.message {
            MINIMIZED => {
                pressed = None;
                ui.hover = None;
            }
            RELABEL => {
                SetWindowTextW(h, wide(t("轻划 · 局域网传文件")).as_ptr());
                pressed = None;
                ui.hover = None;
                ui.status = None;
            }
            CHANGED | WM_TIMER => {
                let was = ui.active();
                let mut changed = false;
                loop {
                    match helper.events.try_recv() {
                        Ok(v) => {
                            ui.event(helper, v);
                            changed = true
                        }
                        Err(mpsc::TryRecvError::Disconnected) => {
                            if !ui.dead {
                                ui.disconnected();
                                changed = true
                            }
                            break;
                        }
                        Err(mpsc::TryRecvError::Empty) => break,
                    }
                }
                if ui.status.as_ref().is_some_and(|s| s.2 <= Instant::now()) {
                    ui.status = None;
                    changed = true
                }
                if !(changed || msg.message == WM_TIMER && ui.active()) {
                    continue;
                }
                if was != ui.active() {
                    pressed = None;
                    if IsIconic(h) == 0 {
                        adjust(h, &mut ui, false)
                    }
                }
            }
            RESCALE => {
                if IsIconic(h) == 0 {
                    adjust(h, &mut ui, false)
                }
            }
            RESTORED => {
                let ht = ui.z(if ui.active() { HEIGHT } else { view::COMPACT });
                if IsIconic(h) == 0 && (msg.lParam >> 16) as i32 != ht {
                    adjust(h, &mut ui, false)
                }
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => {
                let p = point(msg.lParam);
                let hit = ui.hit(p);
                if hit.is_some() {
                    SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                }
                if msg.message == WM_LBUTTONDOWN {
                    ui.focus = None;
                    pressed = hit;
                } else if msg.message == WM_LBUTTONUP {
                    if pressed.take() == hit {
                        action = hit
                    }
                } else if ui.hover == hit {
                    continue;
                }
                ui.hover = hit;
                TrackMouseEvent(&mut TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                });
            }
            WM_MOUSELEAVE => {
                pressed = None;
                ui.hover = None
            }
            WM_MOUSEWHEEL => {
                let delta = ui.wheel.delta((msg.wParam >> 16) as i16 as i32, 1);
                ui.scroll(delta)
            }
            WM_DROPFILES => ui.enqueue(helper, files::dropped(msg.wParam as HDROP)),
            WM_KEYDOWN => match msg.wParam as u16 {
                VK_ESCAPE => action = Some(Hit::Exit),
                VK_TAB => ui.tab(GetKeyState(VK_SHIFT as i32) < 0),
                VK_RETURN | VK_SPACE => {
                    action = ui
                        .focus
                        .or(Some(if ui.active() { Hit::Choose } else { Hit::Start }))
                }
                VK_UP => ui.scroll(-1),
                VK_DOWN => ui.scroll(1),
                0x4f if GetKeyState(VK_CONTROL as i32) < 0 => action = Some(Hit::Choose),
                _ => continue,
            },
            CLOSE | WM_CLOSE | CLOSE_APP => {
                if ui.active() && IsIconic(h) != 0 {
                    ShowWindow(h, SW_RESTORE);
                }
                action = Some(Hit::Exit);
            }
            _ => {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
                continue;
            }
        }
        if let Some(k) = action
            && ui.act(h, helper, k)
        {
            quit_after_cleanup = msg.message == CLOSE_APP;
            break;
        }
        let minimized = IsIconic(h) != 0;
        let refresh = !minimized && (ui.active() || ui.status.is_some());
        if refresh != timer {
            if refresh {
                timer = SetTimer(h, 1, 1000, None) != 0;
            } else {
                KillTimer(h, 1);
                timer = false;
            }
        }
        if minimized && ui.idle() {
            // Keep the taskbar window. The inactive Node process and its pipe
            // threads can go away, even when a share expired while minimized.
            let old = service.take();
            let _ = thread::Builder::new()
                .name("lan-idle".into())
                .spawn(move || drop(old));
        } else {
            repaint(h, &mut ui)
        }
    }
    WINDOW.store(0, Ordering::Release);
    KillTimer(h, 1);
    DestroyWindow(h);
    drop(service);
    if quit_after_cleanup {
        PostMessageW(HOST.load(Ordering::Relaxed) as HWND, QUIT, 0, 0);
    }
}

pub fn show() {
    if RUNNING.swap(true, Ordering::AcqRel) {
        let h = WINDOW.load(Ordering::Acquire) as HWND;
        if !h.is_null() {
            unsafe {
                if IsIconic(h) != 0 {
                    ShowWindowAsync(h, SW_RESTORE);
                }
                SetForegroundWindow(h);
            }
        }
        return;
    }
    if thread::Builder::new()
        .name("lan-transfer".into())
        .spawn(|| {
            #[cfg(test)]
            super::desktop_test::attach();
            unsafe { run() }
            WINDOW.store(0, Ordering::Release);
            RUNNING.store(false, Ordering::Release);
        })
        .is_err()
    {
        RUNNING.store(false, Ordering::Release);
        notice(t("暂时无法打开传文件窗口。"))
    }
}

#[test]
fn minimizing_cannot_retire_a_starting_or_active_transfer() {
    let mut ui = Panel::default();
    assert!(ui.idle());
    ui.waiting = true;
    assert!(!ui.idle());
    ui.waiting = false;
    ui.state = json!({"active":true});
    assert!(!ui.idle());
    ui.state = json!({"active":false});
    ui.queue.push_back("sample.txt".into());
    assert!(!ui.idle());
    ui.queue.clear();
    ui.sending = true;
    assert!(!ui.idle());
    ui.sending = false;
    assert!(ui.idle());
}
