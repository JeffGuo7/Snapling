//! Windows-owned inventory window. A manifest can only open it; the host owns
//! file selection, clipboard access, labels, comparison and explicit export.
pub(super) mod files;
mod view;
use super::*;
use core::{Book, Report, Result, Status};
use snapling::inventory as core;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{self, Receiver, TryRecvError},
    },
};
use windows_sys::Win32::UI::Controls::{EM_SETCUEBANNER, EM_SETLIMITTEXT, EM_SETSEL};

const W: i32 = 880;
const H: i32 = 618;
const PAGE: usize = 7;
const WATCH: usize = 88;
const TOAST: usize = 89;
const TITLE: &str = "库存核对";

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Pick {
    Sheet,
    Header,
    Sku,
    Qty,
}
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Action {
    Close,
    Demo,
    Swap,
    Clear,
    Open(usize),
    Paste(usize),
    Map(usize, Pick),
    Filter(Option<Status>),
    Details(usize),
    Previous,
    Next,
    Copy,
    Export,
}
struct Source {
    title: String,
    book: Arc<Book>,
}
enum Update {
    Loaded(Vec<(usize, Source)>),
    Report(Report),
    Saved,
    Copied(String),
}
#[derive(Default)]
struct Panel {
    sources: [Option<Source>; 2],
    demo: bool,
    report: Option<Arc<Report>>,
    filter: Option<Status>,
    query: String,
    selected: Vec<usize>,
    page: usize,
    regions: Vec<(RECT, Action)>,
    focus: Option<Action>,
    hover: Option<Action>,
    wheel: Wheel,
    task: Option<Receiver<Result<Update>>>,
    info: &'static str,
}
impl Panel {
    fn pages(&self) -> usize {
        self.selected.len().div_ceil(PAGE).max(1)
    }
    fn hit(&self, p: POINT) -> Option<Action> {
        self.regions
            .iter()
            .find(|(r, _)| contains(*r, p))
            .map(|i| i.1)
    }
    fn step(&mut self, reverse: bool) {
        let n = self.regions.len();
        if n == 0 {
            return;
        }
        let pos = self.regions.iter().position(|i| Some(i.1) == self.focus);
        let next = if reverse {
            (pos.unwrap_or(0) + n - 1) % n
        } else {
            pos.map_or(0, |i| (i + 1) % n)
        };
        self.focus = Some(self.regions[next].1);
        self.hover = None;
    }
    fn refresh(&mut self) {
        self.selected = self
            .report
            .as_ref()
            .map(|r| r.select(self.filter, &self.query))
            .unwrap_or_default();
        self.page = 0;
    }
    fn begin(
        &mut self,
        h: HWND,
        message: &'static str,
        job: impl FnOnce() -> Result<Update> + Send + 'static,
    ) -> Result<()> {
        let (tx, rx) = mpsc::channel();
        if unsafe { SetTimer(h, WATCH, 100, None) } == 0 {
            return Err("无法启动后台任务，请重试。");
        }
        let started = std::thread::Builder::new()
            .name("inventory".into())
            .spawn(move || {
                let _ = tx.send(job());
            });
        if started.is_err() {
            unsafe {
                KillTimer(h, WATCH);
            }
            return Err("无法启动后台任务，请重试。");
        }
        self.task = Some(rx);
        self.info = message;
        self.focus = None;
        self.hover = None;
        Ok(())
    }
    fn reconcile(&mut self, h: HWND) -> Result<()> {
        self.report = None;
        self.selected.clear();
        self.filter = None;
        self.page = 0;
        self.info = "";
        if let [Some(a), Some(b)] = &self.sources {
            if a.book.ready() && b.book.ready() {
                let (a, b) = (a.book.clone(), b.book.clone());
                return self.begin(h, "正在核对…", move || {
                    core::compare(&a, &b).map(Update::Report)
                });
            }
            self.info = "请为两张表分别选择货号列和数量列。";
        }
        Ok(())
    }
    unsafe fn finish(&mut self, h: HWND, edit: HWND) -> Result<bool> {
        let Some(rx) = &self.task else {
            return Ok(false);
        };
        let result = match rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return Ok(false),
            Err(_) => Err("后台任务失败，请重试。"),
        };
        KillTimer(h, WATCH);
        self.task = None;
        self.info = "";
        match result? {
            Update::Loaded(items) => {
                if self.demo {
                    self.sources = [None, None];
                    self.demo = false;
                }
                for (side, src) in items {
                    self.sources[side] = Some(src)
                }
                self.query.clear();
                SetWindowTextW(edit, wide("").as_ptr());
                self.reconcile(h)?;
            }
            Update::Report(r) => {
                self.report = Some(Arc::new(r));
                self.refresh();
            }
            Update::Copied(text) => {
                if !copy_text(h, &text) {
                    return Err("剪贴板被占用，请重试。");
                }
                self.info = "已复制";
                SetTimer(h, TOAST, 2200, None);
            }
            Update::Saved => {
                self.info = "工作簿已保存";
                SetTimer(h, TOAST, 2800, None);
            }
        }
        Ok(true)
    }
    fn load(&mut self, h: HWND, side: usize, paths: Vec<String>) -> Result<()> {
        if paths.is_empty() || paths.len() > 2 {
            return Err("请一次拖入一张或两张表格。");
        }
        let first = if paths.len() == 2 { 0 } else { side };
        self.begin(h, "正在读取表格…", move || {
            let mut list = Vec::new();
            for (i, path) in paths.into_iter().enumerate() {
                let path = PathBuf::from(path);
                files::local(&path)?;
                let title = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                list.push((
                    first + i,
                    Source {
                        title,
                        book: Arc::new(core::file(&path)?),
                    },
                ));
            }
            Ok(Update::Loaded(list))
        })
    }
    unsafe fn paste(&mut self, h: HWND, side: usize) -> Result<()> {
        if super::files::has_files() {
            let paths = super::files::paste(h).map_err(|_| "无法读取文件路径，请重新选择。")?;
            return self.load(h, side, paths);
        }
        let raw = files::clipboard(h)?;
        self.begin(h, "正在读取表格…", move || {
            let book = Arc::new(core::text(&raw)?);
            Ok(Update::Loaded(vec![(
                side,
                Source {
                    title: t("粘贴的表格").into(),
                    book,
                },
            )]))
        })
    }
    unsafe fn menu(&mut self, h: HWND, side: usize, field: Pick) -> Result<()> {
        let Some((area, _)) = self
            .regions
            .iter()
            .find(|i| i.1 == Action::Map(side, field))
        else {
            return Ok(());
        };
        let Some(source) = self.sources[side].as_mut() else {
            return Ok(());
        };
        let book = Arc::get_mut(&mut source.book).ok_or("后台任务失败，请重试。")?;
        let sheet = book.sheet();
        let map = book.map;
        let (list, selected): (Vec<String>, _) = match field {
            Pick::Sheet => (
                book.sheets.iter().map(|s| s.name.clone()).collect(),
                Some(book.active),
            ),
            Pick::Header => (
                std::iter::once(t("无表头").into())
                    .chain((0..sheet.count().min(12)).map(|i| sheet.preview(i)))
                    .collect(),
                Some(map.header.map_or(0, |i| i + 1)),
            ),
            Pick::Sku | Pick::Qty => (
                (0..sheet.width).map(|i| book.column(i)).collect(),
                if field == Pick::Sku { map.sku } else { map.qty },
            ),
        };
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return Err("无法打开窗口。");
        }
        for (i, item) in list.iter().enumerate() {
            let item = item.replace('&', "&&");
            AppendMenuW(
                menu,
                MF_STRING | if selected == Some(i) { MF_CHECKED } else { 0 },
                i + 1,
                wide(&item).as_ptr(),
            );
        }
        let mut pt = POINT {
            x: area.left,
            y: area.bottom,
        };
        ClientToScreen(h, &mut pt);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            h,
            null(),
        );
        DestroyMenu(menu);
        if cmd > 0 && (cmd as usize) <= list.len() {
            let index = cmd as usize - 1;
            match field {
                Pick::Sheet => book.select(index),
                Pick::Header => book.map.header = index.checked_sub(1),
                Pick::Sku => {
                    if map.qty == Some(index) {
                        book.map.qty = map.sku
                    }
                    book.map.sku = Some(index)
                }
                Pick::Qty => {
                    if map.sku == Some(index) {
                        book.map.sku = map.qty
                    }
                    book.map.qty = Some(index)
                }
            }
            self.reconcile(h)?;
        }
        Ok(())
    }
    unsafe fn act(&mut self, h: HWND, edit: HWND, action: Action) -> Result<()> {
        if self.task.is_some() {
            return Ok(());
        }
        self.info = "";
        KillTimer(h, TOAST);
        match action {
            Action::Demo => {
                if self.sources.iter().any(Option::is_some)
                    && !self.demo
                    && MessageBoxW(
                        h,
                        wide(t("用示例替换当前视图？原文件不会改变。")).as_ptr(),
                        wide(t(TITLE)).as_ptr(),
                        MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
                    ) != IDYES
                {
                    return Ok(());
                }
                self.sources = [
                    Some(Source {
                        title: "A.xlsx".into(),
                        book: Arc::new(core::text(
                            "SKU\tQty\nTS-001\t48\nBAG-09\t12\n00031\t8\nSOCK-2\t3\nSOCK-2\t5\nCUP-08\t20\nA-XL\t3\nTS-010\t16",
                        )?),
                    }),
                    Some(Source {
                        title: "B.xlsx".into(),
                        book: Arc::new(core::text(
                            "SKU\tQty\nBAG-09\t15\nTS-001\t45\n00047\t6\nSOCK-2\t8\nCUP-08\t20\nA-XL\t-1\nTS-010\t16",
                        )?),
                    }),
                ];
                self.demo = true;
                self.query.clear();
                SetWindowTextW(edit, wide("").as_ptr());
                self.reconcile(h)?;
            }
            Action::Swap => {
                self.sources.swap(0, 1);
                self.reconcile(h)?;
            }
            Action::Clear => {
                *self = Self::default();
                SetWindowTextW(edit, wide("").as_ptr());
            }
            Action::Open(side) => {
                if let Some(path) = files::choose(h, false)? {
                    self.load(h, side, vec![path.to_string_lossy().into_owned()])?
                }
            }
            Action::Paste(side) => self.paste(h, side)?,
            Action::Map(side, field) => self.menu(h, side, field)?,
            Action::Filter(s) => {
                self.filter = s;
                self.refresh()
            }
            Action::Details(i) => {
                if let Some(item) = self.report.as_ref().and_then(|r| r.items.get(i)) {
                    MessageBoxW(
                        h,
                        wide(&item.details()).as_ptr(),
                        wide(t(TITLE)).as_ptr(),
                        MB_OK | MB_TOPMOST,
                    );
                }
            }
            Action::Next => self.page = (self.page + 1).min(self.pages() - 1),
            Action::Previous => self.page = self.page.saturating_sub(1),
            Action::Copy | Action::Export if !self.selected.is_empty() => {
                if let Some(report) = self.report.clone() {
                    let selected = self.selected.clone();
                    if action == Action::Copy {
                        self.begin(h, "正在准备复制…", move || {
                            core::copy(&report, &selected).map(Update::Copied)
                        })?;
                    } else if let Some(path) = files::choose(h, true)? {
                        self.begin(h, "正在导出…", move || {
                            files::save(&path, &core::export(&report, &selected)?)?;
                            Ok(Update::Saved)
                        })?;
                    }
                }
            }
            _ => (),
        }
        Ok(())
    }
}

unsafe fn request_key(panel: &mut Panel, h: HWND, edit: HWND, msg: &MSG) -> Option<Action> {
    let key = msg.wParam as u16;
    let ctrl = GetKeyState(VK_CONTROL as _) < 0;
    let typing = msg.hwnd == edit;
    match key {
        VK_ESCAPE if typing => {
            SetFocus(h);
            SetWindowTextW(edit, wide("").as_ptr());
            None
        }
        VK_ESCAPE => Some(Action::Close),
        VK_F4 if GetKeyState(VK_MENU as _) < 0 => Some(Action::Close),
        VK_F if ctrl && panel.report.is_some() => {
            panel.focus = None;
            SetFocus(edit);
            SendMessageW(edit, EM_SETSEL, 0, -1);
            None
        }
        VK_TAB => {
            SetFocus(h);
            panel.step(GetKeyState(VK_SHIFT as _) < 0);
            None
        }
        VK_A if typing && ctrl => {
            SendMessageW(edit, EM_SETSEL, 0, -1);
            None
        }
        VK_RETURN if typing => {
            SetFocus(h);
            None
        }
        VK_S if ctrl => Some(Action::Export),
        VK_C if ctrl && !typing => Some(Action::Copy),
        VK_V | VK_O if ctrl && !typing => {
            let side = match panel.focus {
                Some(Action::Map(i, _) | Action::Paste(i) | Action::Open(i)) => i,
                _ => usize::from(!panel.demo && panel.sources[0].is_some()),
            };
            Some(if key == VK_V {
                Action::Paste(side)
            } else {
                Action::Open(side)
            })
        }
        VK_PRIOR => Some(Action::Previous),
        VK_NEXT => Some(Action::Next),
        VK_HOME if !typing => {
            panel.page = 0;
            None
        }
        VK_END if !typing => {
            panel.page = panel.pages() - 1;
            None
        }
        VK_RETURN | VK_SPACE if !typing && msg.lParam & (1 << 30) == 0 => panel.focus,
        _ => {
            TranslateMessage(msg);
            DispatchMessageW(msg);
            None
        }
    }
}
pub unsafe fn show(host: HWND) {
    let Some(sheet) = sheet::Sheet::new(host, t(TITLE), W, H) else {
        notice("无法打开窗口。");
        return;
    };
    let (h, dpi) = (sheet.hwnd, sheet.dpi);
    let z = |v| (v * dpi + 48) / 96;
    SetWindowLongPtrW(
        h,
        GWL_STYLE,
        GetWindowLongPtrW(h, GWL_STYLE) | WS_CLIPCHILDREN as isize,
    );
    let edit = CreateWindowExW(
        0,
        wide("EDIT").as_ptr(),
        null(),
        WS_CHILD | ES_AUTOHSCROLL as u32,
        z(719),
        z(233),
        z(129),
        z(22),
        h,
        61 as _,
        GetModuleHandleW(null()),
        null_mut(),
    );
    if edit.is_null() {
        notice("无法打开窗口。");
        return;
    }
    let font = CreateFontW(
        -z(14),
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
    SendMessageW(edit, WM_SETFONT, font as usize, 0);
    SendMessageW(edit, EM_SETLIMITTEXT, 100, 0);
    SendMessageW(
        edit,
        EM_SETCUEBANNER,
        1,
        wide(t("搜索货号")).as_ptr() as isize,
    );
    DragAcceptFiles(h, 1);
    let mut panel = Panel::default();
    let redraw = |p: &mut Panel| {
        let search = p.report.is_some() && p.task.is_none();
        if search != (IsWindowVisible(edit) != 0) {
            ShowWindow(edit, if search { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
        if let Some(surface) = p.paint(dpi) {
            sheet.present(surface);
        }
    };
    redraw(&mut panel);
    while let Some(msg) = sheet.next() {
        let mut action = None;
        let mut error = None;
        match msg.message {
            WM_TIMER if msg.hwnd == h && msg.wParam == WATCH => match panel.finish(h, edit) {
                Ok(false) => continue,
                Ok(true) => (),
                Err(e) => error = Some(e),
            },
            WM_TIMER if msg.hwnd == h && msg.wParam == TOAST => {
                KillTimer(h, TOAST);
                if panel.task.is_none() {
                    panel.info = "";
                }
            }
            bar::CHANGED if msg.hwnd == h => {
                let mut buf = [0u16; 101];
                let n = GetWindowTextW(edit, buf.as_mut_ptr(), 101);
                panel.query = String::from_utf16_lossy(&buf[..n as usize]);
                panel.refresh();
            }
            WM_DROPFILES if msg.hwnd == h => {
                let drop = msg.wParam as HDROP;
                let mut pt = POINT::default();
                DragQueryPoint(drop, &mut pt);
                let paths = super::files::dropped(drop);
                if panel.task.is_some() {
                    continue;
                }
                match paths {
                    Ok(items) => {
                        let side = if pt.y <= z(215) {
                            usize::from(pt.x >= z(W / 2))
                        } else {
                            usize::from(panel.sources[0].is_some() && !panel.demo)
                        };
                        error = panel.load(h, side, items).err();
                    }
                    Err(_) => error = Some("无法读取文件路径，请重新选择。"),
                }
            }
            WM_MOUSEWHEEL if msg.hwnd == h || msg.hwnd == edit => {
                if panel.task.is_some() {
                    continue;
                }
                let change = panel.wheel.delta((msg.wParam >> 16) as i16 as i32, 1);
                panel.page =
                    (panel.page as i32 + change).clamp(0, panel.pages() as i32 - 1) as usize;
            }
            WM_KEYDOWN | WM_SYSKEYDOWN if msg.hwnd == h || msg.hwnd == edit => {
                action = request_key(&mut panel, h, edit, &msg);
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN if msg.hwnd == h => {
                let pt = POINT {
                    x: msg.lParam as i16 as i32,
                    y: (msg.lParam >> 16) as i16 as i32,
                };
                let over = panel.hit(pt);
                if over.is_some() {
                    SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                }
                if msg.message == WM_MOUSEMOVE {
                    if panel.hover == over {
                        continue;
                    }
                    if panel.hover.is_none() {
                        TrackMouseEvent(&mut TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                            dwFlags: TME_LEAVE,
                            hwndTrack: h,
                            dwHoverTime: 0,
                        });
                    }
                    panel.hover = over;
                } else {
                    SetFocus(h);
                    panel.focus = None;
                    if over.is_none() && pt.y < z(62) {
                        ReleaseCapture();
                        SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION as _, 0);
                        continue;
                    }
                    if over.is_none()
                        && pt.x > z(686)
                        && pt.y >= z(222)
                        && pt.y < z(265)
                        && IsWindowVisible(edit) != 0
                    {
                        SetFocus(edit);
                    }
                    action = over;
                }
            }
            WM_MOUSELEAVE if msg.hwnd == h => panel.hover = None,
            WM_HOTKEY => continue,
            #[cfg(test)]
            desktop_test::DROP_PLUGINS if msg.hwnd == h => desktop_test::drop_plugins(h),
            _ => {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
                continue;
            }
        }
        if action == Some(Action::Close) {
            break;
        }
        if let Some(act) = action {
            error = panel.act(h, edit, act).err()
        }
        if let Some(e) = error {
            MessageBoxW(
                h,
                wide(t(e)).as_ptr(),
                wide(t(TITLE)).as_ptr(),
                MB_OK | MB_ICONINFORMATION,
            );
        }
        redraw(&mut panel);
    }
    DragAcceptFiles(h, 0);
    DestroyWindow(edit);
    if !font.is_null() {
        DeleteObject(font);
    }
}
