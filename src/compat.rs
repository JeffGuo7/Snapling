use super::*;
use std::{
    thread::sleep,
    time::{Duration, Instant},
};
use windows_sys::Win32::System::{DataExchange::*, Memory::*, Threading::*};

// Only a gesture directed at a supported browser may take the copy path.
// No clipboard listener, polling, or key injection runs while idle.
struct Lock;
impl Lock {
    unsafe fn get(h: HWND) -> Option<Self> {
        if OpenClipboard(h) == 0 {
            None
        } else {
            Some(Self)
        }
    }
}
impl Drop for Lock {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}
struct Backup(u32, HGLOBAL);
impl Drop for Backup {
    fn drop(&mut self) {
        if !self.1.is_null() {
            unsafe {
                GlobalFree(self.1);
            }
        }
    }
}
fn supported(format: u32, name: &str) -> bool {
    matches!(format, 1 | 7 | 13 | 16)
        || (format >= 0xc000
            && matches!(
                name,
                "HTML Format"
                    | "Rich Text Format"
                    | "text/html"
                    | "text/plain"
                    | "UTF8_STRING"
                    | "UnicodeText"
                    | "Chromium Web Custom MIME Data Format Map"
                    | "CanIncludeInClipboardHistory"
                    | "CanUploadToCloudClipboard"
                    | "ExcludeClipboardContentFromMonitorProcessing"
            ))
}
unsafe fn snapshot() -> Option<Vec<Backup>> {
    let mut backups = Vec::new();
    let mut fmt = 0;
    let mut total = 0;
    loop {
        fmt = EnumClipboardFormats(fmt);
        if fmt == 0 {
            break;
        }
        let mut name = [0u16; 128];
        let len = GetClipboardFormatNameW(fmt, name.as_mut_ptr(), 128).max(0) as usize;
        let name = String::from_utf16_lossy(&name[..len]);
        if !supported(fmt, &name) {
            return None;
        }
        let m = GetClipboardData(fmt);
        if m.is_null() {
            return None;
        }
        let n = GlobalSize(m);
        if n == 0 || n > 4 * 1024 * 1024 {
            return None;
        }
        total += n;
        if total > 8 * 1024 * 1024 {
            return None;
        }
        let backup = Backup(fmt, GlobalAlloc(GMEM_MOVEABLE, n));
        if backup.1.is_null() {
            return None;
        }
        let p = GlobalLock(m);
        if p.is_null() {
            return None;
        }
        let dst = GlobalLock(backup.1);
        if !dst.is_null() {
            std::ptr::copy_nonoverlapping(p.cast::<u8>(), dst.cast::<u8>(), n);
            GlobalUnlock(backup.1);
        }
        GlobalUnlock(m);
        if dst.is_null() {
            return None;
        }
        backups.push(backup);
    }
    if backups.len() != CountClipboardFormats() as usize {
        return None;
    }
    backups.sort_by_key(|v| v.0 != 13);
    Some(backups)
}
unsafe fn restore(backups: &mut [Backup]) {
    if EmptyClipboard() == 0 {
        return;
    }
    for b in backups {
        if !SetClipboardData(b.0, b.1).is_null() {
            b.1 = null_mut()
        }
    }
}
unsafe fn pid(h: HWND) -> u32 {
    let mut id = 0;
    if !h.is_null() {
        GetWindowThreadProcessId(h, &mut id);
    }
    id
}
unsafe fn browser(id: u32) -> bool {
    let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
    if proc.is_null() {
        return false;
    }
    let mut buf = [0u16; 1024];
    let mut n = 1024;
    let ok = QueryFullProcessImageNameW(proc, 0, buf.as_mut_ptr(), &mut n);
    CloseHandle(proc);
    if ok == 0 {
        return false;
    }
    let path = String::from_utf16_lossy(&buf[..n as usize]).to_lowercase();
    matches!(
        path.rsplit('\\').next(),
        Some(
            "msedge.exe" | "chrome.exe" | "brave.exe" | "vivaldi.exe" | "opera.exe" | "firefox.exe"
        )
    )
}
pub unsafe fn is_browser(h: HWND) -> bool {
    browser(pid(h))
}
pub unsafe fn selected(owner: usize, host: usize, stale: impl Fn() -> bool) -> Option<String> {
    let id = pid(owner as _);
    if !is_browser(owner as _) {
        return None;
    }
    let same = || !stale() && GetForegroundWindow() as usize == owner;
    let started = Instant::now();
    while [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN, 67]
        .iter()
        .any(|k| GetAsyncKeyState(*k as i32) < 0)
    {
        if !same() || started.elapsed().as_millis() > 400 {
            return None;
        }
        sleep(Duration::from_millis(12))
    }
    let (mut backups, seq) = {
        let _lock = Lock::get(host as _)?;
        (snapshot()?, GetClipboardSequenceNumber())
    };
    let key = |vk, flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let keys = [
        key(VK_CONTROL, 0),
        key(67, 0),
        key(67, KEYEVENTF_KEYUP),
        key(VK_CONTROL, KEYEVENTF_KEYUP),
    ];
    if !same() || GetClipboardSequenceNumber() != seq {
        return None;
    }
    let sent = SendInput(4, keys.as_ptr(), size_of::<INPUT>() as _);
    if sent < 4 {
        if sent > 0 {
            SendInput(2, keys[2..].as_ptr(), size_of::<INPUT>() as _);
        }
        return None;
    }
    let start = Instant::now();
    while start.elapsed().as_millis() < 500 {
        sleep(Duration::from_millis(10));
        if GetClipboardSequenceNumber() == seq {
            continue;
        }
        let Some(_lock) = Lock::get(host as _) else {
            continue;
        };
        // Never read stale clipboard text or undo a copy by another program.
        if pid(GetClipboardOwner()) != id {
            return None;
        }
        let m = GetClipboardData(13);
        let mut s = String::new();
        if !m.is_null() {
            let p = GlobalLock(m) as *const u16;
            if !p.is_null() {
                let data = std::slice::from_raw_parts(p, (GlobalSize(m) / 2).min(8194));
                s = String::from_utf16_lossy(
                    &data[..data.iter().position(|&v| v == 0).unwrap_or(data.len())],
                );
                GlobalUnlock(m);
            }
        }
        restore(&mut backups);
        return if s.trim().is_empty() || !same() {
            None
        } else {
            Some(s.trim().to_string())
        };
    }
    None
}

#[cfg(test)]
#[test]
fn formats() {
    for f in [2, 8, 14, 15, 17, 0xc001] {
        assert!(!supported(f, "unknown"))
    }
    assert!(supported(13, ""));
    assert!(supported(0xc001, "HTML Format"));
}
