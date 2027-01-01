//! Plugin files supply data. The host retains window, credential and consent ownership.
use super::*;
use std::path::{Path, PathBuf};
pub const REFRESH: u32 = WM_APP + 55;
static DIRTY: AtomicBool = AtomicBool::new(true);

pub fn invalidate_catalog() {
    DIRTY.store(true, Ordering::Release);
}
pub(super) fn config() -> PathBuf {
    provider::config().with_file_name("plugins.json")
}
fn note() -> PathBuf {
    provider::config().with_file_name("note.txt")
}

pub(super) unsafe fn confirm(title: &str, message: &str) -> bool {
    MessageBoxW(
        null_mut(),
        wide(message).as_ptr(),
        wide(title).as_ptr(),
        MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION | MB_TOPMOST,
    ) == IDYES
}
unsafe fn choose() -> Result<Vec<String>, String> {
    let mut path = vec![0u16; 65536];
    let filter = wide(&format!("{} (*.snapling)\0*.snapling\0", t("轻划插件")));
    let title = wide(t("导入轻划插件（可多选）"));
    let mut dlg = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as _,
        lpstrFile: path.as_mut_ptr(),
        nMaxFile: path.len() as _,
        lpstrFilter: filter.as_ptr(),
        lpstrTitle: title.as_ptr(),
        Flags: OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR
            | OFN_EXPLORER
            | OFN_ALLOWMULTISELECT
            | OFN_DONTADDTORECENT
            | OFN_NODEREFERENCELINKS,
        ..Default::default()
    };
    if GetOpenFileNameW(&mut dlg) == 0 {
        return match CommDlgExtendedError() {
            0 => Ok(Vec::new()),
            FNERR_BUFFERTOOSMALL => Err(t("路径过长，请分批选择。").into()),
            _ => Err(t("无法打开插件文件，请重试。").into()),
        };
    }
    files::selection(&path)
}

unsafe fn export(plugin: &Plugin) -> Result<(), String> {
    use std::io::Write;
    let data = plugin.manifest()?;
    let suggested = wide(&format!("{}.snapling", plugin.id));
    let mut buf = vec![0u16; 32768];
    buf[..suggested.len()].copy_from_slice(&suggested);
    let filter = wide(&format!("{} (*.snapling)\0*.snapling\0", t("轻划插件")));
    let ext = wide("snapling");
    let title = wide(t("导出插件为新文件"));
    let mut dlg = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as _,
        lpstrFile: buf.as_mut_ptr(),
        nMaxFile: buf.len() as _,
        lpstrFilter: filter.as_ptr(),
        lpstrTitle: title.as_ptr(),
        lpstrDefExt: ext.as_ptr(),
        Flags: OFN_NOCHANGEDIR
            | OFN_EXPLORER
            | OFN_PATHMUSTEXIST
            | OFN_NOTESTFILECREATE
            | OFN_NODEREFERENCELINKS
            | OFN_DONTADDTORECENT,
        ..Default::default()
    };
    if GetSaveFileNameW(&mut dlg) == 0 {
        return if CommDlgExtendedError() == 0 {
            Ok(())
        } else {
            Err(t("无法打开保存窗口。").into())
        };
    }
    let file = files::path_text(&buf[..buf.iter().position(|v| *v == 0).ok_or(files::BAD_PATH)?])?;
    let path = Path::new(&file);
    if !path
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("snapling"))
        || path
            .file_name()
            .is_none_or(|x| x.to_string_lossy().contains(':'))
    {
        return Err(t("请以 .snapling 为后缀保存。").into());
    }
    let mut out =
        std::fs::File::create_new(path).map_err(|_| t("文件已存在或无法写入，请另选文件名。"))?;
    if out.write_all(&data).and_then(|_| out.sync_all()).is_err() {
        drop(out);
        let _ = std::fs::remove_file(path);
        return Err(t("导出失败，请检查磁盘空间。").into());
    }
    Ok(())
}

fn permissions(p: &Plugin) -> &'static str {
    match p.kind {
        Kind::Window(snapling::plugins::LocalTool::Rename) => {
            t("确认后会更改选中的本机文件名。关闭窗口前可撤销。")
        }
        Kind::Window(snapling::plugins::LocalTool::Clips) => {
            t("仅保存主动暂存的文字，不监听剪贴板，关闭工具即清空。")
        }
        Kind::Window(snapling::plugins::LocalTool::Shots) => {
            t("仅列出所选目录中的 PNG 和 JPEG。点预览时在本机读取所选图片，不上传。")
        }
        Kind::Window(snapling::plugins::LocalTool::Find) => {
            t("仅查看所选文件夹及子目录内的文件名和修改时间，不读取文件内容。")
        }
        Kind::Window(_) => t("仅处理你提供的本机内容，不上传，不覆盖原件。"),
        Kind::Component => snapling::plugins::component::notice(p),
        Kind::Actions(_) => p.permission(),
        Kind::Inventory => t("仅读取你选择或粘贴的表格，在本机核对。不会上传或修改原表。"),
        Kind::LanTransfer => {
            t("手动开始共享后，同网段持有链接者可收发文件。使用明文 HTTP，仅限可信网络。")
        }
        Kind::Model(_) => t("每次确认后将指令和输入发给所选在线模型，可能计费。"),
        Kind::Local(_) => t("仅在本机处理你主动输入的文本。"),
        _ => t("轻划内置工具。"),
    }
}

pub(super) fn describe(p: &Plugin, previous: Option<&Plugin>) -> String {
    use snapling::plugins::Difference;
    let change = if let Some(old) = previous {
        let action = match p.compare(old) {
            Difference::Older => t("降级"),
            Difference::Modified => t("同版本不同内容"),
            Difference::Newer => t("更新"),
            Difference::Same => t("已安装"),
        };
        format!(
            "{action} “{}” v{} ({}) → ",
            old.display_name(),
            old.version,
            old.permission()
        )
    } else {
        format!("{} ", t("新增"))
    };
    format!(
        "{change}{}  v{}  ·  {}\n{}\n{}",
        p.display_name(),
        p.version,
        p.id,
        p.summary(),
        permissions(p)
    )
}

unsafe fn install(paths: &[PathBuf]) -> Result<Vec<String>, String> {
    if paths.is_empty() {
        return Ok(vec![]);
    }
    let plugins = paths
        .iter()
        .map(|path| {
            Plugin::open(path).map_err(|e| {
                format!(
                    "{}\n{}",
                    path.file_name().unwrap_or_default().to_string_lossy(),
                    t(&e)
                )
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut catalog = Catalog::load(&config())?;
    // Resolve all name, version and capacity issues before showing the first prompt.
    catalog.prepare_import(plugins.clone())?;
    let mut changes = Vec::new();
    let mut ids = Vec::new();
    for p in &plugins {
        let old = catalog.find(&p.id).map(|i| &catalog.entries[i]);
        if !matches!(p.kind, Kind::Component)
            && old.is_some_and(|old| p.compare(old) == snapling::plugins::Difference::Same)
        {
            continue;
        }
        changes.push(describe(p, old));
        ids.push(p.id.clone());
    }
    if changes.is_empty() {
        notice(t("所选插件已安装，内容相同，无需重复导入。"));
        return Ok(vec![]);
    }
    let groups = changes.chunks(4);
    let total = groups.len();
    for (page, group) in groups.enumerate() {
        let title = if total == 1 {
            t("轻划 · 导入插件").into()
        } else {
            format!("{}  {}/{}", t("轻划 · 导入插件"), page + 1, total)
        };
        let tail = if page + 1 < total {
            t("继续查看下一组？取消将放弃整个批次。")
        } else {
            t("确认导入？仅导入你信任的插件。")
        };
        if !confirm(&title, &format!("{}\n\n{tail}", group.join("\n\n"))) {
            return Ok(vec![]);
        }
    }
    for (p, file) in plugins.iter().zip(paths) {
        snapling::plugins::component::adjacent(p, file, &config()).map_err(|e| t(e).to_owned())?;
    }
    catalog.change(&config(), Change::Import(plugins))?;
    DIRTY.store(true, Ordering::Release);
    Ok(ids)
}
// Called by file association before single-instance handling. Only a reload
// notification crosses processes. No sender-controlled pointers or commands.
pub unsafe fn install_file(path: &Path) -> bool {
    match install(&[path.to_path_buf()]) {
        Ok(result) => !result.is_empty(),
        Err(e) => {
            notice(&e);
            false
        }
    }
}
impl Bar {
    pub(super) fn active_plugin(&self) -> Option<&Plugin> {
        self.catalog.entries.get(self.plugin?)
    }
    pub(super) fn refresh_plugins(&mut self) {
        if DIRTY.swap(false, Ordering::AcqRel) {
            match Catalog::load(&config()) {
                Ok(c) => self.catalog = c,
                Err(e) => {
                    self.catalog = Catalog::default();
                    notice(&e);
                }
            }
        }
    }
    fn plugin_result(&mut self, value: Result<String, String>) {
        self.reset();
        self.valid = value.as_ref().is_ok_and(|s| !s.is_empty());
        self.body = match value {
            Ok(v) if v.is_empty() => {
                if self
                    .active_plugin()
                    .is_some_and(|p| matches!(p.kind, Kind::Notes))
                {
                    t("本地便笺已清空。").into()
                } else {
                    t("处理完成，结果为空。").into()
                }
            }
            Ok(v) => v,
            Err(e) => t(&e).to_owned(),
        };
        unsafe { self.paint() }
    }
}

impl App {
    pub unsafe fn refresh_catalog(&mut self) {
        DIRTY.store(true, Ordering::Release);
        if self.bar.translating || self.shot.is_some() || self.card.is_some() {
            return;
        }
        if self.bar.visible {
            let rank = self.bar.search.selected;
            let old = self.bar.search.current();
            let selected = match old {
                Action::Plugin(i) => self.bar.catalog.entries.get(i).map(|p| p.id.clone()),
                _ => None,
            };
            self.bar.refresh_plugins();
            self.bar
                .prepare_mode(false, &self.bar.query.clone(), tools::Position::default());
            let target = selected
                .as_deref()
                .and_then(|id| self.bar.catalog.find(id))
                .map(Action::Plugin)
                .unwrap_or(old);
            if !self.bar.search.select(target, self.bar.page) {
                self.bar.restore_index(rank);
            }
            self.bar.align_page();
            self.bar.paint();
        } else {
            self.open_bar()
        }
    }
    pub unsafe fn manage_plugins(&mut self) {
        self.bar.refresh_plugins();
        self.bar.market.leave();
        self.bar.managing = true;
        self.bar.filter = Filter::All;
        self.bar.mode(false, "", tools::Position::default());
    }
    unsafe fn return_to_list(&mut self, saved: Option<Resume>, row: usize) {
        if input::exit_pending() {
            return;
        }
        self.bar.refresh_plugins();
        if let Some(state) = saved {
            self.bar.open_with(state.anchor, Some(state));
            self.bar.restore_index(row);
        } else {
            self.open_bar()
        }
    }

    pub(super) unsafe fn change_plugin(&mut self, change: Change) {
        let rank = self.bar.search.selected;
        if let Change::Remove(i) = change {
            let Some(p) = self.bar.catalog.entries.get(i).filter(|p| !p.system()) else {
                return;
            };
            let message = locale::render(
                "从轻划移除「{}」？\n\n保留原来的 .snapling 文件。",
                &[p.display_name()],
            );
            let saved = self.bar.snapshot();
            self.hide();
            if confirm(t("轻划 · 移除插件"), &message)
                && let Err(e) = self.bar.catalog.change(&config(), Change::Remove(i))
            {
                invalidate_catalog();
                notice(&e);
            }
            self.return_to_list(saved, rank);
            return;
        }
        match self.bar.catalog.change(&config(), change) {
            Ok(()) => {
                let position = self.bar.search.position(tools::TOOLS);
                self.bar
                    .prepare_mode(false, &self.bar.query.clone(), position);
                if self.bar.filter == Filter::Home {
                    self.bar.restore_index(rank);
                }
                self.bar.paint();
            }
            Err(e) => {
                let saved = self.bar.snapshot();
                self.hide();
                notice(&e);
                invalidate_catalog();
                self.return_to_list(saved, rank);
            }
        }
    }
    pub unsafe fn import_plugin(&mut self) {
        self.import_selection(None)
    }
    pub unsafe fn import_selection(&mut self, paths: Option<Result<Vec<String>, String>>) {
        let saved = self.bar.snapshot();
        let row = self.bar.search.selected;
        self.hide();
        let result = paths
            .unwrap_or_else(|| choose())
            .and_then(|paths| install(&paths.into_iter().map(PathBuf::from).collect::<Vec<_>>()));
        let ids = match result {
            Ok(ids) => ids,
            Err(e) => {
                notice(&format!("{}\n\n{}", t("未修改插件列表。"), t(&e)));
                vec![]
            }
        };
        if ids.is_empty() {
            self.return_to_list(saved, row);
            return;
        }
        self.bar.refresh_plugins();
        let name = if ids.len() == 1 {
            self.bar
                .catalog
                .find(&ids[0])
                .map(|i| self.bar.catalog.entries[i].display_name().to_owned())
                .unwrap_or_default()
        } else {
            String::new()
        };
        if let Some(mut state) = saved {
            state.store_tab = None;
            state.managing = true;
            state.filter = Filter::Imported;
            state.text = name;
            state.position = tools::Position::default();
            self.bar.open_with(state.anchor, Some(state));
        } else {
            self.open_bar();
            self.manage_plugins();
        }
        if let Some(index) = self.bar.catalog.find(&ids[0])
            && let Some(row) = self
                .bar
                .search
                .results
                .iter()
                .position(|a| *a == Action::Plugin(index))
        {
            self.bar.restore_index(row);
        }
        SendMessageW(self.bar.edit, EM_SETSEL, 0, -1);
    }

    pub(super) unsafe fn inspect_plugin(&mut self, index: usize, save: bool) {
        let Some(p) = self.bar.catalog.entries.get(index).cloned() else {
            return;
        };
        if save && p.system() {
            return;
        }
        let row = self.bar.search.selected;
        let saved = self.bar.snapshot();
        self.hide();
        if save {
            if let Err(e) = export(&p) {
                notice(&e)
            }
        } else {
            let version = if p.system() {
                t("内置").to_string()
            } else {
                format!("v{}", p.version)
            };
            let mut summary = format!(
                "{}  ·  {version}\n{}\n\n{}\n\n{}  {}\n{}",
                p.display_name(),
                p.id,
                p.summary(),
                t("搜索词"),
                p.aliases.join(" / "),
                permissions(&p)
            );
            if let Kind::Model(prompt) = &p.kind {
                let sample = prompt.chars().take(260).collect::<String>();
                summary.push_str(&format!("\n\n{}\n{sample}", t("模型指令")));
                if sample.len() < prompt.len() {
                    summary.push_str(t("…（导出可查看全文）"));
                }
            }
            notice(&summary);
        }
        self.return_to_list(saved, row);
    }
    pub(super) unsafe fn plugin_menu(&mut self, index: usize) {
        if (!self.bar.managing && !self.bar.grid()) || self.bar.translating {
            return;
        }
        let Some(p) = self.bar.catalog.entries.get(index) else {
            return;
        };
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        AppendMenuW(menu, MF_STRING, 1, wide(t("查看详情\tF1")).as_ptr());
        let pin = if p.pinned {
            t("移出首页\tCtrl+D")
        } else {
            t("加到首页\tCtrl+D")
        };
        AppendMenuW(menu, MF_STRING, 2, wide(pin).as_ptr());
        if !p.system() {
            AppendMenuW(menu, MF_STRING, 3, wide(t("导出插件…\tCtrl+S")).as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(
                menu,
                MF_STRING,
                4,
                wide(t("移除插件…\tCtrl+Delete")).as_ptr(),
            );
        }
        self.bar.search.select(Action::Plugin(index), self.bar.page);
        self.bar.align_page();
        self.bar.previous_row = None;
        self.bar.paint();
        let dpi = self.bar.dpi;
        let z = |n: i32| (n * dpi + 48) / 96;
        let mut pt = POINT {
            x: self.bar.width - z(20),
            y: z(114) + (self.bar.search.selected - self.bar.search.first) as i32 * z(50) + z(32),
        };
        if self.bar.grid() || self.bar.shopping() {
            pt = cursor();
        } else {
            ClientToScreen(self.bar.hwnd, &mut pt);
        }
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTALIGN | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            self.bar.hwnd,
            null(),
        );
        DestroyMenu(menu);
        match cmd {
            1 => self.inspect_plugin(index, false),
            2 => self.change_plugin(Change::Pin(index)),
            3 => self.inspect_plugin(index, true),
            4 => self.change_plugin(Change::Remove(index)),
            _ => {
                SetFocus(self.bar.edit);
            }
        }
    }
    pub(super) unsafe fn run_plugin(&mut self, index: usize) {
        let Some(p) = self.bar.catalog.entries.get(index) else {
            return;
        };
        let mut initial = String::new();
        match p.kind {
            Kind::Actions(ref ops) => {
                if !self.bar.task_available() {
                    notice(t("无法验证轻划助手，请检查组件是否完整。"));
                    return;
                }
                let menu = CreatePopupMenu();
                if menu.is_null() {
                    return;
                }
                for (i, op) in ops.iter().enumerate() {
                    let label = format!(
                        "{}  ·  {}",
                        op.title(),
                        op.summary().chars().take(48).collect::<String>()
                    )
                    .replace('&', "&&");
                    AppendMenuW(menu, MF_STRING, i + 1, wide(&label).as_ptr());
                }
                let mut pt = POINT {
                    x: self.bar.width / 2,
                    y: ((66 * self.bar.dpi) + 48) / 96,
                };
                ClientToScreen(self.bar.hwnd, &mut pt);
                let choice = TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_NONOTIFY | TPM_CENTERALIGN | TPM_RIGHTBUTTON,
                    pt.x,
                    pt.y,
                    0,
                    self.bar.hwnd,
                    null(),
                );
                DestroyMenu(menu);
                if let Some(op) = ops.get((choice as usize).wrapping_sub(1)) {
                    if op.takes_text() {
                        let value = wide(&format!("/ {} ", op.title()));
                        let b = &mut self.bar;
                        b.managing = false;
                        SetFocus(b.edit);
                        SendMessageW(b.edit, EM_SETSEL, 0, -1);
                        SendMessageW(b.edit, EM_REPLACESEL, 1, value.as_ptr() as _);
                        b.update_query(b.read());
                        b.paint();
                    } else {
                        let request = format!("snapling-action/{}", op.id);
                        self.bar.managing = false;
                        self.start_request(&request, false);
                    }
                } else {
                    SetFocus(self.bar.edit);
                }
                return;
            }
            Kind::Component => {
                let plugin = p.clone();
                self.hide();
                std::thread::spawn(move || {
                    if let Err(e) = snapling::plugins::component::launch(&plugin, &config()) {
                        notice(t(e));
                    }
                });
                return;
            }
            Kind::Window(tool) => {
                self.hide();
                local::show(self.host, tool);
                return;
            }
            Kind::Inventory => {
                self.hide();
                inventory::show(self.host);
                return;
            }
            Kind::LanTransfer => {
                self.hide();
                lan::show();
                return;
            }
            Kind::Picker => {
                self.pick_color();
                return;
            }
            Kind::Extract => {
                self.capture_mode(true);
                return;
            }
            Kind::Notes => match builtins::read_note(&note()) {
                Ok(value) => initial = value,
                Err(e) => {
                    notice(&e);
                    return;
                }
            },
            _ => {}
        }
        let b = &mut self.bar;
        b.return_query = b.read();
        b.plugin = Some(index);
        b.mode(true, &initial, b.search.position(tools::TOOLS));
    }
    pub(super) unsafe fn submit_plugin(&mut self, src: String) {
        let b = &mut self.bar;
        let Some(p) = b.active_plugin() else { return };
        if src.trim().is_empty() && !matches!(p.kind, Kind::Notes) {
            SetFocus(b.edit);
            return;
        }
        if src.chars().count() > 4096 {
            b.plugin_result(Err(t("输入超过 4096 字，请缩短后重试。").into()));
            return;
        }
        let result = match &p.kind {
            Kind::Notes => builtins::note(&note(), &src),
            Kind::Model(prompt) => {
                let Some(choice) = provider::current() else {
                    b.plugin_result(Err(t(provider::SETUP_TIP).into()));
                    return;
                };
                let message = locale::render(
                    "将插件「{}」的指令和输入的 {} 字发送给 {} / {}？可能产生费用。\n\n插件指令\n{}",
                    &[
                        p.display_name(),
                        &src.chars().count().to_string(),
                        &choice.provider,
                        &choice.model,
                        prompt,
                    ],
                );
                let prompt = prompt.clone();
                let Some(state) = b.snapshot() else { return };
                self.hide();
                let yes = confirm(t("轻划 · 本次在线处理"), &message);
                self.bar.open_with(state.anchor, Some(state));
                if !yes {
                    return;
                }
                self.bar.busy = true;
                self.bar.paint();
                self.queue(Job {
                    id: GEN.load(Ordering::Acquire),
                    input: Source::ModelPlugin {
                        choice,
                        prompt,
                        text: src,
                    },
                });
                return;
            }
            _ => p.transform(&src),
        };
        self.bar.plugin_result(result);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paged_browser_navigation() {
        for (dpi, width, height) in [
            (96, 516, 740),
            (120, 440, 620),
            (144, 400, 514),
            (168, 360, 392),
            (192, 320, 380),
            (288, 440, 480),
        ] {
            let z = |n: i32| (n * dpi + 48) / 96;
            let mut b = Bar {
                dpi,
                width: z(width),
                work: rect(0, 0, z(width + 24), z(height)),
                page: 6,
                managing: true,
                ..Default::default()
            };
            for i in 0..64 {
                let data = serde_json::json!({"schema":1,"name":format!("测试工具 {i}"),"description":"清理多余格式和多个空格",
                    "id":format!("demo.p{i}"),"version":"1.0.0","aliases":[],"steps":["trim"],"icon":"text"});
                b.catalog
                    .entries
                    .push(Plugin::parse(data.to_string().as_bytes()).unwrap());
            }
            b.prepare_mode(false, "", tools::Position::default());
            let h = b.draw(tools::TOOLS).unwrap().h;
            assert!(h < z(height));
            let pages = b.pages();
            for page in 0..pages.total() {
                let s = b.draw(tools::TOOLS).unwrap();
                assert_eq!(s.h, h);
                let range = pages.range(page);
                assert_eq!(b.search.first, range.start);
                assert!(range.contains(&b.search.selected));
                let hit = |x: i32, y: i32| b.controls.hit(POINT { x: z(x), y });
                assert_eq!(hit(201, z(80)), Action::Filter(Filter::Imported));
                assert_eq!(hit(72, z(130)), b.search.results[range.start]);
                let last = hit(75, z(130) + (pages.rows() as i32 - 1) * z(50));
                assert_eq!(
                    last,
                    if range.len() == pages.rows() {
                        b.search.results[range.end - 1]
                    } else {
                        Action::None
                    }
                );
                let btn = |action| (0..width).any(|x| hit(x, h - z(21)) == action);
                assert_eq!(btn(Action::Page(false)), page > 0);
                assert_eq!(btn(Action::Page(true)), page + 1 < pages.total());
                assert!(btn(Action::Library) && btn(Action::Back) && btn(Action::Install));
                assert_eq!(b.turn_page(true), page + 1 < pages.total());
            }
            b.edge(true);
            assert_eq!(b.search.selected, 70);
            assert!(!b.wheel(-120));
            assert!(b.wheel(120));
            assert!(b.edge(false));
            assert_eq!(b.search.first, 0);
            b.step(-1);
            assert_eq!(b.search.selected, 70);
            let pos = b.search.position(tools::TOOLS);
            b.prepare_mode(false, "", pos);
            assert_eq!(b.search.selected, 70);
            assert_eq!(b.search.first, pages.range(pages.total() - 1).start);
            b.filter = Filter::Imported;
            b.update_query("demo.p12".into());
            assert_eq!(b.search.current(), Action::Plugin(17));
            assert_eq!(b.search.first, 0);
        }
    }

    #[test]
    fn manage_search_execute_and_restore() {
        for dpi in [96, 120, 144, 192, 288] {
            let z = |n: i32| (n * dpi + 48) / 96;
            let mut b = Bar {
                dpi,
                width: z(516),
                page: 6,
                work: rect(0, 0, z(1280), z(768)),
                ..Default::default()
            };
            let sample = Plugin::parse(include_bytes!(
                "../../../skills/snapling-plugin/assets/slug.snapling"
            ))
            .unwrap();
            b.catalog.entries.push(sample);
            b.prepare_mode(false, "插件", tools::Position::default());
            assert_eq!(b.search.current(), Action::Manage);
            b.managing = true;
            b.prepare_mode(false, "", tools::Position::default());
            let save = |s: &Surface, path: &str, query: &str| {
                if dpi == 120 {
                    s.text(
                        query,
                        rect(z(60), z(16), z(375), z(27)),
                        z(17),
                        false,
                        if path == "plugins" { MUTED } else { DARK },
                        DT_SINGLELINE | DT_VCENTER,
                    );
                    save_png(
                        format!("target/{path}.png").as_ref(),
                        s.w,
                        s.h,
                        s.pixels(rect(0, 0, s.w, s.h)).unwrap(),
                    )
                    .unwrap();
                }
            };
            b.search.step(2, b.page);
            let s = b.draw(tools::TOOLS).unwrap();
            assert_eq!(
                b.controls.hit(POINT {
                    x: z(460),
                    y: z(230)
                }),
                Action::Pin(0)
            );
            assert_eq!(
                b.controls.hit(POINT {
                    x: z(455),
                    y: s.h - z(20)
                }),
                Action::Install
            );
            save(&s, "plugins", plugin_browser::PLACEHOLDER);
            b.update_query("slug".into());
            assert_eq!(b.search.results, [Action::Plugin(5)]);
            let s = b.draw(tools::TOOLS).unwrap();
            assert_eq!(
                b.controls.hit(POINT {
                    x: z(476),
                    y: z(134)
                }),
                Action::More(5)
            );
            save(&s, "plugin-user", "slug");
            b.return_query = b.query.clone();
            b.plugin = Some(5);
            let position = b.search.position(tools::TOOLS);
            b.prepare_mode(true, "Hello   Snapling 2026", position);
            let result = b.active_plugin().unwrap().transform(&b.query);
            b.plugin_result(result);
            assert!(b.valid);
            assert_eq!(b.body, "hello-snapling-2026");
            let s = b.draw(tools::TOOLS).unwrap();
            save(&s, "plugin-result", &b.query);
            b.prepare_mode(false, "slug", position);
            assert!(b.plugin.is_none());
            assert_eq!(b.search.current(), Action::Plugin(5));
            b.update_query("missing".into());
            assert_eq!(b.search.current(), Action::None);
            b.draw(tools::TOOLS).unwrap();
        }
    }
}
