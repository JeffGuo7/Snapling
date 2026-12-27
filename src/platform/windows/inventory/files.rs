use super::*;
use std::{fs::OpenOptions, io::Write};
use windows_sys::Win32::System::{DataExchange::*, Memory::*};

pub unsafe fn choose(owner: HWND, save: bool) -> Result<Option<PathBuf>> {
    // Only the isolated UI test binary substitutes the native Save As dialog.
    #[cfg(test)]
    if save && std::env::var_os("SNAPLING_QA_DESKTOP").is_some() {
        return Ok(Some(std::env::current_dir().unwrap().join("report.xlsx")));
    }
    let mut path = vec![0u16; 32768];
    let (caption, filter) = if save {
        let name = wide("Snapling-inventory.xlsx");
        path[..name.len()].copy_from_slice(&name);
        ("导出到新工作簿", "Excel (*.xlsx)\0*.xlsx\0")
    } else {
        ("打开库存表", "Excel / CSV / TSV\0*.xlsx;*.csv;*.tsv\0")
    };
    let title = wide(t(caption));
    let mask = wide(filter);
    let ext = wide("xlsx");
    let mut dlg = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as _,
        hwndOwner: owner,
        lpstrFile: path.as_mut_ptr(),
        nMaxFile: path.len() as _,
        lpstrFilter: mask.as_ptr(),
        lpstrTitle: title.as_ptr(),
        lpstrDefExt: ext.as_ptr(),
        Flags: OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | OFN_EXPLORER
            | OFN_DONTADDTORECENT
            | OFN_NODEREFERENCELINKS
            | if save {
                OFN_NOTESTFILECREATE
            } else {
                OFN_FILEMUSTEXIST
            },
        ..Default::default()
    };
    let success = if save {
        GetSaveFileNameW(&mut dlg)
    } else {
        GetOpenFileNameW(&mut dlg)
    };
    if success == 0 {
        if CommDlgExtendedError() == 0 {
            return Ok(None);
        }
        return Err("无法打开文件窗口，请重试。");
    }
    let len = path
        .iter()
        .position(|&c| c == 0)
        .ok_or("无法读取文件路径，请重新选择。")?;
    let file = PathBuf::from(
        String::from_utf16(&path[..len]).map_err(|_| "无法读取文件路径，请重新选择。")?,
    );
    local(&file)?;
    Ok(Some(file))
}

pub fn local(path: &std::path::Path) -> Result<()> {
    use std::path::{Component, Prefix};
    if !path.is_absolute()
        || !matches!(path.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(),Prefix::Disk(_)))
        || path.to_string_lossy().matches(':').count() != 1
    {
        return Err("请先将文件保存到本机。");
    }
    Ok(())
}

pub fn save(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    local(path)?;
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("xlsx"))
    {
        return Err("请使用 .xlsx 扩展名。");
    }
    let mut out = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                "文件已存在，请换一个新文件名。"
            } else {
                "无法导出结果，请检查文件和磁盘空间。"
            }
        })?;
    if out.write_all(bytes).and_then(|_| out.sync_all()).is_err() {
        drop(out);
        let _ = std::fs::remove_file(path);
        return Err("无法导出结果，请检查文件和磁盘空间。");
    }
    Ok(())
}

pub unsafe fn clipboard(h: HWND) -> Result<String> {
    if OpenClipboard(h) == 0 {
        return Err("剪贴板正忙，请重试。");
    }
    let handle = GetClipboardData(13);
    let ptr = GlobalLock(handle).cast::<u16>();
    let error = "请先复制包含货号和数量的表格区域。";
    let result = if ptr.is_null() {
        Err(error)
    } else {
        let slice =
            std::slice::from_raw_parts(ptr, (GlobalSize(handle) / 2).min(core::MAX_BYTES + 1));
        let value = match slice.iter().position(|&v| v == 0) {
            Some(len) => String::from_utf16(&slice[..len]).map_err(|_| error),
            None => Err("表格过大，请拆分后重试。"),
        };
        GlobalUnlock(handle);
        value
    };
    CloseClipboard();
    result
}
