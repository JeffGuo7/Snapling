//! One DPI-aware native panel for opt-in host capabilities.
use super::*;
use snapling::plugins::LocalTool::{self, *};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
};
use windows_sys::Win32::UI::Controls::{EM_SETLIMITTEXT, EM_SETSEL};
type Result<T> = std::result::Result<T, &'static str>;
use snapling::ops;
const W: i32 = 732;
const H: i32 = 518;
const TIMER: usize = 151;
const BAD: &str = "请选择有效的本机文件。";
const BUSY: &str = "处理中…";
const DONE: &str = "处理完成";
const ERROR: &str = "后台任务失败，请重试。";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Act {
    Close,
    Add,
    Clear,
    Back,
    Format,
    Run,
    Copy,
    Undo,
    Swap,
    Row(usize),
    Next,
    Prev,
    Reveal,
    Preview,
}
enum Work {
    Text(String, String),
    Matches(ops::shelf::Matches),
    Decoded(String),
    Preview(snapling::ocr::Crop),
}
#[path = "shelf.rs"]
mod shelf;

struct State {
    tool: LocalTool,
    paths: Vec<PathBuf>,
    undo: Vec<ops::Plan>,
    jpeg: bool,
    qr: Option<qrcodegen::QrCode>,
    buttons: Vec<(RECT, Act)>,
    hot: Option<Act>,
    edits: [HWND; 3],
    info: String,
    shelf: shelf::Shelf,
    task: Option<Receiver<Result<Work>>>,
}
unsafe fn read(h: HWND) -> String {
    let mut buf = vec![0; GetWindowTextLengthW(h) as usize + 1];
    let n = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
    String::from_utf16_lossy(&buf[..n as usize])
}
unsafe fn choose(h: HWND, tool: LocalTool, save: bool) -> Result<Vec<PathBuf>> {
    #[cfg(test)]
    if !save && tool == Qr && std::env::var_os("SNAPLING_QA_DESKTOP").is_some() {
        return Ok(vec![std::env::current_dir().unwrap().join("qa.png")]);
    }
    #[cfg(test)]
    if save && std::env::var_os("SNAPLING_QA_DESKTOP").is_some() {
        return Ok(vec![std::env::current_dir().unwrap().join(if tool == Qr {
            "qa.png"
        } else {
            "qa.pdf"
        })]);
    }
    let mut buf = vec![0u16; 65536];
    let ext = if tool == Qr { "png" } else { "pdf" };
    if save {
        let name = wide(&format!("Snapling.{}", ext));
        buf[..name.len()].copy_from_slice(&name);
    }
    let mask = wide(match tool {
        Qr if !save => "PNG / JPEG\0*.png;*.jpg;*.jpeg\0",
        Qr => "PNG\0*.png\0",
        Pdf => "PDF\0*.pdf\0",
        Images => "PNG / JPEG\0*.png;*.jpg;*.jpeg\0",
        _ => "*.*\0*.*\0",
    });
    let ext = wide(ext);
    let mut dlg = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as _,
        hwndOwner: h,
        lpstrFile: buf.as_mut_ptr(),
        nMaxFile: buf.len() as _,
        lpstrFilter: mask.as_ptr(),
        lpstrDefExt: if save { ext.as_ptr() } else { null() },
        Flags: OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | OFN_EXPLORER
            | OFN_DONTADDTORECENT
            | OFN_NODEREFERENCELINKS
            | if save {
                OFN_NOTESTFILECREATE
            } else {
                OFN_FILEMUSTEXIST | if tool == Qr { 0 } else { OFN_ALLOWMULTISELECT }
            },
        ..Default::default()
    };
    let ok = if save {
        GetSaveFileNameW(&mut dlg)
    } else {
        GetOpenFileNameW(&mut dlg)
    };
    if ok == 0 {
        return if CommDlgExtendedError() == 0 {
            Ok(vec![])
        } else {
            Err(BAD)
        };
    }
    let paths = files::selection(&buf).map_err(|_| BAD)?;
    let paths: Vec<_> = paths.into_iter().map(PathBuf::from).collect();
    if save
        && !paths[0]
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(if tool == Qr { "png" } else { "pdf" }))
    {
        return Err(BAD);
    }
    Ok(paths)
}
impl State {
    fn file_mode(&self) -> bool {
        matches!(self.tool, Pdf | Images | Rename)
    }
    fn hint(&self) -> &'static str {
        match self.tool {
            Pdf => "按列表顺序合并 · 页码按合并后计算，留空取全部",
            Images => "最长边（像素）· 0 保留尺寸，另存到原目录",
            Rename => "模板 · {name} 原名，{n} 三位序号，保留扩展名",
            Qr => "输入文字或链接",
            Diff => "原文",
            Find => "按文件名搜索，空格分词，最多显示最近 100 项",
            Shots => "选择截图文件夹，按时间查看 PNG 和 JPEG",
            Clips => "粘贴文字后暂存，最多 20 条，关闭即清空",
        }
    }
    fn paint(&mut self, sheet: &sheet::Sheet) {
        let z = |v| (v * sheet.dpi + 48) / 96;
        let area = |x, y, w, h| rect(z(x), z(y), z(w), z(h));
        let Some(s) = Surface::frame(z(W), z(H)) else {
            return;
        };
        s.fill(area(0, 0, W, H), WHITE);
        let text = |name: &str, x, y, w, h, size, ink, bold| {
            s.text(
                name,
                area(x, y, w, h),
                z(size),
                bold,
                ink,
                DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
        };
        let box_ = |x, y, w, h| {
            s.rounded(area(x, y, w, h), z(10), color(0xd8e5e5));
            s.rounded(area(x + 1, y + 1, w - 2, h - 2), z(9), WHITE);
        };
        s.icon(self.tool.icon(), z(22), z(17), z(36));
        text(t(self.tool.title()), 72, 13, 288, 44, 20, DARK, true);
        text(t("仅在本机处理"), 398, 15, 250, 40, 13, TEAL, false);
        s.fill(area(22, 67, 688, 1), HAIRLINE);
        text(
            t(self.hint()),
            23,
            78,
            if self.tool == Diff { 320 } else { 680 },
            26,
            14,
            DARK,
            true,
        );
        if matches!(self.tool, Find | Shots | Clips) {
            box_(22, 110, 688, 44);
        } else if self.tool == Diff {
            text(t("修改后"), 374, 78, 320, 26, 14, DARK, true);
            box_(22, 110, 337, 139);
            box_(373, 110, 337, 139);
            text(
                t("差异行 · − 删除 / + 新增"),
                23,
                257,
                686,
                27,
                13,
                MUTED,
                false,
            );
            box_(22, 289, 688, 147);
        } else if self.tool == Qr {
            box_(22, 110, 326, 326);
            box_(364, 110, 346, 326);
            if let Some(q) = &self.qr {
                let n = q.size();
                let u = z(314) / (n + 8);
                let left = z(537) - n * u / 2;
                let top = z(273) - n * u / 2;
                for y in 0..n {
                    for x in 0..n {
                        if q.get_module(x, y) {
                            s.fill(rect(left + x * u, top + y * u, u, u), 0)
                        }
                    }
                }
            } else {
                s.label(
                    t("二维码预览"),
                    area(366, 115, 342, 316),
                    z(15),
                    MUTED,
                    false,
                )
            }
        } else {
            box_(22, 110, if self.tool == Images { 520 } else { 688 }, 44);
            text(
                t(if self.tool == Rename {
                    "预览 · 可拖入文件"
                } else {
                    "可拖入文件，最多 64 个"
                }),
                22,
                169,
                320,
                34,
                13,
                MUTED,
                false,
            );
            box_(22, 213, 688, 223);
        }
        self.buttons.clear();
        let busy = self.task.is_some();
        let mut button = |x, y, w, act: Act, name: &str, primary| {
            let r = area(x, y, w, 36);
            let hover = self.hot == Some(act);
            let (bg, fg) = if busy {
                (color(0xf3f6f6), MUTED)
            } else if primary {
                (if hover { color(0x005c55) } else { TEAL }, WHITE)
            } else if hover {
                (color(0xc4ebe4), TEAL)
            } else {
                (MINT, TEAL)
            };
            s.rounded(r, z(8), bg);
            s.label(
                t(name),
                r,
                z(if act == Act::Close { 21 } else { 14 }),
                fg,
                true,
            );
            if !busy || act == Act::Close {
                self.buttons.push((r, act))
            }
        };
        button(670, 17, 40, Act::Close, "×", false);
        if matches!(self.tool, Find | Shots | Clips) {
            self.paint_shelf(&s, sheet.dpi);
            unsafe { sheet.present(s) }
            return;
        }
        if matches!(self.tool, Pdf | Rename | Images) {
            if self.tool == Images {
                button(
                    553,
                    114,
                    157,
                    Act::Format,
                    if self.jpeg { "JPEG · 85%" } else { "PNG" },
                    false,
                )
            }
            button(347, 168, 102, Act::Back, "移除末项", false);
            button(458, 168, 94, Act::Clear, "清空", false);
            button(561, 168, 149, Act::Add, "添加文件", false);
        } else {
            if self.tool == Qr {
                button(172, 458, 142, Act::Add, "识别图片", false)
            }
            button(323, 458, 91, Act::Clear, "清空", false);
            if self.tool == Diff {
                button(233, 458, 82, Act::Swap, "交换", false)
            }
            button(
                424,
                458,
                130,
                Act::Copy,
                if self.tool == Qr {
                    "复制图片"
                } else {
                    "复制结果"
                },
                false,
            );
        }
        if self.tool == Rename && !self.undo.is_empty() {
            button(424, 458, 130, Act::Undo, "撤销改名", false)
        }
        let go = match self.tool {
            Pdf => "另存 PDF",
            Images => "导出图片",
            Rename => "确认改名",
            Qr => "保存 PNG",
            Diff => "对比",
            Find | Shots | Clips => unreachable!(),
        };
        button(564, 458, 146, Act::Run, go, true);
        text(
            &self.info,
            22,
            458,
            if self.tool == Diff {
                205
            } else if self.tool == Qr {
                144
            } else {
                394
            },
            36,
            13,
            TEAL,
            true,
        );
        unsafe { sheet.present(s) }
    }
    unsafe fn output(&self, s: &str) {
        SetWindowTextW(self.edits[2], wide(s).as_ptr());
    }
    unsafe fn preview(&mut self) {
        let input = read(self.edits[0]);
        self.info.clear();
        match self.tool {
            Qr => {
                self.qr = None;
                if !input.trim().is_empty() {
                    match ops::qr(&input) {
                        Ok(q) => self.qr = Some(q),
                        Err(e) => self.info = t(e).into(),
                    }
                }
            }
            Diff => self.output(""),
            Find | Shots | Clips => (),
            _ => {
                let mut lines = vec![];
                let mixed = self
                    .paths
                    .windows(2)
                    .any(|p| p[0].parent() != p[1].parent());
                for (idx, p) in self.paths.iter().enumerate() {
                    let suffix = if self.tool == Rename {
                        let name = ops::target(p, &input, idx + 1)
                            .ok()
                            .and_then(|v| v.file_name()?.to_str().map(str::to_owned))
                            .unwrap_or_else(|| t("名称无效").to_owned());
                        format!("    →    {name}")
                    } else {
                        String::new()
                    };
                    let shown = if mixed {
                        p.to_string_lossy()
                    } else {
                        p.file_name().unwrap_or_default().to_string_lossy()
                    };
                    lines.push(format!("{:02}    {}{}", idx + 1, shown, suffix))
                }
                if lines.is_empty() {
                    lines.push(t("拖入文件，或点击「添加文件」").into())
                }
                self.output(&lines.join("\r\n"));
                if self.tool == Images {
                    self.info = t("新文件后缀为 -snapling，原图不变").into()
                }
                if self.tool == Pdf {
                    self.info = t("示例  1-3,5,4").into()
                }
            }
        }
    }
    unsafe fn add(&mut self, paths: Vec<PathBuf>) -> Result<()> {
        if self.paths.len() + paths.len() > 64 {
            return Err("一次最多选择 64 个文件。");
        }
        for p in &paths {
            inventory::files::local(p)?;
            let e = p
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            if (self.tool == Pdf && e != "pdf")
                || (self.tool == Images && !matches!(e.as_str(), "png" | "jpg" | "jpeg"))
            {
                return Err(BAD);
            }
        }
        for p in paths {
            if !self.paths.contains(&p) {
                self.paths.push(p)
            }
        }
        self.preview();
        Ok(())
    }

    unsafe fn start(
        &mut self,
        h: HWND,
        job: impl FnOnce() -> Result<(String, String)> + Send + 'static,
    ) -> Result<()> {
        self.launch(h, move || job().map(|(info, out)| Work::Text(info, out)))
    }
    unsafe fn launch(
        &mut self,
        h: HWND,
        job: impl FnOnce() -> Result<Work> + Send + 'static,
    ) -> Result<()> {
        let (tx, rx) = mpsc::channel();
        if SetTimer(h, TIMER, 90, None) == 0 {
            return Err(ERROR);
        }
        if std::thread::Builder::new()
            .name("local-tool".into())
            .spawn(move || {
                let _ = tx.send(job());
            })
            .is_err()
        {
            KillTimer(h, TIMER);
            return Err(ERROR);
        }
        self.info = t(BUSY).into();
        self.task = Some(rx);
        for &edit in &self.edits[..2] {
            if !edit.is_null() {
                SendMessageW(edit, windows_sys::Win32::UI::Controls::EM_SETREADONLY, 1, 0);
            }
        }
        Ok(())
    }
    unsafe fn finish(&mut self, h: HWND) -> Result<()> {
        let Some(task) = &self.task else {
            return Ok(());
        };
        let result = match task.try_recv() {
            Err(TryRecvError::Empty) => return Ok(()),
            Err(_) => Err(ERROR),
            Ok(r) => r,
        };
        self.task = None;
        KillTimer(h, TIMER);
        for &edit in &self.edits[..2] {
            if !edit.is_null() {
                SendMessageW(edit, windows_sys::Win32::UI::Controls::EM_SETREADONLY, 0, 0);
            }
        }
        self.info.clear();
        match result? {
            Work::Text(info, out) => {
                self.info = info;
                if !out.is_empty() {
                    self.output(&out)
                }
            }
            Work::Preview(image) => self.shelf.preview = Some(image),
            Work::Decoded(text) => {
                SetWindowTextW(self.edits[0], wide(&text).as_ptr());
                self.preview();
                SendMessageW(self.edits[0], EM_SETSEL, 0, -1);
                SetFocus(self.edits[0]);
            }
            Work::Matches(rows) => {
                self.shelf.rows = rows;
                self.shelf.selected = 0;
                if self.shelf.rows.paths.is_empty() {
                    self.info = t("没有匹配项").into()
                }
            }
        }
        Ok(())
    }
    unsafe fn act(&mut self, h: HWND, act: Act) -> Result<()> {
        let [a, b, o] = self.edits;
        let input = read(a);
        if matches!(self.tool, Find | Shots | Clips) {
            return self.shelf_action(h, act, input);
        }
        match act {
            Act::Preview | Act::Row(_) | Act::Next | Act::Prev | Act::Reveal | Act::Close => {}
            Act::Swap => {
                SetWindowTextW(a, wide(&read(b)).as_ptr());
                SetWindowTextW(b, wide(&input).as_ptr());
                self.preview()
            }
            Act::Clear => {
                self.paths.clear();
                if !self.file_mode() {
                    SetWindowTextW(a, wide("").as_ptr());
                    if !b.is_null() {
                        SetWindowTextW(b, wide("").as_ptr());
                    }
                }
                self.preview()
            }
            Act::Format => {
                self.jpeg = !self.jpeg;
                self.preview()
            }
            Act::Back => {
                self.paths.pop();
                self.preview()
            }
            Act::Add if self.tool == Qr => {
                if let Some(file) = choose(h, Qr, false)?.pop() {
                    self.launch(h, move || ops::decode_qr(&file).map(Work::Decoded))?;
                }
            }
            Act::Add => self.add(choose(h, self.tool, false)?)?,
            Act::Copy => {
                let ok = if self.tool == Qr {
                    let img = ops::bitmap(&ops::qr(&input)?);
                    copy_pixels(h, img.width() as _, img.height() as _, img.as_raw())
                } else {
                    let out = read(o);
                    if out.is_empty() {
                        return Err("请先对比文本。");
                    }
                    copy_text(h, &out)
                };
                if !ok {
                    return Err("剪贴板正忙，请重试。");
                }
                self.info = t("已复制").into()
            }
            Act::Undo | Act::Run => {
                let paths = self.paths.clone();
                if self.file_mode() && paths.is_empty() && act != Act::Undo {
                    return Err(BAD);
                }
                match self.tool {
                    Find | Shots | Clips => unreachable!(),
                    Qr => {
                        self.preview();
                        let code = ops::qr(&input)?;
                        if let Some(dest) = choose(h, Qr, true)?.pop() {
                            self.start(h, move || {
                                ops::save(&dest, &ops::png(&code)?)?;
                                Ok((t(DONE).into(), String::new()))
                            })?
                        }
                    }
                    Diff => {
                        let right = read(b);
                        self.start(h, move || {
                            let (s, p, m) = ops::diff(&input, &right)?;
                            Ok((
                                if p + m == 0 {
                                    t("文本相同").into()
                                } else {
                                    format!("+ {p}     − {m}")
                                },
                                s,
                            ))
                        })?
                    }
                    Pdf => {
                        if let Some(dest) = choose(h, Pdf, true)?.pop() {
                            self.start(h, move || {
                                ops::pdf(&paths, &input, &dest)?;
                                Ok((t(DONE).into(), String::new()))
                            })?
                        }
                    }
                    Images => {
                        let max = input
                            .trim()
                            .parse::<u32>()
                            .ok()
                            .filter(|&n| n <= 32000)
                            .ok_or("请输入 0 到 32000 的整数。")?;
                        let jpg = self.jpeg;
                        self.start(h, move || {
                            let mut ok = 0;
                            let mut result = vec![];
                            for p in &paths {
                                result.push(match ops::image_file(p, max, jpg) {
                                    Ok(dst) => {
                                        ok += 1;
                                        format!(
                                            "✓  {}",
                                            dst.file_name().unwrap_or_default().to_string_lossy()
                                        )
                                    }
                                    Err(e) => format!(
                                        "×  {}   {}",
                                        p.file_name().unwrap_or_default().to_string_lossy(),
                                        t(e)
                                    ),
                                })
                            }
                            Ok((
                                format!("{}   {ok} / {}", t("已导出"), paths.len()),
                                result.join("\r\n"),
                            ))
                        })?
                    }
                    Rename => {
                        let undo = act == Act::Undo;
                        let plan = if undo {
                            self.undo.clone()
                        } else {
                            ops::plan(&paths, &input)?
                        };
                        let question = if undo {
                            "还原上一次改名？"
                        } else {
                            "按预览更改文件名？仅保留最近一次撤销记录。"
                        };
                        if MessageBoxW(
                            h,
                            wide(t(question)).as_ptr(),
                            wide(t(self.tool.title())).as_ptr(),
                            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
                        ) == IDYES
                        {
                            let inverse = ops::execute(&plan)?;
                            self.paths.clear();
                            self.undo = if undo { vec![] } else { inverse };
                            self.preview();
                            self.output(
                                &plan
                                    .iter()
                                    .map(|p| {
                                        format!(
                                            "✓  {}",
                                            p.to.file_name().unwrap_or_default().to_string_lossy()
                                        )
                                    })
                                    .collect::<Vec<_>>()
                                    .join("\r\n"),
                            );
                            self.info = t(if undo {
                                "已撤销"
                            } else {
                                "已改名，关闭窗口前可撤销"
                            })
                            .into()
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

pub unsafe fn show(host: HWND, tool: LocalTool) {
    let Some(sheet) = sheet::Sheet::new(host, t(tool.title()), W, H) else {
        notice("无法打开窗口。");
        return;
    };
    let h = sheet.hwnd;
    let z = |v| (v * sheet.dpi + 48) / 96;
    SetWindowLongPtrW(
        h,
        GWL_STYLE,
        GetWindowLongPtrW(h, GWL_STYLE) | WS_CLIPCHILDREN as isize,
    );
    let font = CreateFontW(
        -z(15),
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
    let make = |x, y, w, height, multi: bool, output: bool, initial: &str| {
        let style = if multi {
            ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | ES_WANTRETURN as u32 | WS_VSCROLL
        } else {
            ES_AUTOHSCROLL as u32
        };
        let edit = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            wide(initial).as_ptr(),
            WS_CHILD
                | WS_VISIBLE
                | WS_TABSTOP
                | style
                | if output { ES_READONLY as u32 } else { 0 },
            z(x),
            z(y),
            z(w),
            z(height),
            h,
            null_mut(),
            GetModuleHandleW(null()),
            null_mut(),
        );
        SendMessageW(edit, WM_SETFONT, font as usize, 0);
        SendMessageW(
            edit,
            EM_SETLIMITTEXT,
            if output {
                1_000_000
            } else if tool == Diff {
                100_000
            } else if tool == Clips {
                8192
            } else if tool == Qr {
                3000
            } else {
                512
            },
            0,
        );
        edit
    };
    let edits = match tool {
        Qr => [
            make(35, 123, 300, 299, true, false, ""),
            null_mut(),
            null_mut(),
        ],
        Find | Shots | Clips => [
            make(35, 121, 662, 24, false, false, ""),
            null_mut(),
            null_mut(),
        ],
        Diff => [
            make(34, 120, 313, 119, true, false, ""),
            make(385, 120, 313, 119, true, false, ""),
            make(34, 299, 664, 127, true, true, ""),
        ],
        _ => [
            make(
                35,
                121,
                if tool == Images { 494 } else { 662 },
                24,
                false,
                false,
                match tool {
                    Images => "1600",
                    Rename => "{n}-{name}",
                    _ => "",
                },
            ),
            null_mut(),
            make(34, 225, 664, 199, true, true, ""),
        ],
    };
    let mut state = State {
        tool,
        edits,
        paths: vec![],
        undo: vec![],
        jpeg: true,
        qr: None,
        buttons: vec![],
        hot: None,
        info: String::new(),
        shelf: Default::default(),
        task: None,
    };
    if state.file_mode() {
        DragAcceptFiles(h, 1)
    }
    state.preview();
    state.paint(&sheet);
    SetFocus(edits[0]);
    while let Some(msg) = sheet.next() {
        let mut action = None;
        let mut result = Ok(());
        match msg.message {
            WM_HOTKEY => continue,
            WM_TIMER if msg.hwnd == h && msg.wParam == TIMER => {
                result = state.finish(h);
                if state.task.is_some() {
                    continue;
                }
            }
            bar::CHANGED if msg.hwnd == h => {
                if msg.lParam as HWND == edits[2] || state.task.is_some() {
                    continue;
                }
                state.preview()
            }
            #[cfg(test)]
            desktop_test::DROP_PLUGINS if msg.hwnd == h => desktop_test::drop_plugins(h),
            WM_DROPFILES if msg.hwnd == h => {
                let items = files::dropped(msg.wParam as HDROP);
                if state.task.is_some() || !state.file_mode() {
                    continue;
                }
                result = items
                    .map_err(|_| BAD)
                    .and_then(|v| state.add(v.into_iter().map(PathBuf::from).collect()))
            }
            WM_KEYDOWN if msg.hwnd == h || edits.contains(&msg.hwnd) => {
                let ctrl = GetKeyState(VK_CONTROL as _) < 0;
                match msg.wParam as u16 {
                    VK_ESCAPE if state.shelf.preview.is_some() => action = Some(Act::Preview),
                    VK_ESCAPE => break,
                    VK_O if ctrl && matches!(tool, Find | Shots) => action = Some(Act::Add),
                    VK_RETURN if matches!(tool, Find | Shots | Clips) => action = Some(Act::Run),
                    VK_DOWN | VK_UP if matches!(tool, Find | Shots | Clips) => {
                        action = Some(if msg.wParam as u16 == VK_DOWN {
                            Act::Next
                        } else {
                            Act::Prev
                        })
                    }
                    VK_O if ctrl && (state.file_mode() || tool == Qr) => action = Some(Act::Add),
                    VK_RETURN if ctrl || state.file_mode() => action = Some(Act::Run),
                    VK_S if ctrl => action = Some(Act::Run),
                    VK_A if ctrl => {
                        SendMessageW(msg.hwnd, EM_SETSEL, 0, -1);
                        continue;
                    }
                    VK_TAB => {
                        let next = if tool == Diff && msg.hwnd == edits[0] {
                            edits[1]
                        } else {
                            edits[0]
                        };
                        SetFocus(next);
                        continue;
                    }
                    _ => {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                        continue;
                    }
                }
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN if msg.hwnd == h => {
                let p = POINT {
                    x: msg.lParam as i16 as i32,
                    y: (msg.lParam >> 16) as i16 as i32,
                };
                let hit = state
                    .buttons
                    .iter()
                    .find(|(r, _)| contains(*r, p))
                    .map(|(_, a)| *a);
                if msg.message == WM_MOUSEMOVE {
                    if state.hot == hit {
                        continue;
                    }
                    state.hot = hit;
                    TrackMouseEvent(&mut TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                        dwFlags: TME_LEAVE,
                        hwndTrack: h,
                        dwHoverTime: 0,
                    });
                } else if hit.is_none() && p.y < z(65) {
                    ReleaseCapture();
                    SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION as _, 0);
                    continue;
                } else {
                    action = hit
                }
            }
            WM_MOUSELEAVE if msg.hwnd == h => state.hot = None,
            _ => {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
                continue;
            }
        }
        if action == Some(Act::Close) {
            break;
        }
        if let Some(a) = action
            && state.task.is_none()
        {
            result = state.act(h, a)
        }
        if let Err(e) = result {
            MessageBoxW(
                h,
                wide(t(e)).as_ptr(),
                wide(t(tool.title())).as_ptr(),
                MB_OK | MB_ICONINFORMATION,
            );
        }
        state.paint(&sheet);
    }
    DragAcceptFiles(h, 0);
    for e in edits {
        if !e.is_null() {
            DestroyWindow(e);
        }
    }
    if !font.is_null() {
        DeleteObject(font);
    }
}
