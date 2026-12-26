//! Decode a native multiselect dialog, a file drop or an explicit Explorer paste.
use super::*;
use std::path::Path;
use windows_sys::Win32::System::DataExchange::*;
const LIMIT: usize = 64;
const TOO_MANY: &str = "一次最多选择 64 个文件。";
pub(super) const BAD_PATH: &str = "无法读取文件路径，请重新选择。";

pub(super) fn path_text(raw: &[u16]) -> Result<String, String> {
    let value = String::from_utf16(raw).map_err(|_| BAD_PATH)?;
    if !Path::new(&value).is_absolute() {
        return Err(BAD_PATH.into());
    }
    Ok(value)
}

// Explorer returns one complete path or a directory followed by leaf names.
pub(super) fn selection(buf: &[u16]) -> Result<Vec<String>, String> {
    let mut parts = buf.split(|&v| v == 0).take_while(|p| !p.is_empty());
    let first = path_text(parts.next().ok_or(BAD_PATH)?)?;
    let mut paths = Vec::new();
    for part in parts {
        if paths.len() == LIMIT {
            return Err(TOO_MANY.into());
        }
        let leaf = String::from_utf16(part).map_err(|_| BAD_PATH)?;
        if leaf.contains(['/', '\\', ':']) || matches!(leaf.as_str(), "." | "..") {
            return Err(BAD_PATH.into());
        }
        paths.push(
            Path::new(&first)
                .join(leaf)
                .into_os_string()
                .into_string()
                .map_err(|_| BAD_PATH)?,
        );
    }
    if paths.is_empty() {
        paths.push(first);
    }
    Ok(paths)
}

unsafe fn from_handle(drop: HDROP) -> Result<Vec<String>, String> {
    let count = DragQueryFileW(drop, u32::MAX, null_mut(), 0);
    if count > LIMIT as u32 {
        Err(TOO_MANY.into())
    } else {
        (0..count)
            .map(|i| {
                let len = DragQueryFileW(drop, i, null_mut(), 0);
                if !(1..=32767).contains(&len) {
                    return Err(BAD_PATH.into());
                }
                let mut buf = vec![0u16; len as usize + 1];
                if DragQueryFileW(drop, i, buf.as_mut_ptr(), len + 1) != len {
                    return Err(BAD_PATH.into());
                }
                path_text(&buf[..len as usize])
            })
            .collect()
    }
}

pub unsafe fn dropped(drop: HDROP) -> Result<Vec<String>, String> {
    let paths = from_handle(drop);
    DragFinish(drop);
    paths
}

const CF_HDROP: u32 = 15;
pub unsafe fn has_files() -> bool {
    IsClipboardFormatAvailable(CF_HDROP) != 0
}
pub unsafe fn paste(owner: HWND) -> Result<Vec<String>, String> {
    if OpenClipboard(owner) == 0 {
        return Err(t("剪贴板正忙，请重试。").into());
    }
    let handle = GetClipboardData(CF_HDROP);
    // The clipboard owns this handle. Never finish or free it.
    let paths = if handle.is_null() {
        Err(t("请先在文件夹中复制插件文件。").into())
    } else {
        from_handle(handle)
    };
    CloseClipboard();
    paths
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_multiple_and_limit() {
        assert_eq!(
            selection(&wide("C:\\资料\\a 1.txt")).unwrap(),
            ["C:\\资料\\a 1.txt"]
        );
        assert_eq!(
            selection(&wide("C:\\资料\0a 1.txt\0📄.txt\0")).unwrap(),
            ["C:\\资料\\a 1.txt", "C:\\资料\\📄.txt"]
        );
        assert!(selection(&wide("C:\\目录\0..\\秘密\0")).is_err());
        for count in [64, 65] {
            assert_eq!(
                selection(&wide(&format!("C:\\资料\0{}", "a\0".repeat(count)))).is_ok(),
                count == 64
            );
        }
    }
}
