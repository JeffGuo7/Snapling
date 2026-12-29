//! The folder picker is the only source of roots. No path may come from a manifest.
use super::*;
use ops::shelf::{Clips as Snippets, Matches};

#[derive(Default)]
pub(super) struct Shelf {
    pub selected: usize,
    pub preview: Option<snapling::ocr::Crop>,
    pub rows: Matches,
    root: Option<PathBuf>,
    clips: Snippets,
}
unsafe fn folder(h: HWND) -> Result<Option<PathBuf>> {
    #[cfg(test)]
    if std::env::var_os("SNAPLING_QA_DESKTOP").is_some() {
        return Ok(Some(std::env::current_dir().unwrap().join("drop")));
    }
    use windows::Win32::{System::Com::*, UI::Shell::*};
    let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    init.ok().map_err(|_| BAD)?;
    let result = (|| -> windows::core::Result<Option<PathBuf>> {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(
            dialog.GetOptions()?
                | FOS_PICKFOLDERS
                | FOS_FORCEFILESYSTEM
                | FOS_DONTADDTORECENT
                | FOS_NODEREFERENCELINKS,
        )?;
        if let Err(e) = dialog.Show(Some(windows::Win32::Foundation::HWND(h))) {
            if e.code().0 as u32 == 0x800704c7 {
                return Ok(None);
            }
            return Err(e);
        }
        let value = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let name = value.to_string();
        CoTaskMemFree(Some(value.0.cast()));
        Ok(Some(PathBuf::from(name?)))
    })();
    CoUninitialize();
    result.map_err(|_| BAD)
}

impl State {
    fn count(&self) -> usize {
        if self.tool == Clips {
            self.shelf.clips.items().len()
        } else {
            self.shelf.rows.paths.len()
        }
    }
    pub(super) fn paint_shelf(&mut self, s: &Surface, dpi: i32) {
        let z = |x: i32| (x * dpi + 48) / 96;
        let n = self.count();
        let clips = self.tool == Clips;
        let sel = self.shelf.selected;
        let ready = self.task.is_none();
        let first = sel / 5 * 5;
        let mut control = |x, y, w, act: Act, label: &str, primary: bool, enabled: bool| {
            let r = rect(z(x), z(y), z(w), z(34));
            let active = enabled && ready;
            let bg = if !active {
                SOFT
            } else if primary {
                TEAL
            } else if self.hot == Some(act) {
                color(0xc4ebe4)
            } else {
                MINT
            };
            s.rounded(r, z(8), bg);
            s.label(
                label,
                r,
                z(13),
                if !active {
                    MUTED
                } else if primary {
                    WHITE
                } else {
                    TEAL
                },
                true,
            );
            if active {
                self.buttons.push((r, act))
            }
        };
        control(
            22,
            165,
            172,
            if clips { Act::Clear } else { Act::Add },
            t(if clips { "清空" } else { "选择文件夹" }),
            false,
            !clips || n > 0,
        );
        control(
            205,
            165,
            126,
            Act::Run,
            t(if clips { "暂存" } else { "搜索" }),
            true,
            true,
        );
        control(608, 165, 46, Act::Prev, "↑", false, sel > 0);
        control(664, 165, 46, Act::Next, "↓", false, sel + 1 < n);
        let label = format!(
            "{} / {}  {}",
            if n == 0 { 0 } else { sel + 1 },
            n,
            if self.shelf.rows.partial {
                t("仅显示部分结果")
            } else {
                ""
            }
        );
        s.label(
            &label,
            rect(z(336), z(165), z(266), z(34)),
            z(13),
            MUTED,
            false,
        );
        control(
            561,
            458,
            149,
            Act::Copy,
            t(if clips { "复制" } else { "复制路径" }),
            true,
            n > 0,
        );
        if !clips {
            control(410, 458, 140, Act::Reveal, t("打开目录"), false, n > 0)
        }
        if self.tool == Shots {
            control(
                264,
                458,
                136,
                Act::Preview,
                t(if self.shelf.preview.is_some() {
                    "返回列表"
                } else {
                    "预览图片"
                }),
                false,
                n > 0,
            );
        }
        if let Some(image) = &self.shelf.preview {
            let scale =
                (z(684) as f64 / image.width as f64).min(z(220) as f64 / image.height as f64);
            let width = (image.width as f64 * scale).round().max(1.) as i32;
            let height = (image.height as f64 * scale).round().max(1.) as i32;
            let _ = picture::blit(
                s,
                image,
                &image.pixels,
                rect((z(W) - width) / 2, z(324) - height / 2, width, height),
            );
        } else {
            for i in first..n.min(first + 5) {
                let y = 210 + (i - first) as i32 * 46;
                let r = rect(z(22), z(y), z(688), z(44));
                let action = Act::Row(i);
                if ready {
                    self.buttons.push((r, action))
                }
                s.rounded(
                    r,
                    z(7),
                    if sel == i {
                        MINT
                    } else if self.hot == Some(action) {
                        SOFT
                    } else {
                        WHITE
                    },
                );
                let (name, path) = if clips {
                    (self.shelf.clips.items()[i].as_str(), "")
                } else {
                    let file = &self.shelf.rows.paths[i];
                    (
                        file.file_name()
                            .unwrap_or_default()
                            .to_str()
                            .unwrap_or_default(),
                        file.parent().and_then(|p| p.to_str()).unwrap_or_default(),
                    )
                };
                let style = DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX;
                s.text(
                    name,
                    rect(z(34), z(y), z(660), z(if clips { 44 } else { 24 })),
                    z(14),
                    true,
                    DARK,
                    style,
                );
                if !clips {
                    s.text(
                        path,
                        rect(z(34), z(y + 22), z(660), z(20)),
                        z(12),
                        false,
                        MUTED,
                        style,
                    );
                }
            }
        }
        let info = if self.info.is_empty() && self.tool == Shots {
            self.shelf
                .rows
                .paths
                .get(sel)
                .and_then(|f| f.file_name()?.to_str())
                .unwrap_or("")
        } else if self.info.is_empty() && !clips {
            t("选择结果后可复制完整路径")
        } else {
            &self.info
        };
        s.text(
            info,
            rect(
                z(22),
                z(457),
                z(if self.tool == Shots { 233 } else { 380 }),
                z(36),
            ),
            z(13),
            false,
            TEAL,
            DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    }
    pub(super) unsafe fn shelf_action(&mut self, h: HWND, act: Act, text: String) -> Result<()> {
        let n = self.count();
        let sel = self.shelf.selected;
        self.info.clear();
        if matches!(act, Act::Prev | Act::Next | Act::Run | Act::Add) {
            self.shelf.preview = None
        }
        match act {
            Act::Preview if self.tool == Shots && sel < n => {
                if self.shelf.preview.take().is_none() {
                    let path = self.shelf.rows.paths[sel].clone();
                    self.launch(h, move || {
                        let mut image = ops::thumbnail(&path)?.into_rgba8();
                        for pixel in image.pixels_mut() {
                            pixel.0.swap(0, 2)
                        }
                        Ok(Work::Preview(snapling::ocr::Crop {
                            width: image.width() as _,
                            height: image.height() as _,
                            pixels: image.into_raw(),
                        }))
                    })?;
                }
            }
            Act::Prev => self.shelf.selected = sel.saturating_sub(1),
            Act::Next => self.shelf.selected = (sel + 1).min(n.saturating_sub(1)),
            Act::Row(i) if i < n => self.shelf.selected = i,
            Act::Clear => {
                self.shelf = Shelf::default();
                SetWindowTextW(self.edits[0], wide("").as_ptr());
            }
            Act::Copy if sel < n => {
                let value = if self.tool == Clips {
                    &self.shelf.clips.items()[sel]
                } else {
                    self.shelf.rows.paths[sel].to_str().ok_or(BAD)?
                };
                if !copy_text(h, value) {
                    return Err("剪贴板正忙，请重试。");
                }
                self.info = t("已复制").into();
            }
            Act::Reveal if sel < n => {
                let dir = self.shelf.rows.paths[sel].parent().ok_or(BAD)?;
                ops::shelf::directory(dir)?;
                if ShellExecuteW(
                    h,
                    wide("open").as_ptr(),
                    wide(dir.to_str().ok_or(BAD)?).as_ptr(),
                    null(),
                    null(),
                    SW_SHOWNORMAL,
                ) as usize
                    <= 32
                {
                    return Err(BAD);
                }
            }
            Act::Run if self.tool == Clips => {
                self.shelf.clips.push(&text)?;
                self.shelf.selected = 0;
                SetWindowTextW(self.edits[0], wide("").as_ptr());
            }
            Act::Add | Act::Run => {
                if act == Act::Add || self.shelf.root.is_none() {
                    let Some(dir) = folder(h)? else { return Ok(()) };
                    ops::shelf::directory(&dir)?;
                    self.shelf.root = Some(dir);
                }
                let dir = self.shelf.root.clone().ok_or(BAD)?;
                let images = self.tool == Shots;
                self.shelf.rows = Matches::default();
                self.shelf.selected = 0;
                self.launch(h, move || {
                    ops::shelf::search(&dir, &text, images).map(Work::Matches)
                })?;
            }
            _ => (),
        }
        Ok(())
    }
}
