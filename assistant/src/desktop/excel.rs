//! Read-only bridge to a user-picked *window*, never GetActiveObject.
//! Only asks Excel for workbook identity, saved state, active sheet and cell coordinates. The
//! API has no property PUT or method call. Drafts always export a new file.
use serde::{Deserialize, Serialize};
use snapling_assistant::Result;
use std::{
    io::{Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::HWND as NativeHwnd,
        System::{
            Com::{
                COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize, DISPATCH_PROPERTYGET,
                DISPPARAMS, IDispatch,
            },
            Variant::VARIANT,
        },
        UI::Accessibility::AccessibleObjectFromWindow,
    },
    core::{BSTR, GUID, Interface, PCWSTR, w},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM},
    System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    },
    UI::WindowsAndMessaging::{
        EnumChildWindows, EnumWindows, GetClassNameW, GetWindowTextW, GetWindowThreadProcessId,
        IsWindowVisible, OBJID_NATIVEOM,
    },
};

const GONE: &str = "excelBusy";
const SAVE: &str = "excelUnsaved";
const LOCAL: &str = "excelLocal";
const LIMIT: usize = 32;

#[derive(Clone)]
pub(super) struct Candidate {
    hwnd: usize,
    pid: u32,
    pub title: String,
}
#[derive(Serialize, Deserialize, Debug)]
pub(super) struct Identity {
    pub path: PathBuf,
    pub sheet: String,
    pub cursor: Option<(u32, u32)>,
}

fn class_is(hwnd: HWND, expected: &str) -> bool {
    let mut name = [0u16; 32];
    // SAFETY: class name is copied into a bounded local buffer.
    let n = unsafe { GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32) };
    n > 0
        && name[..n as usize]
            .iter()
            .copied()
            .eq(expected.encode_utf16())
}
fn pid_of(hwnd: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: Windows validates the handle and writes one DWORD on success.
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    pid
}
fn excel_process(pid: u32) -> bool {
    // SAFETY: query-only process handle, no process memory is read. The
    // fixed buffer size is in UTF-16 code units, excluding the terminator.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut buf = [0u16; 2048];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut n);
        CloseHandle(handle);
        ok != 0
            && Path::new(&String::from_utf16_lossy(&buf[..n as usize]))
                .file_name()
                .is_some_and(|s| s.eq_ignore_ascii_case("excel.exe"))
    }
}
fn title(hwnd: HWND) -> Option<String> {
    let mut buf = [0u16; 512];
    // SAFETY: only query the top-level window title of a verified Excel PID.
    let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    (len > 0).then(|| String::from_utf16_lossy(&buf[..len as usize]))
}
unsafe extern "system" fn collect(h: HWND, ctx: LPARAM) -> i32 {
    #[cfg(debug_assertions)]
    if let Ok(filter) = std::env::var("SNAPLING_QA_EXCEL_PID")
        && filter.parse::<u32>() != Ok(pid_of(h))
    {
        return 1;
    }
    // SAFETY: synchronous callback; supplied by candidates, lives until
    // EnumWindows returns. No references escape or go to other threads.
    let candidates = unsafe { &mut *(ctx as *mut Vec<Candidate>) };
    if unsafe { IsWindowVisible(h) } != 0 && class_is(h, "XLMAIN") {
        let pid = pid_of(h);
        if excel_process(pid)
            && let Some(title) = title(h)
        {
            candidates.push(Candidate {
                hwnd: h as usize,
                pid,
                title,
            });
        }
    }
    i32::from(candidates.len() < LIMIT)
}
pub(super) fn candidates() -> Vec<Candidate> {
    let mut found = Vec::new();
    // SAFETY: the callback is scoped to this enumeration.
    unsafe { EnumWindows(Some(collect), (&mut found as *mut Vec<Candidate>) as isize) };
    found
}
unsafe extern "system" fn child(h: HWND, ctx: LPARAM) -> i32 {
    // SAFETY: synchronous callback with pointer to the local Vec in probe.
    if unsafe { IsWindowVisible(h) } != 0 && class_is(h, "EXCEL7") {
        unsafe { (&mut *(ctx as *mut Vec<HWND>)).push(h) };
    }
    1
}

fn get(obj: &IDispatch, name: PCWSTR) -> Result<VARIANT> {
    let mut id = 0;
    let mut value = VARIANT::default();
    let iid = GUID::zeroed();
    // SAFETY: all names are static nul-terminated wide strings. Property
    // retrieval has no arguments. VARIANT releases its reference on drop.
    unsafe {
        obj.GetIDsOfNames(&iid, &name, 1, 0x0409, &mut id)
            .map_err(|_| GONE)?;
        obj.Invoke(
            id,
            &iid,
            0x0409,
            DISPATCH_PROPERTYGET,
            &DISPPARAMS::default(),
            Some(&mut value),
            None,
            None,
        )
        .map_err(|_| GONE)?;
    }
    Ok(value)
}
fn string(obj: &IDispatch, name: PCWSTR) -> Result<String> {
    let value = BSTR::try_from(&get(obj, name)?).map_err(|_| GONE)?;
    String::from_utf16(&value).map_err(|_| GONE)
}
fn is_local(path: &Path) -> bool {
    super::sources::local_drive(path)
        && path
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("xlsx"))
}
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: matches successful CoInitializeEx on this same thread.
        unsafe { CoUninitialize() };
    }
}
// Read only coordinates, never Value, text or a global Application.ActiveCell.
// A multi-cell selection must not be interpreted as a single-cell edit.
fn cursor(window: &IDispatch, sheet: &str) -> Option<(u32, u32)> {
    let selection = IDispatch::try_from(&get(window, w!("Selection")).ok()?).ok()?;
    let count = i32::try_from(&get(&selection, w!("Count")).ok()?).ok()?;
    if count != 1 {
        return None;
    }
    let cell = IDispatch::try_from(&get(window, w!("ActiveCell")).ok()?).ok()?;
    let parent = IDispatch::try_from(&get(&cell, w!("Parent")).ok()?).ok()?;
    if string(&parent, w!("Name")).ok()? != sheet {
        return None;
    }
    let row = i32::try_from(&get(&cell, w!("Row")).ok()?).ok()?;
    let col = i32::try_from(&get(&cell, w!("Column")).ok()?).ok()?;
    if row <= 0 || col <= 0 {
        return None;
    }
    Some((row as u32, col as u32))
}
fn probe(h: HWND, pid: u32) -> Result<Identity> {
    if h.is_null() || pid_of(h) != pid || !class_is(h, "XLMAIN") || !excel_process(pid) {
        return Err(GONE);
    }
    let mut docs: Vec<HWND> = Vec::new();
    // SAFETY: the callback writes only to docs during this synchronous call.
    unsafe { EnumChildWindows(h, Some(child), (&mut docs as *mut Vec<HWND>) as isize) };
    if docs.len() != 1 || pid_of(docs[0]) != pid {
        return Err(GONE);
    }
    // SAFETY: initialize a fresh apartment for the short-lived probe.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok() }.map_err(|_| GONE)?;
    let _apartment = Apartment;
    let mut ptr = std::ptr::null_mut();
    // SAFETY: the native Office object model of EXCEL7 exposes Window via
    // IID_IDispatch. On success take ownership of exactly one COM reference.
    unsafe {
        AccessibleObjectFromWindow(
            NativeHwnd(docs[0]),
            OBJID_NATIVEOM as u32,
            &IDispatch::IID,
            &mut ptr,
        )
    }
    .map_err(|_| GONE)?;
    if ptr.is_null() {
        return Err(GONE);
    }
    let window = unsafe { IDispatch::from_raw(ptr) };
    let ws = IDispatch::try_from(&get(&window, w!("ActiveSheet"))?).map_err(|_| GONE)?;
    let book = IDispatch::try_from(&get(&ws, w!("Parent"))?).map_err(|_| GONE)?;
    if !bool::try_from(&get(&book, w!("Saved"))?).map_err(|_| GONE)? {
        return Err(SAVE);
    }
    let path = PathBuf::from(string(&book, w!("FullName"))?);
    if !is_local(&path) || path.as_os_str().len() > 900 {
        return Err(LOCAL);
    }
    let sheet = string(&ws, w!("Name"))?;
    if sheet.len() > 256 || sheet.is_empty() {
        return Err(GONE);
    }
    let cursor = cursor(&window, &sheet);
    let latest = IDispatch::try_from(&get(&window, w!("ActiveSheet"))?).map_err(|_| GONE)?;
    if string(&latest, w!("Name"))? != sheet
        || !bool::try_from(&get(&book, w!("Saved"))?).map_err(|_| GONE)?
    {
        return Err(GONE);
    }
    Ok(Identity {
        path,
        sheet,
        cursor,
    })
}

/// Office can be modal or busy. Isolate its COM call to bound its lifetime,
/// never cancel or send synthetic key input to the user's spreadsheet.
pub(crate) fn probe_mode() -> bool {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("--excel-info") {
        return false;
    }
    let parsed = args
        .next()
        .and_then(|s| s.parse::<usize>().ok())
        .zip(args.next().and_then(|s| s.parse().ok()));
    let result = parsed
        .ok_or(GONE)
        .and_then(|(hwnd, pid)| probe(hwnd as HWND, pid));
    if let Ok(data) = serde_json::to_vec(&result)
        && data.len() < 3900
    {
        let _ = std::io::stdout().lock().write_all(&data);
    }
    true
}
impl Candidate {
    pub fn identity(&self, stop: &impl Fn() -> bool) -> Result<Identity> {
        let unchanged = || {
            pid_of(self.hwnd as HWND) == self.pid
                && title(self.hwnd as HWND).as_ref() == Some(&self.title)
        };
        if !unchanged() {
            return Err(GONE);
        }
        let mut worker = Command::new(std::env::current_exe().map_err(|_| GONE)?)
            .arg("--excel-info")
            .arg(self.hwnd.to_string())
            .arg(self.pid.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(0x08000000)
            .spawn()
            .map_err(|_| GONE)?;
        let start = Instant::now();
        loop {
            match worker.try_wait() {
                Ok(Some(status)) if status.success() => break,
                Ok(None) if !stop() && start.elapsed() < Duration::from_secs(6) => {
                    std::thread::sleep(Duration::from_millis(25))
                }
                _ => {
                    let _ = worker.kill();
                    let _ = worker.wait();
                    return Err(if stop() { "cancelled" } else { GONE });
                }
            }
        }
        let mut data = Vec::new();
        worker
            .stdout
            .take()
            .ok_or(GONE)?
            .take(4096)
            .read_to_end(&mut data)
            .map_err(|_| GONE)?;
        let result = serde_json::from_slice::<std::result::Result<Identity, String>>(&data)
            .map_err(|_| GONE)?;
        let info = result.map_err(|s| match s.as_str() {
            SAVE => SAVE,
            LOCAL => LOCAL,
            _ => GONE,
        })?;
        if !unchanged() || !is_local(&info.path) {
            return Err(GONE);
        }
        Ok(info)
    }
}
