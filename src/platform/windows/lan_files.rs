//! The peer may suggest a display name, never a destination directory.
use super::*;
use std::path::Path;

use super::files::{BAD_PATH, path_text, selection};
fn unsafe_char(c: char) -> bool {
    c.is_control()
        || r#"<>:"/\|?*"#.contains(c)
        || matches!(c, '\u{061c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

fn suggested_name(raw: &str) -> String {
    let leaf = raw.rsplit(['/', '\\']).next().unwrap_or_default();
    let name = leaf
        .trim()
        .trim_end_matches(['.', ' '])
        .replace(unsafe_char, "_");
    if name.is_empty() || name.encode_utf16().count() > 255 {
        return t("收到的文件").into();
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|p| {
        stem.strip_prefix(p)
            .is_some_and(|s| s.chars().count() == 1 && "123456789¹²³".contains(s))
    }) {
        format!("_{name}")
    } else {
        name
    }
}

fn risky(name: &str) -> bool {
    let ext = name
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    "exe com scr msi msp msix appx bat cmd ps1 vbs vbe js jse wsf wsh hta lnk url scf reg cpl dll jar chm pif inf sct application appref-ms"
        .split_whitespace().any(|suffix| suffix == ext)
}

unsafe fn dialog(owner: HWND, suggested: Option<&str>) -> Result<Vec<u16>, String> {
    let mut buf = vec![0u16; 65536];
    let mut flags = OFN_EXPLORER
        | OFN_PATHMUSTEXIST
        | OFN_NOCHANGEDIR
        | OFN_HIDEREADONLY
        | OFN_DONTADDTORECENT
        | OFN_NODEREFERENCELINKS;
    let title = if let Some(raw) = suggested {
        flags |= OFN_NOTESTFILECREATE;
        let name = wide(&suggested_name(raw));
        buf[..name.len()].copy_from_slice(&name);
        wide(t("另存为新文件"))
    } else {
        flags |= OFN_FILEMUSTEXIST | OFN_ALLOWMULTISELECT;
        wide(t("选择要发送的文件"))
    };
    let filter = wide(&format!("{}\0*.*\0", t("所有文件")));
    let mut dlg = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as _,
        hwndOwner: owner,
        lpstrFile: buf.as_mut_ptr(),
        nMaxFile: buf.len() as _,
        lpstrFilter: filter.as_ptr(),
        lpstrTitle: title.as_ptr(),
        Flags: flags,
        ..Default::default()
    };
    let ok = if suggested.is_some() {
        GetSaveFileNameW(&mut dlg)
    } else {
        GetOpenFileNameW(&mut dlg)
    };
    if ok != 0 {
        return Ok(buf);
    }
    match CommDlgExtendedError() {
        0 => Ok(Vec::new()),
        FNERR_BUFFERTOOSMALL => Err(t("文件路径过长，请分批选择。").into()),
        _ => Err(t("文件选择窗口出错，请重试。").into()),
    }
}

pub unsafe fn select(owner: HWND) -> Result<Vec<String>, String> {
    let buf = dialog(owner, None)?;
    if buf.is_empty() {
        return Ok(vec![]);
    }
    selection(&buf)
}

pub unsafe fn save(owner: HWND, suggested: &str) -> Result<Option<String>, String> {
    let buf = dialog(owner, Some(suggested))?;
    if buf.is_empty() {
        return Ok(None);
    }
    let path = path_text(&buf[..buf.iter().position(|&v| v == 0).ok_or(BAD_PATH)?])?;
    let target = Path::new(&path);
    let name = target
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or(BAD_PATH)?;
    if name != suggested_name(name) {
        return Err(t("文件名包含无效字符，请重新命名。").into());
    }
    // The helper uses exclusive creation even if this check races another save.
    if target.try_exists().map_err(|_| t("无法检查保存位置。"))? {
        return Err(t("已有同名文件，请另选名称或目录。").into());
    }
    if risky(name)
        && MessageBoxW(
            owner,
            wide(&locale::render(
                "「{}」可能运行程序或修改系统。仅在确认来源可信时保存。继续吗？",
                &[name],
            ))
            .as_ptr(),
            wide(t("轻划 · 保存文件")).as_ptr(),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
        ) != IDYES
    {
        return Ok(None);
    }
    Ok(Some(path))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remote_names_are_plain_leaves() {
        assert_eq!(suggested_name("..\\..//报告.pdf"), "报告.pdf");
        assert_eq!(suggested_name("COM1.txt"), "_COM1.txt");
        assert_eq!(suggested_name("文件:隐藏"), "文件_隐藏");
        assert_eq!(suggested_name(".."), "收到的文件");
        let name = suggested_name("照片\u{202e}fdp.EXE. ");
        assert_eq!(name, "照片_fdp.EXE");
        assert!(risky(&name));
        assert!(!risky("报告.pdf"));
    }
}
