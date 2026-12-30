//! Desktop operations are capabilities, not strings for a shell. Only native
//! file pickers grant a path. A window action binds to an exact identity.
use super::tr;
use snapling_assistant::{Result, book::read_file};
use std::{collections::HashSet, fs, io::Write, path::Path};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    Read,
    Save,
    List,
    Clean,
    #[cfg(windows)]
    Windows,
}
impl Action {
    pub fn id(self) -> &'static str {
        match self {
            Self::Read => "system.read",
            Self::Save => "system.save",
            Self::List => "system.files",
            Self::Clean => "system.clean",
            #[cfg(windows)]
            Self::Windows => "system.windows",
        }
    }
    pub fn all() -> Vec<Self> {
        vec![
            Self::Read,
            Self::Save,
            Self::List,
            Self::Clean,
            #[cfg(windows)]
            Self::Windows,
        ]
    }
    pub fn empty(self) -> bool {
        !matches!(self, Self::Save | Self::Clean)
    }
}
pub fn clean(input: &str) -> String {
    let mut seen = HashSet::new();
    input
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && seen.insert(*s))
        .collect::<Vec<_>>()
        .join("\n")
}
fn read(p: &Path) -> Result<String> {
    if !p.extension().and_then(|s| s.to_str()).is_some_and(|s| {
        ["txt", "md", "csv", "json", "tsv", "log"]
            .iter()
            .any(|e| s.eq_ignore_ascii_case(e))
    }) {
        return Err("fileType");
    }
    let bytes = read_file(p, 64 * 1024).map_err(|_| "fileType")?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| "fileType")?
        .trim_start_matches('\u{feff}');
    if text.contains('\0') {
        return Err("fileType");
    }
    Ok(text.into())
}
fn save(p: &Path, text: &str) -> Result<()> {
    if !p.extension().is_some_and(|s| s.eq_ignore_ascii_case("txt"))
        || p.file_name()
            .is_none_or(|s| s.to_string_lossy().contains(':'))
    {
        return Err("saveError");
    }
    let mut tmp =
        tempfile::NamedTempFile::new_in(p.parent().ok_or("saveError")?).map_err(|_| "saveError")?;
    tmp.write_all(text.as_bytes())
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|_| "saveError")?;
    tmp.persist_noclobber(p).map_err(|_| "saveError")?;
    Ok(())
}
fn list(p: &Path, filter: &str, stop: &impl Fn() -> bool) -> Result<String> {
    let mut entries = Vec::new();
    let filter = filter.trim().to_lowercase();
    for (index, f) in fs::read_dir(p).map_err(|_| "fileType")?.enumerate() {
        if stop() {
            return Err("cancelled");
        }
        if index >= 10000 || entries.len() >= 500 {
            return Err("tooBig");
        }
        let f = f.map_err(|_| "fileType")?;
        let name = f.file_name().to_string_lossy().replace(['\n', '\r'], " ");
        if name.to_lowercase().contains(&filter) && f.file_type().is_ok_and(|t| t.is_file()) {
            entries.push(name)
        }
    }
    entries.sort();
    if entries.is_empty() {
        return Err("noMatches");
    }
    Ok(entries.join("\n"))
}
#[derive(Debug)]
pub enum Job {
    File(Action),
    #[cfg(windows)]
    Window(windows::Target),
}
impl Job {
    pub fn prepare(op: Action, input: &str) -> Result<(Self, String)> {
        #[cfg(windows)]
        if op == Action::Windows {
            let target = windows::prepare(input)?;
            let shown = target.preview();
            return Ok((Self::Window(target), shown));
        }
        Ok((Self::File(op), format!("{}\n{}", tr(op.id()), input)))
    }
    pub fn execute(self, input: &str, stop: &impl Fn() -> bool) -> Result<String> {
        if stop() {
            return Err("cancelled");
        }
        let dialog = rfd::FileDialog::new();
        match self {
            Job::File(Action::Read) => {
                let path = dialog
                    .add_filter("UTF-8", &["txt", "md", "csv", "json", "log", "tsv"])
                    .pick_file()
                    .ok_or("cancelled")?;
                if stop() {
                    return Err("cancelled");
                }
                read(&path)
            }
            Job::File(Action::Save) => {
                let path = dialog
                    .set_file_name("Snapling.txt")
                    .add_filter("TXT", &["txt"])
                    .save_file()
                    .ok_or("cancelled")?;
                if stop() {
                    return Err("cancelled");
                }
                save(&path, input)?;
                Ok(format!(
                    "{} · {}",
                    tr("saved"),
                    path.file_name().unwrap_or_default().to_string_lossy()
                ))
            }
            Job::File(Action::List) => {
                let path = dialog.pick_folder().ok_or("cancelled")?;
                list(&path, input, stop)
            }
            #[cfg(windows)]
            Job::Window(w) => w.apply(),
            _ => Err("invalid"),
        }
    }
}
#[cfg(windows)]
pub mod windows {
    use super::*;
    use windows_sys::Win32::{
        Foundation::*,
        Graphics::{
            Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
            Gdi::*,
        },
        UI::WindowsAndMessaging::*,
    };
    #[derive(Debug, Clone, PartialEq)]
    struct Identity {
        handle: isize,
        pid: u32,
        title: String,
    }
    fn identify(hwnd: HWND) -> Option<Identity> {
        // SAFETY: read only top-level windows, bounded local buffers.
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == 0
                || pid == std::process::id()
                || IsWindowVisible(hwnd) == 0
                || windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(hwnd) == 0
                || GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0
                || GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_CAPTION != WS_CAPTION
            {
                return None;
            }
            let mut cloaked = 0u32;
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_CLOAKED as u32,
                (&mut cloaked as *mut u32).cast(),
                4,
            );
            if cloaked != 0 {
                return None;
            }
            let mut buffer = [0u16; 513];
            let n = GetWindowTextW(hwnd, buffer.as_mut_ptr(), 513);
            if !(1..512).contains(&n) {
                return None;
            }
            let title = String::from_utf16_lossy(&buffer[..n as usize]);
            if title.trim().is_empty() || title.chars().any(char::is_control) {
                return None;
            }
            Some(Identity {
                handle: hwnd as isize,
                pid,
                title,
            })
        }
    }
    unsafe extern "system" fn collect(h: HWND, data: LPARAM) -> i32 {
        // SAFETY: EnumWindows invokes this synchronously with windows()'s vector.
        let out = unsafe { &mut *(data as *mut Vec<Identity>) };
        if let Some(item) = identify(h) {
            out.push(item)
        }
        i32::from(out.len() < 128)
    }
    fn windows() -> Vec<Identity> {
        let mut v = vec![];
        unsafe {
            EnumWindows(Some(collect), (&mut v as *mut Vec<Identity>) as isize);
        }
        v
    }
    #[derive(Debug)]
    pub struct Target {
        window: Option<Identity>,
        verb: &'static str,
    }
    pub fn prepare(input: &str) -> Result<Target> {
        if input.trim().is_empty() {
            return Ok(Target {
                window: None,
                verb: "listWindows",
            });
        }
        let (action, query) = input.trim().split_once(' ').ok_or("windowHint")?;
        let verb = match action {
            v if v == tr("left") => "left",
            v if v == tr("right") => "right",
            v if v == tr("maximize") => "maximize",
            v if v == tr("restore") => "restore",
            v if v == tr("focus") => "focus",
            "左" | "左半屏" | "左侧" | "left" => "left",
            "右" | "右半屏" | "右侧" | "right" => "right",
            "最大化" | "maximize" => "maximize",
            "还原" | "restore" => "restore",
            "切换" | "focus" => "focus",
            _ => return Err("windowHint"),
        };
        let fragment = query.trim().to_lowercase();
        if fragment.is_empty() {
            return Err("windowHint");
        }
        let mut matches = windows()
            .into_iter()
            .filter(|i| i.title.to_lowercase().contains(&fragment));
        let item = matches.next().ok_or("noMatches")?;
        if matches.next().is_some() {
            return Err("ambiguous");
        }
        Ok(Target {
            window: Some(item),
            verb,
        })
    }
    impl Target {
        pub fn preview(&self) -> String {
            if let Some(w) = &self.window {
                format!("{} · {}  (PID {})", tr(self.verb), w.title, w.pid)
            } else {
                tr("listWindows").into()
            }
        }
        pub fn apply(self) -> Result<String> {
            let Some(w) = self.window else {
                return Ok(windows()
                    .iter()
                    .map(|i| i.title.as_str())
                    .collect::<Vec<_>>()
                    .join("\n"));
            };
            let h = w.handle as HWND;
            if identify(h).as_ref() != Some(&w) {
                return Err("stale");
            }
            // SAFETY: revalidated HWND. Only supported placement commands, no keyboard input.
            unsafe {
                match self.verb {
                    "left" | "right" => {
                        let mut m = MONITORINFO {
                            cbSize: size_of::<MONITORINFO>() as u32,
                            ..Default::default()
                        };
                        if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m)
                            == 0
                        {
                            return Err("windowError");
                        }
                        let r = m.rcWork;
                        let half = (r.right - r.left) / 2;
                        if IsIconic(h) != 0 || IsZoomed(h) != 0 {
                            ShowWindowAsync(h, SW_RESTORE);
                            std::thread::sleep(std::time::Duration::from_millis(90));
                        }
                        if identify(h).as_ref() != Some(&w) {
                            return Err("stale");
                        }
                        let x = if self.verb == "left" {
                            r.left
                        } else {
                            r.right - half
                        };
                        if SetWindowPos(
                            h,
                            std::ptr::null_mut(),
                            x,
                            r.top,
                            half,
                            r.bottom - r.top,
                            SWP_NOACTIVATE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS,
                        ) == 0
                        {
                            return Err("windowError");
                        }
                        std::thread::sleep(std::time::Duration::from_millis(140));
                        let mut rect = RECT::default();
                        if GetWindowRect(h, &mut rect) == 0
                            || (rect.left - x).abs() > 16
                            || (rect.right - rect.left - half).abs() > 16
                            || (rect.top - r.top).abs() > 16
                            || (rect.bottom - r.bottom).abs() > 16
                        {
                            return Err("windowError");
                        }
                    }
                    "maximize" | "restore" => {
                        let max = self.verb == "maximize";
                        ShowWindowAsync(h, if max { SW_MAXIMIZE } else { SW_RESTORE });
                        std::thread::sleep(std::time::Duration::from_millis(220));
                        if (IsZoomed(h) != 0) != max || IsIconic(h) != 0 {
                            return Err("windowError");
                        }
                    }
                    "focus" => {
                        if IsIconic(h) != 0 {
                            ShowWindowAsync(h, SW_RESTORE);
                        }
                        if SetForegroundWindow(h) == 0 {
                            return Err("windowError");
                        }
                    }
                    _ => return Err("invalid"),
                }
            }
            Ok(format!("{} · {}", tr(self.verb), w.title))
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn granted_files_only_no_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("test.txt");
        save(&p, "one\ntwo").unwrap();
        assert!(save(&p, "replacement").is_err());
        assert_eq!(read(&p).unwrap(), "one\ntwo");
        assert!(save(&dir.path().join("test.exe"), "bad").is_err());
        assert_eq!(list(dir.path(), "te", &|| false).unwrap(), "test.txt");
        assert_eq!(clean("  a \n  \na\nA\nb "), "a\nA\nb");
    }
}
