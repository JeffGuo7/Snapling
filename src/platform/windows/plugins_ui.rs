//! Plugin files supply data. The host retains window, credential and consent ownership.
use super::*;
use std::path::{Path, PathBuf};
pub const REFRESH: u32 = WM_APP + 55;
static DIRTY: AtomicBool = AtomicBool::new(true);

pub fn invalidate_catalog() {
    DIRTY.store(true, Ordering::Release);
}
fn config() -> PathBuf {
    provider::config().with_file_name("plugins.json")
}
fn note() -> PathBuf {
    provider::config().with_file_name("note.txt")
}

unsafe fn confirm(title: &str, message: &str) -> bool {
    MessageBoxW(
        null_mut(),
        wide(message).as_ptr(),
        wide(title).as_ptr(),
        MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION | MB_TOPMOST,
    ) == IDYES
}
unsafe fn choose() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let mut path = vec![0u16; 32768];
    let filter = wide("轻划插件 (*.snapling)\0*.snapling\0");
    let title = wide("导入轻划插件");
    let mut dlg = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as _,
        lpstrFile: path.as_mut_ptr(),
        nMaxFile: path.len() as _,
        lpstrFilter: filter.as_ptr(),
        lpstrTitle: title.as_ptr(),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER,
        ..Default::default()
    };
    if GetOpenFileNameW(&mut dlg) == 0 {
        return None;
    }
    Some(std::ffi::OsString::from_wide(&path[..path.iter().position(|&v| v == 0)?]).into())
}
unsafe fn install(path: &Path) -> Result<Option<String>, String> {
    let p = Plugin::open(path)?;
    let mut catalog = Catalog::load(&config())?;
    let action = if let Some(i) = catalog.find(&p.id) {
        let prior = &catalog.entries[i];
        format!(
            "替换已安装的「{}」v{}（{}）？",
            prior.name,
            prior.version,
            prior.permission()
        )
    } else {
        "将这个插件加入轻划？".to_string()
    };
    let scope = if matches!(p.kind, Kind::LanTransfer) {
        "打开传文件小窗。开始共享后，持有链接的同网段设备都可收发文件。使用明文 HTTP，请仅在可信网络使用。"
    } else if matches!(p.kind, Kind::Model(_)) {
        "使用时需确认将指令和输入发给所选在线模型，可能产生费用。"
    } else {
        "仅在本机处理你主动输入的文本。"
    };
    if !confirm(
        "轻划 · 导入插件",
        &format!(
            "{action}\n\n{}   v{}\n{}\n{}\n\n{scope}",
            p.name, p.version, p.id, p.description
        ),
    ) {
        return Ok(None);
    }
    let id = p.id.clone();
    catalog.change(&config(), Change::Install(Box::new(p)))?;
    DIRTY.store(true, Ordering::Release);
    Ok(Some(id))
}
// Called by file association before single-instance handling. Only a reload
// notification crosses processes. No sender-controlled pointers or commands.
pub unsafe fn install_file(path: &Path) -> bool {
    match install(path) {
        Ok(result) => result.is_some(),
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
                    "本地便笺已清空。".into()
                } else {
                    "处理完成，结果为空。".into()
                }
            }
            Ok(v) => v,
            Err(e) => e,
        };
        unsafe { self.paint() }
    }
}

impl App {
    pub unsafe fn refresh_catalog(&mut self) {
        DIRTY.store(true, Ordering::Release);
        // A live editor retains the exact plugin that was selected.
        if self.bar.translating || self.shot.is_some() || self.card.is_some() {
            return;
        }
        self.open_bar();
    }
    pub unsafe fn manage_plugins(&mut self) {
        self.bar.refresh_plugins();
        self.bar.managing = true;
        self.bar.mode(false, "", tools::Position::default());
    }
    pub(super) unsafe fn change_plugin(&mut self, change: Change) {
        if let Change::Remove(i) = change {
            let Some(p) = self.bar.catalog.entries.get(i) else {
                return;
            };
            let message = format!("从轻划移除「{}」？\n\n保留原来的 .snapling 文件。", p.name);
            self.hide();
            let yes = confirm("轻划 · 移除插件", &message);
            if yes && let Err(e) = self.bar.catalog.change(&config(), Change::Remove(i)) {
                notice(&e);
            }
            self.open_bar();
            self.manage_plugins();
            return;
        }
        match self.bar.catalog.change(&config(), change) {
            Ok(()) => {
                self.bar.previous_row = None;
                self.bar.paint();
            }
            Err(e) => {
                self.hide();
                notice(&e);
                self.open_bar();
                self.manage_plugins();
            }
        }
    }
    pub unsafe fn import_plugin(&mut self) {
        self.hide();
        let result = choose().map(|path| install(&path));
        self.finish_import(result);
    }
    unsafe fn finish_import(&mut self, result: Option<Result<Option<String>, String>>) {
        let added = match result {
            Some(Ok(id)) => id,
            Some(Err(e)) => {
                notice(&e);
                None
            }
            None => None,
        };
        self.open_bar();
        if let Some(id) = added
            && let Some(index) = self.bar.catalog.find(&id)
        {
            let name = self.bar.catalog.entries[index].name.clone();
            self.bar.mode(false, &name, tools::Position::default());
            SendMessageW(self.bar.edit, EM_SETSEL, 0, -1);
        } else {
            self.manage_plugins();
        }
    }
    pub(super) unsafe fn run_plugin(&mut self, index: usize) {
        let Some(p) = self.bar.catalog.entries.get(index) else {
            return;
        };
        let mut initial = String::new();
        match p.kind {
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
            b.plugin_result(Err("输入超过 4096 字，请缩短后重试。".into()));
            return;
        }
        let result = match &p.kind {
            Kind::Notes => builtins::note(&note(), &src),
            Kind::Model(prompt) => {
                let Some(choice) = snapling::provider::Choice::read(&provider::config()) else {
                    b.plugin_result(Err(provider::SETUP_TIP.into()));
                    return;
                };
                let message = format!(
                    "将插件「{}」的指令和输入的 {} 字发送给 {} / {}？可能产生费用。\n\n插件指令\n{}",
                    p.name,
                    src.chars().count(),
                    choice.provider,
                    choice.model,
                    prompt
                );
                let prompt = prompt.clone();
                let Some(state) = b.snapshot() else { return };
                self.hide();
                let yes = confirm("轻划 · 本次在线处理", &message);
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
                    y: z(190)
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
            save(&s, "plugins", "搜索系统插件和已导入的插件");
            b.update_query("slug".into());
            assert_eq!(b.search.results, [Action::Plugin(5)]);
            let s = b.draw(tools::TOOLS).unwrap();
            assert_eq!(
                b.controls.hit(POINT {
                    x: z(476),
                    y: z(94)
                }),
                Action::Remove(5)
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
