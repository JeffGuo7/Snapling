//! Native controls retain IME, password masking, tab order and accessible names.
//! Both dialogs share the same filtered list and the launcher's drawing primitives.
use super::*;
use snapling::provider::{ModelCatalog, PROVIDERS};
use std::cell::Cell;
use windows_sys::Win32::UI::Controls::{
    DRAWITEMSTRUCT, EM_EMPTYUNDOBUFFER, EM_SETCUEBANNER, EM_SETLIMITTEXT, ODS_FOCUS, ODS_SELECTED,
};

#[path = "settings_tasks.rs"]
mod tasks;
use tasks::{Reply, Tasks};

const LIST: i32 = 110;
const MODEL: i32 = 111;
const KEY: i32 = 112;
const CLEAR: i32 = 115;
const OCR: i32 = 116;
const SEARCH: i32 = 117;
const CLOSE: i32 = 118;
const TEST: i32 = 119;
const PICK: u32 = WM_APP + 37;
const CHECK_FOCUS: u32 = WM_APP + 38;
const FINISHED: u32 = WM_APP + 39;
const WIDTH: i32 = 660;
const HEIGHT: i32 = 480;
const SIDE: i32 = 214;
const LEFT: i32 = 242;
const FIELD: i32 = 390;
const LINE: u32 = color(0xd7e1e6);
const ERROR: u32 = color(0xa34439);
const OCR_NAMES: [&str; 4] = [
    "自动（仅本机）",
    "Windows 文字识别",
    "Tesseract（需安装）",
    "视觉模型（每次发送前确认）",
];

// Resource numbers follow the same manifest as build.rs, independent of list filtering.
fn brand_icon(id: &str) -> Option<u16> {
    include_str!("../../../assets/brands.txt")
        .lines()
        .position(|line| line.split_ascii_whitespace().skip(1).any(|name| name == id))
        .map(|i| 10 + i as u16)
}

#[derive(Default, Clone, Copy, Eq, PartialEq)]
enum Credential {
    #[default]
    Unchecked,
    Pending,
    Present,
    Missing,
}

#[derive(Default, Clone, Eq, PartialEq)]
enum Probe {
    #[default]
    Idle,
    Testing,
    Passed,
    Failed(String),
}

// Child controls paint their own contents. Reuse the rest of the panel when
// the chooser closes or a window is exposed, without caching input or key text.
#[derive(PartialEq)]
struct Background {
    service: usize,
    credential: Credential,
    probe: Probe,
    typed: bool,
    vision: bool,
    ocr: OcrMode,
    search_focus: bool,
    key_focus: bool,
    empty: bool,
}
#[derive(Default)]
struct Form {
    catalog: ModelCatalog,
    services: Vec<Service>,
    popup: Cell<HWND>,
    listed_service: Cell<Option<usize>>,
    hover: Cell<Option<(HWND, usize)>>,
    row_frame: Cell<Option<Surface>>,
    field_frame: Cell<Option<Surface>>,
    main_frame: Cell<Option<(Background, Surface)>>,
    picker_frame: Cell<Option<(Background, Surface)>>,
    selected: Cell<usize>,
    ocr: Cell<OcrMode>,
    tasks: OnceCell<Tasks>,
    probe: RefCell<Probe>,
    installed: bool,
    vision: Cell<bool>,
    dpi: Cell<i32>,
    font: EditorFont,
}
struct Service {
    names: Vec<String>,
    search: Vec<String>,
    model: Cell<usize>,
    credential: Cell<Credential>,
}
#[derive(Default)]
struct EditorFont(Cell<HFONT>);
impl Drop for EditorFont {
    fn drop(&mut self) {
        unsafe {
            if !self.0.get().is_null() {
                DeleteObject(self.0.get());
            }
        }
    }
}
impl Form {
    fn picker(&self, h: HWND) -> bool {
        h == self.popup.get()
    }

    fn service(&self) -> &Service {
        &self.services[self.selected.get()]
    }
    fn listed(&self) -> &Service {
        &self.services[self.listed_service.get().unwrap_or(self.selected.get())]
    }
    fn z(&self, x: i32) -> i32 {
        (x * self.dpi.get() + 48) / 96
    }
    fn area(&self, x: i32, y: i32, w: i32, h: i32) -> RECT {
        rect(
            self.z(x),
            self.z(y),
            self.z(x + w) - self.z(x),
            self.z(y + h) - self.z(y),
        )
    }
    fn provider(&self) -> &str {
        &PROVIDERS[self.selected.get()].id
    }
    unsafe fn choice(&self, h: HWND) -> Choice {
        Choice {
            provider: self.provider().to_owned(),
            model: value(h, MODEL),
            ocr: self.ocr.get(),
        }
    }
    unsafe fn update_model(&self, h: HWND, name: &str) {
        SetDlgItemTextW(h, MODEL, wide(name).as_ptr());
        self.vision
            .set(self.catalog.supports_image(self.provider(), name));
        if !self.vision.get() && self.ocr.get() == OcrMode::Vision {
            self.ocr.set(OcrMode::Auto);
        }
        self.update_ocr(h);
    }
    unsafe fn update_ocr(&self, h: HWND) {
        self.cancel_test(h);
        let mode = OcrMode::ALL
            .iter()
            .position(|v| *v == self.ocr.get())
            .unwrap_or_default();
        SetDlgItemTextW(h, OCR, wide(OCR_NAMES[mode]).as_ptr());
        InvalidateRect(h, null(), 0);
    }
    unsafe fn refresh(&self, h: HWND) {
        let offline = self.provider() == "offline";
        let service = self.service();
        // Never carry draft keys or the edit's undo history across providers.
        self.erase_input(h);
        if !offline && service.credential.get() == Credential::Unchecked {
            let worker = self.tasks.get_or_init(|| Tasks::start(h));
            service
                .credential
                .set(if worker.check(self.selected.get()) {
                    Credential::Pending
                } else {
                    Credential::Missing
                });
        }
        let names = &service.names;
        let model = names.get(service.model.get());
        self.update_model(h, model.map(String::as_str).unwrap_or("未找到模型"));
        EnableWindow(GetDlgItem(h, MODEL), (names.len() > 1) as _);
        for control in [KEY, TEST] {
            ShowWindow(
                GetDlgItem(h, control),
                if offline { SW_HIDE } else { SW_SHOW },
            );
        }
        self.show_credential(h);
    }
    unsafe fn erase_input(&self, h: HWND) {
        SetDlgItemTextW(h, KEY, wide("").as_ptr());
        SendDlgItemMessageW(h, KEY, EM_EMPTYUNDOBUFFER, 0, 0);
    }
    unsafe fn show_credential(&self, h: HWND) {
        let status = self.service().credential.get();
        ShowWindow(
            GetDlgItem(h, CLEAR),
            if status == Credential::Present {
                SW_SHOW
            } else {
                SW_HIDE
            },
        );
        let cue = match status {
            Credential::Present => "留空沿用原密钥，输入可替换",
            Credential::Pending => "正在检查本机密钥，也可直接粘贴",
            _ => "粘贴此服务商的 API 密钥",
        };
        SendDlgItemMessageW(h, KEY, EM_SETCUEBANNER, 1, wide(cue).as_ptr() as _);
        InvalidateRect(h, null(), 0);
    }
    unsafe fn cancel_test(&self, h: HWND) {
        if let Some(tasks) = self.tasks.get() {
            tasks.cancel();
        }
        if *self.probe.borrow() != Probe::Idle {
            self.show_probe(h, Probe::Idle);
        }
    }
    unsafe fn show_probe(&self, h: HWND, probe: Probe) {
        let label = match probe {
            Probe::Testing => "测试中…",
            Probe::Failed(_) => "重新测试",
            _ => "测试连接",
        };
        let running = probe == Probe::Testing;
        self.probe.replace(probe);
        SetDlgItemTextW(h, TEST, wide(label).as_ptr());
        EnableWindow(GetDlgItem(h, TEST), (!running) as _);
        InvalidateRect(h, null(), 0);
    }
    unsafe fn start_test(&self, h: HWND) {
        if self.provider() == "offline" || *self.probe.borrow() == Probe::Testing {
            return;
        }
        if self.service().names.is_empty() {
            self.show_probe(h, Probe::Failed(KERNEL_ERROR.into()));
            return;
        }
        let choice = self.choice(h);
        if self
            .tasks
            .get()
            .is_some_and(|t| t.test(choice, value(h, KEY)))
        {
            self.show_probe(h, Probe::Testing);
        } else {
            self.show_probe(
                h,
                Probe::Failed("无法启动测试，请重新打开模型设置。".into()),
            );
        }
    }
    unsafe fn finish(&self, h: HWND) {
        let Some(tasks) = self.tasks.get() else {
            return;
        };
        while let Some(reply) = tasks.next() {
            match reply {
                Reply::Presence(index, present) => {
                    let status = &self.services[index].credential;
                    if status.get() == Credential::Pending {
                        status.set(if present {
                            Credential::Present
                        } else {
                            Credential::Missing
                        });
                        if index == self.selected.get() {
                            self.show_credential(h);
                        }
                    }
                }
                Reply::Tested(Ok(())) => self.show_probe(h, Probe::Passed),
                Reply::Tested(Err(message)) => self.show_probe(h, Probe::Failed(message)),
            }
        }
    }
    unsafe fn filter(&self, h: HWND) {
        let q = value(h, SEARCH).to_lowercase();
        let list = GetDlgItem(h, LIST);
        let had_rows = SendMessageW(list, LB_GETCOUNT, 0, 0) > 0;
        let selected = if self.picker(h) {
            self.listed().model.get()
        } else {
            self.selected.get()
        };
        SendMessageW(list, WM_SETREDRAW, 0, 0);
        SendMessageW(list, LB_RESETCONTENT, 0, 0);
        let mut chosen = None;
        let mut add = |i: usize, name: &str| {
            let row = SendMessageW(list, LB_ADDSTRING, 0, wide(name).as_ptr() as _);
            if row >= 0 {
                SendMessageW(list, LB_SETITEMDATA, row as _, i as _);
                if i == selected {
                    chosen = Some(row);
                }
            }
        };
        if self.picker(h) {
            let items = self.listed();
            for (i, name) in items.names.iter().enumerate() {
                if items.search[i].contains(&q) {
                    add(i, name)
                }
            }
        } else {
            for (i, p) in PROVIDERS.iter().enumerate() {
                if p.matches(&q) {
                    add(i, &p.name)
                }
            }
        }
        if let Some(row) = chosen.or_else(|| self.picker(h).then_some(0)) {
            SendMessageW(list, LB_SETCURSEL, row as _, 0);
        }
        let any = SendMessageW(list, LB_GETCOUNT, 0, 0) > 0;
        SendMessageW(list, WM_SETREDRAW, 1, 0);
        // WM_SETREDRAW(TRUE) can set WS_VISIBLE even on an empty list.
        if !any || !had_rows {
            ShowWindow(list, if any { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
        self.hover.set(None);
        InvalidateRect(list, null(), 0);
        if any != had_rows {
            InvalidateRect(h, null(), 0);
        }
    }
    unsafe fn select(&self, h: HWND, first: bool) {
        let mut row = SendDlgItemMessageW(h, LIST, LB_GETCURSEL, 0, 0);
        if first && row < 0 {
            row = SendDlgItemMessageW(h, LIST, LB_SETCURSEL, 0, 0);
        }
        if row < 0 {
            return;
        }
        let index = SendDlgItemMessageW(h, LIST, LB_GETITEMDATA, row as _, 0) as usize;
        if self.picker(h) {
            if IsWindowVisible(h) != 0
                && let Some(model) = self.listed().names.get(index)
            {
                let parent = GetParent(h);
                self.listed().model.set(index);
                self.dismiss(true);
                self.update_model(parent, model);
            }
        } else if index < PROVIDERS.len() && index != self.selected.replace(index) {
            self.dismiss(false);
            self.refresh(h);
        }
    }
    unsafe fn expanded(&self) -> bool {
        !self.popup.get().is_null() && IsWindowVisible(self.popup.get()) != 0
    }
    unsafe fn dismiss(&self, restore: bool) {
        let popup = self.popup.get();
        if self.expanded() {
            ShowWindow(popup, SW_HIDE);
            self.hover.set(None);
            let model = GetDlgItem(GetParent(popup), MODEL);
            if restore && GetFocus() != model {
                // The owner-drawn button repaints on focus, including its arrow.
                SetFocus(model);
            } else {
                InvalidateRect(model, null(), 0);
            }
        }
    }
    // A single child dialog shares this form's lifetime. The owner stays clickable.
    unsafe fn picker_open(&self, h: HWND) {
        if self.expanded() {
            self.dismiss(true);
            return;
        }
        if self.service().names.len() < 2 {
            return;
        }
        if self.popup.get().is_null() {
            let handle = CreateDialogParamW(
                GetModuleHandleW(null()),
                102 as _,
                h,
                Some(dialog),
                self as *const _ as isize,
            );
            if handle.is_null() {
                notice("无法打开模型列表。");
                return;
            }
        }
        let popup = self.popup.get();
        let changed =
            self.listed_service.replace(Some(self.selected.get())) != Some(self.selected.get());
        let items = self.listed();
        if changed {
            self.layout_picker(popup);
            let hint = format!("搜索模型名称（共 {} 个）", items.names.len());
            SendDlgItemMessageW(popup, SEARCH, EM_SETCUEBANNER, 1, wide(&hint).as_ptr() as _);
        }
        if GetWindowTextLengthW(GetDlgItem(popup, SEARCH)) > 0 {
            SetDlgItemTextW(popup, SEARCH, wide("").as_ptr());
        } else if changed {
            self.filter(popup);
        } else {
            SendDlgItemMessageW(popup, LIST, LB_SETCURSEL, items.model.get(), 0);
        }
        ShowWindow(popup, SW_SHOWNOACTIVATE);
        InvalidateRect(GetDlgItem(h, MODEL), null(), 0);
        SetFocus(GetDlgItem(popup, SEARCH));
    }

    unsafe fn layout_picker(&self, h: HWND) {
        let z = |v| self.z(v);
        let rows = self.listed().names.len().min(6) as i32;
        SetWindowPos(
            h,
            HWND_TOP,
            z(LEFT),
            z(137),
            z(FIELD),
            z(64 + 30 * rows),
            SWP_NOACTIVATE,
        );
        MoveWindow(GetDlgItem(h, SEARCH), z(40), z(17), z(330), z(21), 0);
        MoveWindow(
            GetDlgItem(h, LIST),
            z(6),
            z(54),
            z(FIELD - 12),
            z(30) * rows,
            0,
        );
        SendDlgItemMessageW(h, SEARCH, WM_SETFONT, self.font.0.get() as _, 0);
        SendDlgItemMessageW(h, LIST, LB_SETITEMHEIGHT, 0, z(30) as _);
    }
    unsafe fn ocr_menu(&self, h: HWND) {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        for (i, mode) in OcrMode::ALL.iter().enumerate() {
            let mut flags = MF_STRING;
            if *mode == self.ocr.get() {
                flags |= MF_CHECKED
            }
            if *mode == OcrMode::Vision && !self.vision.get() {
                flags |= MF_GRAYED
            }
            AppendMenuW(menu, flags, i + 1, wide(OCR_NAMES[i]).as_ptr());
        }
        let mut r = RECT::default();
        GetWindowRect(GetDlgItem(h, OCR), &mut r);
        let result = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY,
            r.left,
            r.bottom,
            0,
            h,
            null(),
        );
        DestroyMenu(menu);
        if result > 0 {
            self.ocr.set(OcrMode::ALL[result as usize - 1]);
            self.update_ocr(h);
        }
    }
    unsafe fn open(&self, parent: HWND) -> isize {
        DialogBoxParamW(
            GetModuleHandleW(null()),
            101 as _,
            parent,
            Some(dialog),
            self as *const _ as isize,
        )
    }
    unsafe fn layout(&self, h: HWND, origin: POINT) {
        let monitor = MonitorFromPoint(origin, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        GetMonitorInfoW(monitor, &mut info);
        let work = info.rcWork;
        let (mut dpi, mut dy) = (96, 96);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dy);
        let max_dpi = ((work.right - work.left - 12) * 96 / WIDTH)
            .min((work.bottom - work.top - 12) * 96 / HEIGHT);
        self.dpi.set((dpi as i32).min(max_dpi).max(60));
        let z = |v| self.z(v);
        let w = z(WIDTH);
        let height = z(HEIGHT);
        let x = (work.left + work.right - w) / 2;
        let y = (work.top + work.bottom - height) / 2;
        SetWindowPos(
            h,
            null_mut(),
            x.max(work.left).min(work.right - w),
            y.max(work.top).min(work.bottom - height),
            w,
            height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let place = |id, x, y, w, height| {
            MoveWindow(GetDlgItem(h, id), z(x), z(y), z(w), z(height), 1);
        };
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
            wide("Microsoft YaHei UI").as_ptr(),
        );
        let previous = self.font.0.replace(font);
        SendDlgItemMessageW(h, SEARCH, WM_SETFONT, font as _, 0);
        place(SEARCH, 45, 69, 140, 21);
        place(LIST, 9, 108, SIDE - 18, 10 * 36);
        place(MODEL, LEFT, 96, FIELD, 38);
        place(KEY, LEFT + 12, 181, FIELD - 24, 21);
        place(CLEAR, LEFT + 310, 143, 80, 26);
        place(OCR, LEFT, 248, FIELD, 38);
        place(CLOSE, WIDTH - 48, 15, 32, 32);
        place(TEST, LEFT, 425, 96, 36);
        place(IDCANCEL, WIDTH - 212, 425, 80, 36);
        place(IDOK, WIDTH - 120, 425, 92, 36);
        SendDlgItemMessageW(h, KEY, WM_SETFONT, font as _, 0);
        if !self.popup.get().is_null() {
            self.layout_picker(self.popup.get());
        }
        if !previous.is_null() {
            DeleteObject(previous);
        }
        SendDlgItemMessageW(h, LIST, LB_SETITEMHEIGHT, 0, z(36) as _);
    }
    unsafe fn paint(&self, h: HWND, dc: HDC) {
        let mut bounds = RECT::default();
        GetClientRect(h, &mut bounds);
        let frame = if self.picker(h) {
            &self.picker_frame
        } else {
            &self.main_frame
        };
        let focus = GetFocus();
        let state = Background {
            service: self.selected.get(),
            credential: self.service().credential.get(),
            probe: self.probe.borrow().clone(),
            typed: !self.picker(h) && GetWindowTextLengthW(GetDlgItem(h, KEY)) > 0,
            vision: self.vision.get(),
            ocr: self.ocr.get(),
            search_focus: focus == GetDlgItem(h, SEARCH),
            key_focus: !self.picker(h) && focus == GetDlgItem(h, KEY),
            empty: SendDlgItemMessageW(h, LIST, LB_GETCOUNT, 0, 0) == 0,
        };
        let s = match frame.take() {
            Some((last, s)) if s.w == bounds.right && s.h == bounds.bottom => {
                if state == last {
                    BitBlt(dc, 0, 0, s.w, s.h, s.dc, 0, 0, SRCCOPY);
                    frame.set(Some((last, s)));
                    return;
                }
                s
            }
            _ => match Surface::new(bounds.right, bounds.bottom, None) {
                Some(s) => s,
                None => return,
            },
        };
        let z = |x| self.z(x);
        let area = |x, y, w, h| self.area(x, y, w, h);
        let line = |text: &str, r, size, ink, bold| {
            s.text(
                text,
                r,
                z(size),
                bold,
                ink,
                DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
            );
        };
        let outline = |r: RECT, focus: bool| {
            s.rounded(r, z(8), if focus { TEAL } else { LINE });
            let mut inner = r;
            InflateRect(&mut inner, -1, -1);
            s.rounded(inner, z(8) - 1, WHITE);
        };
        s.fill(bounds, WHITE);
        if !self.picker(h) {
            let id = self.provider();
            let offline = id == "offline";
            s.fill(area(0, 0, SIDE, HEIGHT), SOFT);
            s.fill(rect(z(SIDE), 0, 1, bounds.bottom), HAIRLINE);
            s.icon(1, z(20), z(18), z(28));
            line("模型设置", area(58, 15, 134, 34), 17, DARK, true);
            line(
                &PROVIDERS[self.selected.get()].name,
                area(LEFT, 15, 320, 35),
                20,
                DARK,
                true,
            );
            line("模型", area(LEFT, 66, 94, 26), 14, DARK, true);
            line(
                "划词、输入和截图翻译共用",
                area(LEFT + 42, 66, 254, 26),
                12,
                MUTED,
                false,
            );
            if !offline {
                let (text, bg, ink) = if self.vision.get() {
                    ("支持图片", MINT, TEAL)
                } else {
                    ("仅文字", SOFT, MUTED)
                };
                let badge = area(LEFT + FIELD - 70, 68, 70, 22);
                s.rounded(badge, z(6), bg);
                s.label(text, badge, z(12), ink, false);
            }
            if offline {
                line("离线组件", area(LEFT, 143, 150, 26), 14, DARK, true);
                line(
                    if self.installed {
                        "已安装，可断网使用"
                    } else {
                        "未安装，请从 GitHub 下载离线组件"
                    },
                    area(LEFT, 172, FIELD, 38),
                    14,
                    MUTED,
                    false,
                );
            } else {
                line("API 密钥", area(LEFT, 143, 90, 26), 14, DARK, true);
                let hint = match (state.typed, state.credential) {
                    (true, Credential::Present) => "保存后替换本机密钥",
                    (true, _) => "尚未保存，切换服务商将清空",
                    (_, Credential::Present) => "已保存在本机",
                    (_, Credential::Pending) => "正在检查本机密钥…",
                    _ => "仅保存在本机",
                };
                line(hint, area(LEFT + 74, 143, 228, 26), 12, MUTED, false);
                outline(area(LEFT, 172, FIELD, 38), GetFocus() == GetDlgItem(h, KEY));
            }
            line("截图识别", area(LEFT, 219, 100, 26), 14, DARK, true);
            let (first, second) = if offline {
                ("文字和截图均在本机处理。", "中英双向翻译，无需 API 密钥。")
            } else {
                (
                    if state.ocr == OcrMode::Vision {
                        "文字发送原文，截图选区逐次确认后才发送。"
                    } else {
                        "截图在本机识别，仅将文字发送给当前服务。"
                    },
                    "测试只翻译 Hello，不保存设置。在线调用可能计费。",
                )
            };
            s.rounded(area(LEFT, 304, FIELD, 62), z(9), color(0xf1f8f7));
            let shield = [
                (0, 0),
                (7, -3),
                (14, 0),
                (14, 6),
                (12, 10),
                (7, 14),
                (2, 10),
                (0, 6),
                (0, 0),
            ];
            s.stroke(
                &shield.map(|(x, y)| (z(LEFT + 15 + x), z(323 + y))),
                z(1).max(1),
                TEAL,
            );
            s.stroke(
                &[
                    (z(LEFT + 19), z(328)),
                    (z(LEFT + 21), z(330)),
                    (z(LEFT + 25), z(326)),
                ],
                z(1).max(1),
                TEAL,
            );
            line(
                first,
                area(LEFT + 42, 313, FIELD - 46, 22),
                13,
                color(0x305a55),
                false,
            );
            line(
                second,
                area(LEFT + 42, 335, FIELD - 46, 22),
                13,
                MUTED,
                false,
            );
            s.fill(rect(z(SIDE), z(408), bounds.right - z(SIDE), 1), HAIRLINE);
            if !offline {
                let (message, ink) = match &state.probe {
                    Probe::Testing => ("正在请求当前模型，修改配置会停止测试。", MUTED),
                    Probe::Passed => ("文字测试通过，尚未验证截图识别。", TEAL),
                    Probe::Failed(error) => (error.as_str(), ERROR),
                    Probe::Idle
                        if id.starts_with("opencode")
                            || id.contains("coding")
                            || id.contains("token-plan") =>
                    {
                        ("请确认套餐支持当前用途。", MUTED)
                    }
                    Probe::Idle => ("保存后，新的翻译请求将使用此配置。", MUTED),
                };
                line(message, area(LEFT, 370, FIELD, 32), 13, ink, false);
            }
        }
        let (x, y, w) = if self.picker(h) {
            (10, 9, FIELD - 20)
        } else {
            (16, 61, SIDE - 32)
        };
        outline(area(x, y, w, 36), GetFocus() == GetDlgItem(h, SEARCH));
        let lens: Vec<_> = (0..=18)
            .map(|n| {
                let a = n as f32 * std::f32::consts::TAU / 18.;
                (
                    z(x + 15) + (z(5) as f32 * a.cos()).round() as i32,
                    z(y + 17) + (z(5) as f32 * a.sin()).round() as i32,
                )
            })
            .collect();
        s.stroke(&lens, z(1).max(1), MUTED);
        s.stroke(
            &[(z(x + 19), z(y + 21)), (z(x + 23), z(y + 25))],
            z(1).max(1),
            MUTED,
        );
        if state.empty {
            s.label("没有匹配项", area(x, y + 44, w, 42), z(13), MUTED, false);
        }
        s.border(bounds, LINE);
        BitBlt(dc, 0, 0, bounds.right, bounds.bottom, s.dc, 0, 0, SRCCOPY);
        frame.set(Some((state, s)));
    }

    unsafe fn draw(&self, h: HWND, d: &DRAWITEMSTRUCT) {
        let r = d.rcItem;
        let (w, height) = (r.right - r.left, r.bottom - r.top);
        let id = d.CtlID as i32;
        let frame = match id {
            LIST => Some(&self.row_frame),
            MODEL | OCR => Some(&self.field_frame),
            _ => None,
        };
        let Some(s) = frame
            .and_then(Cell::take)
            .filter(|s| s.w == w && s.h == height)
            .or_else(|| Surface::new(w, height, None))
        else {
            return;
        };
        let z = |x| self.z(x);
        let all = rect(0, 0, w, height);
        s.fill(
            all,
            if id == LIST && !self.picker(h) {
                SOFT
            } else {
                WHITE
            },
        );
        let focus = d.itemState & ODS_FOCUS != 0;
        let pressed = d.itemState & ODS_SELECTED != 0;
        if id == LIST {
            if d.itemID == u32::MAX {
                return;
            }
            let i = d.itemData;
            let label = if self.picker(h) {
                self.listed().names.get(i)
            } else {
                PROVIDERS.get(i).map(|p| &p.name)
            };
            let Some(text) = label else { return };
            // WM_DRAWITEM runs before LBN_SELCHANGE. Use the native selection immediately.
            let active = pressed;
            let hovered = self.hover.get() == Some((d.hwndItem, d.itemID as usize));
            if active || hovered {
                s.rounded(
                    rect(0, z(1), w, height - z(2)),
                    z(7),
                    if active {
                        color(0xdaf1ec)
                    } else {
                        color(0xeaf4f2)
                    },
                );
            }
            let offset = if self.picker(h) {
                z(10)
            } else {
                let size = z(20);
                let x = z(11);
                let y = (height - size) / 2;
                if let Some(icon) = brand_icon(&PROVIDERS[i].id) {
                    s.icon(icon, x, y, size);
                } else {
                    // Local translation has no external provider.
                    s.rounded(rect(x, y + z(2), size, z(13)), z(3), TEAL);
                    s.rounded(rect(x + z(2), y + z(4), size - 2 * z(2), z(9)), z(1), WHITE);
                    s.fill(rect(x + z(9), y + z(15), z(2), z(2)), TEAL);
                    s.rounded(rect(x + z(4), y + z(17), z(12), z(2)), z(1), TEAL);
                }
                z(41)
            };
            s.text(
                text,
                rect(offset, 0, w - offset - z(5), height),
                z(13),
                active,
                if active { TEAL } else { DARK },
                DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        } else if id == MODEL || id == OCR {
            let enabled = IsWindowEnabled(d.hwndItem) != 0;
            let expanded = id == MODEL && self.expanded();
            s.rounded(
                all,
                z(8),
                if focus || pressed || expanded {
                    TEAL
                } else {
                    LINE
                },
            );
            s.rounded(
                rect(1, 1, w - 2, height - 2),
                z(8) - 1,
                if pressed || !enabled { SOFT } else { WHITE },
            );
            s.text(
                &value(h, id),
                rect(z(12), 0, w - z(46), height),
                z(14),
                false,
                DARK,
                DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
            );
            if enabled {
                let (cx, cy) = (w - z(20), height / 2);
                let dy = if expanded { -z(2) } else { z(2) };
                s.stroke(
                    &[(cx - z(4), cy - dy), (cx, cy + dy), (cx + z(4), cy - dy)],
                    z(2),
                    MUTED,
                );
            }
        } else if id == CLOSE {
            s.close_button(&mut Controls::default(), all);
        } else {
            let primary = id == IDOK;
            if primary || focus || pressed || id == IDCANCEL || id == TEST {
                s.rounded(
                    all,
                    z(8),
                    if primary {
                        if pressed { color(0x055e57) } else { TEAL }
                    } else if pressed || id == TEST {
                        MINT
                    } else {
                        SOFT
                    },
                );
            }
            s.label(
                &value(h, id),
                all,
                z(if id == CLEAR { 12 } else { 14 }),
                if primary {
                    WHITE
                } else if id == CLEAR {
                    ERROR
                } else if id == TEST {
                    if IsWindowEnabled(d.hwndItem) != 0 {
                        TEAL
                    } else {
                        MUTED
                    }
                } else {
                    DARK
                },
                primary,
            );
        }
        if focus && id != LIST && id != MODEL && id != OCR {
            let mut inside = all;
            InflateRect(&mut inside, -z(4), -z(4));
            DrawFocusRect(s.dc, &inside);
        }
        BitBlt(d.hDC, r.left, r.top, w, height, s.dc, 0, 0, SRCCOPY);
        if let Some(frame) = frame {
            frame.set(Some(s));
        }
    }
}

unsafe extern "system" fn control(
    h: HWND,
    m: u32,
    w: usize,
    l: isize,
    id: usize,
    picker: usize,
) -> isize {
    let parent = GetParent(h);
    if id == LIST as usize
        && matches!(m, WM_MOUSEMOVE | WM_MOUSELEAVE | WM_MOUSEWHEEL | WM_VSCROLL)
        && let Some(form) = (GetWindowLongPtrW(parent, GWLP_USERDATA) as *const Form).as_ref()
    {
        let next = if m == WM_MOUSEMOVE {
            let row = SendMessageW(h, LB_ITEMFROMPOINT, 0, l);
            (row >> 16 == 0).then_some((h, row as usize))
        } else {
            None
        };
        let old = form.hover.replace(next);
        if next != old {
            if next.is_some() && old.is_none_or(|(list, _)| list != h) {
                TrackMouseEvent(&mut TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                });
            }
            for (list, row) in [old, next].into_iter().flatten() {
                let mut r = RECT::default();
                if SendMessageW(list, LB_GETITEMRECT, row, &mut r as *mut _ as _) >= 0 {
                    InvalidateRect(list, &r, 0);
                }
            }
        }
    }
    if picker == 1 {
        match m {
            WM_KILLFOCUS => {
                PostMessageW(parent, CHECK_FOCUS, 0, 0);
            }
            WM_GETDLGCODE if w == VK_ESCAPE as usize => return DLGC_WANTMESSAGE as _,
            WM_KEYDOWN if w == VK_ESCAPE as usize => {
                PostMessageW(parent, WM_CLOSE, 0, 0);
                return 0;
            }
            _ => {}
        }
    }
    if m == WM_GETDLGCODE
        && (w == VK_RETURN as usize || w == VK_UP as usize || w == VK_DOWN as usize)
    {
        return DLGC_WANTMESSAGE as _;
    }
    if m == WM_KEYDOWN {
        if w == VK_RETURN as usize {
            PostMessageW(parent, PICK, 1, 0);
            return 0;
        }
        if id == SEARCH as usize && (w == VK_UP as usize || w == VK_DOWN as usize) {
            let list = GetDlgItem(parent, LIST);
            if IsWindowVisible(list) != 0 {
                SetFocus(list);
                if SendMessageW(list, LB_GETCURSEL, 0, 0) < 0 {
                    SendMessageW(list, LB_SETCURSEL, 0, 0);
                    if picker == 0 {
                        PostMessageW(parent, PICK, 0, 0);
                    }
                } else {
                    SendMessageW(list, m, w, l);
                }
            }
            return 0;
        }
    }
    if m == WM_LBUTTONUP && picker == 1 && id == LIST as usize {
        let hit = SendMessageW(h, LB_ITEMFROMPOINT, 0, l);
        if hit >> 16 == 0 && hit == SendMessageW(h, LB_GETCURSEL, 0, 0) {
            PostMessageW(parent, PICK, 0, 0);
        }
    }
    DefSubclassProc(h, m, w, l)
}

unsafe extern "system" fn dialog(h: HWND, m: u32, w: usize, l: isize) -> isize {
    if m == WM_INITDIALOG {
        SetWindowLongPtrW(h, GWLP_USERDATA, l);
    }
    // DialogBoxParamW is synchronous. The caller owns Form until EndDialog returns.
    let Some(form) = (GetWindowLongPtrW(h, GWLP_USERDATA) as *const Form).as_ref() else {
        return 0;
    };
    if m == WM_INITDIALOG && GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_CHILD != 0 {
        form.popup.set(h);
    }
    let picker = form.picker(h);
    match m {
        WM_INITDIALOG => {
            for id in [SEARCH, LIST] {
                let child = GetDlgItem(h, id);
                SetWindowSubclass(child, Some(control), id as _, picker as _);
            }
            SendDlgItemMessageW(h, SEARCH, EM_SETLIMITTEXT, 128, 0);
            if picker {
                SetWindowLongPtrW(
                    h,
                    GWL_STYLE,
                    (WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS | DS_CONTROL as u32) as _,
                );
                return 0;
            }
            SetWindowLongPtrW(h, GWL_STYLE, (WS_POPUP | WS_CLIPCHILDREN) as _);
            let button = CreateWindowExW(
                0,
                wide("BUTTON").as_ptr(),
                wide("测试连接").as_ptr(),
                WS_CHILD | WS_TABSTOP | WS_CLIPSIBLINGS | BS_OWNERDRAW as u32,
                0,
                0,
                0,
                0,
                h,
                TEST as _,
                GetModuleHandleW(null()),
                null(),
            );
            if !button.is_null() {
                SetWindowPos(
                    button,
                    GetDlgItem(h, OCR),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOMOVE,
                );
            }
            for id in [KEY, CLEAR, OCR, IDOK, IDCANCEL] {
                let control = GetDlgItem(h, id);
                SetWindowLongPtrW(
                    control,
                    GWL_STYLE,
                    GetWindowLongPtrW(control, GWL_STYLE) | WS_CLIPSIBLINGS as isize,
                );
            }
            let corners = 2i32;
            DwmSetWindowAttribute(
                h,
                DWMWA_WINDOW_CORNER_PREFERENCE as _,
                (&corners as *const i32).cast(),
                4,
            );
            form.layout(h, cursor());
            SendDlgItemMessageW(
                h,
                SEARCH,
                EM_SETCUEBANNER,
                1,
                wide("搜索服务商").as_ptr() as _,
            );
            SendDlgItemMessageW(h, KEY, EM_SETLIMITTEXT, 1024, 0);
            form.refresh(h);
            form.filter(h);
            SetFocus(GetDlgItem(h, SEARCH));
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            form.paint(h, dc);
            EndPaint(h, &ps);
        }
        WM_PRINTCLIENT => form.paint(h, w as _),
        WM_DRAWITEM => form.draw(h, &*(l as *const DRAWITEMSTRUCT)),
        WM_CTLCOLORLISTBOX | WM_CTLCOLOREDIT => {
            let bg = if m == WM_CTLCOLORLISTBOX && !picker {
                SOFT
            } else {
                WHITE
            };
            SetTextColor(w as _, DARK);
            SetBkColor(w as _, bg);
            SetDCBrushColor(w as _, bg);
            return GetStockObject(DC_BRUSH) as _;
        }
        WM_LBUTTONDOWN if !picker => {
            form.dismiss(true);
            if ((l >> 16) as i16 as i32) < form.z(55) {
                ReleaseCapture();
                SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION as _, 0);
            }
        }
        CHECK_FOCUS if picker => {
            let focus = GetFocus();
            if IsChild(h, focus) == 0 && focus != GetDlgItem(GetParent(h), MODEL) {
                form.dismiss(false);
            }
        }
        WM_DPICHANGED if !picker => {
            let r = *(l as *const RECT);
            form.layout(
                h,
                POINT {
                    x: (r.left + r.right) / 2,
                    y: (r.top + r.bottom) / 2,
                },
            );
            InvalidateRect(h, null(), 0);
        }
        WM_ACTIVATE if !picker && w & 65535 == WA_INACTIVE as usize => {
            form.dismiss(false);
        }
        WM_CLOSE if picker => form.dismiss(true),
        WM_CLOSE => {
            EndDialog(h, 0);
        }
        PICK => {
            form.select(h, w != 0);
            if !picker && w != 0 {
                SetFocus(GetDlgItem(h, MODEL));
            }
        }
        FINISHED if !picker => form.finish(h),
        WM_COMMAND => {
            let event = (w >> 16) as u32;
            match (w & 65535) as i32 {
                SEARCH if event == EN_CHANGE => form.filter(h),
                KEY if event == EN_CHANGE && !picker => {
                    form.cancel_test(h);
                    InvalidateRect(h, null(), 0);
                }
                SEARCH | KEY if event == EN_SETFOCUS || event == EN_KILLFOCUS => {
                    InvalidateRect(h, null(), 0);
                }
                LIST if !picker && event == LBN_SELCHANGE => form.select(h, false),
                IDCANCEL if picker || (form.expanded() && l == 0) => form.dismiss(true),
                IDCANCEL | CLOSE => {
                    EndDialog(h, 0);
                }
                IDOK if picker || (form.expanded() && l == 0) => {
                    form.select(form.popup.get(), true)
                }
                MODEL if !picker => form.picker_open(h),
                OCR if !picker => {
                    form.dismiss(false);
                    form.ocr_menu(h);
                }
                TEST if !picker && event == BN_CLICKED => {
                    form.dismiss(false);
                    form.start_test(h);
                }
                CLEAR if !picker && form.service().credential.get() == Credential::Present => {
                    let id = form.provider();
                    let message = format!(
                        "立即清除本机保存的 {} 密钥？\n\n该服务商下的所有模型都需要重新填写密钥。当前输入也会清空。取消设置无法撤销此操作。",
                        PROVIDERS[form.selected.get()].name
                    );
                    if MessageBoxW(
                        h,
                        wide(&message).as_ptr(),
                        wide("轻划 · 清除密钥").as_ptr(),
                        MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
                    ) == IDYES
                        && id == form.provider()
                    {
                        form.cancel_test(h);
                        if CredDeleteW(credential_name(id).as_ptr(), CRED_TYPE_GENERIC, 0) == 0 {
                            notice("清除失败，请检查系统凭据。");
                        } else {
                            form.service().credential.set(Credential::Missing);
                            form.erase_input(h);
                            form.show_credential(h);
                            SetFocus(GetDlgItem(h, KEY));
                        }
                    }
                }
                IDOK => {
                    form.cancel_test(h);
                    match save(h, form.choice(h)) {
                        Ok(()) => {
                            EndDialog(h, 1);
                        }
                        Err(msg) => {
                            MessageBoxW(
                                h,
                                wide(msg).as_ptr(),
                                wide("轻划 · 模型设置").as_ptr(),
                                MB_OK | MB_ICONINFORMATION,
                            );
                        }
                    }
                }
                _ => return 0,
            }
        }
        _ => return 0,
    }
    1
}
pub unsafe fn settings(parent: HWND) {
    let old = Choice::read(&config());
    let base_dir = base();
    let catalog = ModelCatalog::load(&base_dir);
    let prefs = Choice::preferences(&config());
    let services = PROVIDERS
        .iter()
        .map(|service| {
            let names = catalog.models(&service.id);
            let model = prefs
                .get(&service.id)
                .and_then(|last| names.iter().position(|m| m == last))
                .unwrap_or_default();
            Service {
                search: names.iter().map(|m| m.to_lowercase()).collect(),
                names,
                model: Cell::new(model),
                credential: Cell::default(),
            }
        })
        .collect();
    let form = Form {
        services,
        catalog,
        installed: snapling::provider::offline_ready(&base()),
        ..Default::default()
    };
    if let Some(choice) = old {
        form.selected.set(
            PROVIDERS
                .iter()
                .position(|p| p.id == choice.provider)
                .unwrap_or_default(),
        );
        form.ocr.set(choice.ocr);
    }
    if form.open(parent) < 0 {
        notice("无法打开模型设置。")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changing_providers_erases_drafts_and_resets_the_test_without_hiding_the_list() {
        use windows_sys::Win32::UI::Controls::{EM_CANUNDO, EM_REPLACESEL};
        // Hidden native dialog, a disconnected worker and synthetic models.
        // Never query the Windows credential manager or start Pi in this test.
        let form = Form {
            tasks: OnceCell::from(Tasks::default()),
            services: PROVIDERS
                .iter()
                .map(|_| Service {
                    names: vec!["a".into(), "b".into()],
                    search: vec!["a".into(), "b".into()],
                    model: Cell::default(),
                    credential: Cell::default(),
                })
                .collect(),
            ..Default::default()
        };
        unsafe {
            let h = CreateDialogParamW(
                GetModuleHandleW(null()),
                101 as _,
                null_mut(),
                Some(dialog),
                &form as *const _ as isize,
            );
            assert!(!h.is_null());
            let visible =
                |id| GetWindowLongPtrW(GetDlgItem(h, id), GWL_STYLE) as u32 & WS_VISIBLE != 0;
            let select = |provider: &str| {
                let row = PROVIDERS.iter().position(|p| p.id == provider).unwrap();
                SendDlgItemMessageW(h, LIST, LB_SETCURSEL, row, 0);
                form.select(h, false);
            };
            select("deepseek");
            assert!(visible(TEST));
            SendDlgItemMessageW(h, KEY, EM_REPLACESEL, 1, wide("mock-draft").as_ptr() as _);
            assert_ne!(SendDlgItemMessageW(h, KEY, EM_CANUNDO, 0, 0), 0);
            form.show_probe(h, Probe::Testing);
            assert_eq!(IsWindowEnabled(GetDlgItem(h, TEST)), 0);
            for id in [LIST, SEARCH, MODEL, OCR, KEY] {
                assert_ne!(IsWindowEnabled(GetDlgItem(h, id)), 0);
            }
            select("openai");
            assert_eq!(form.provider(), "openai");
            assert!(value(h, KEY).is_empty());
            assert_eq!(SendDlgItemMessageW(h, KEY, EM_CANUNDO, 0, 0), 0);
            assert!(*form.probe.borrow() == Probe::Idle);
            assert_ne!(IsWindowEnabled(GetDlgItem(h, TEST)), 0);
            form.show_probe(h, Probe::Passed);
            SetDlgItemTextW(h, KEY, wide("changed").as_ptr());
            assert!(*form.probe.borrow() == Probe::Idle);
            select("offline");
            assert!(!visible(KEY) && !visible(TEST) && !visible(CLEAR));
            DestroyWindow(h);
        }
    }

    #[test]
    fn every_online_provider_has_a_loadable_logo() {
        for service in PROVIDERS.iter() {
            if service.id == "offline" {
                assert_eq!(brand_icon(&service.id), None);
                continue;
            }
            let id = brand_icon(&service.id).unwrap();
            for size in [20, 25, 30, 35, 40, 45, 50, 55, 60] {
                unsafe {
                    let icon = LoadImageW(
                        GetModuleHandleW(null()),
                        id as usize as _,
                        IMAGE_ICON,
                        size,
                        size,
                        LR_DEFAULTCOLOR,
                    );
                    assert!(!icon.is_null(), "{} at {}px", service.id, size);
                    DestroyIcon(icon);
                }
            }
        }
    }
}
