//! Opt-in Windows sign-in entry, scoped to the current user.
use super::*;
use std::os::windows::ffi::OsStrExt;
use windows_sys::Win32::System::Registry::*;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "Snapling";
const ERROR: &str = "无法更新开机自启，请检查 Windows 启动应用设置。";

fn command(path: &std::path::Path) -> Vec<u16> {
    let mut cmd = vec![b'"' as u16];
    cmd.extend(path.as_os_str().encode_wide());
    cmd.extend(wide("\" --background"));
    cmd
}

fn matches_entry(key: &str, cmd: &[u16]) -> bool {
    let mut value = [0u16; 261];
    let mut bytes = size_of_val(&value) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(NAME).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            value.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    status == ERROR_SUCCESS && value.get(..bytes as usize / 2) == Some(cmd)
}
fn write(key: &str, cmd: &[u16], on: bool) -> Result<(), &'static str> {
    let path = wide(key);
    let name = wide(NAME);
    let status = unsafe {
        if on {
            if cmd.len() > 261 {
                return Err(t("轻划安装路径过长，无法设置开机自启。"));
            }
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                path.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                cmd.as_ptr().cast(),
                size_of_val(cmd) as u32,
            )
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, path.as_ptr(), name.as_ptr())
        }
    };
    if status == ERROR_SUCCESS || (!on && status == ERROR_FILE_NOT_FOUND) {
        Ok(())
    } else {
        #[cfg(test)]
        eprintln!("Registry error {status}, enable={on}");
        Err(t(ERROR))
    }
}

// Read the manifest task once, off the input thread. Query its current state
// on each menu open so a change in Windows Settings takes effect immediately.
use windows::ApplicationModel::{StartupTask, StartupTaskState as State};
static TASK: std::sync::OnceLock<StartupTask> = std::sync::OnceLock::new();
static BUSY: AtomicBool = AtomicBool::new(false);
pub const CHANGED: u32 = WM_APP + 72;

fn on(state: State) -> bool {
    matches!(state, State::Enabled | State::EnabledByPolicy)
}

fn apply(toggle: bool) -> Option<()> {
    if TASK.get().is_none() {
        let task = StartupTask::GetAsync(&"SnaplingStartup".into())
            .ok()?
            .join()
            .ok()?;
        let _ = TASK.set(task);
    }
    let task = TASK.get()?;
    if toggle {
        match task.State().ok()? {
            State::Enabled => {
                task.Disable().ok()?;
                if on(task.State().ok()?) {
                    return None;
                }
            }
            State::Disabled => {
                if !on(task.RequestEnableAsync().ok()?.join().ok()?) {
                    return None;
                }
            }
            // Windows owns a user or policy override.
            _ => return None,
        }
    }
    Some(())
}

pub fn request(host: HWND, toggle: bool) {
    if !store::packaged() || BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    let host = host as usize;
    if std::thread::Builder::new()
        .spawn(move || {
            use windows::Win32::System::WinRT::{
                RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize,
            };
            let ok = unsafe {
                if RoInitialize(RO_INIT_MULTITHREADED).is_ok() {
                    let result = apply(toggle);
                    RoUninitialize();
                    result.is_some()
                } else {
                    false
                }
            };
            BUSY.store(false, Ordering::Release);
            unsafe {
                PostMessageW(host as HWND, CHANGED, usize::from(toggle && !ok), 0);
            }
        })
        .is_err()
    {
        BUSY.store(false, Ordering::Release);
        if toggle {
            notice(ERROR)
        }
    }
}

pub fn enabled() -> bool {
    if store::packaged() {
        return TASK
            .get()
            .and_then(|task| task.State().ok())
            .is_some_and(on);
    }
    std::env::current_exe().is_ok_and(|path| matches_entry(RUN, &command(&path)))
}
pub fn toggle(host: HWND) -> Result<bool, &'static str> {
    if store::packaged() {
        request(host, true);
        return Ok(enabled());
    }
    let cmd = command(&std::env::current_exe().map_err(|_| t(ERROR))?);
    let on = !matches_entry(RUN, &cmd);
    write(RUN, &cmd, on)?;
    Ok(on)
}

#[test]
fn system_startup_overrides() {
    assert!(on(State::Enabled));
    assert!(on(State::EnabledByPolicy));
    assert!(!on(State::DisabledByPolicy));
    assert!(!on(State::DisabledByUser));
    assert!(!on(State::Disabled));
}
#[test]
fn quoted_background_launch() {
    assert_eq!(
        command(std::path::Path::new(r"C:\Program Files\轻划\snapling.exe")),
        wide("\"C:\\Program Files\\轻划\\snapling.exe\" --background")
    );
}

#[test]
#[ignore = "requires a normal user process allowed to create a temporary HKCU test key"]
fn roundtrip_in_scratch_key() {
    // Never change an actual startup setting in tests.
    let key = format!(
        r"Software\SnaplingTest-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    // Match the existing sign-in key without creating a real sign-in entry.
    // The disposable key is volatile even if this test process is interrupted.
    let mut scratch = null_mut();
    let mut created = 0;
    assert_eq!(
        unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                wide(&key).as_ptr(),
                0,
                null(),
                REG_OPTION_VOLATILE,
                KEY_SET_VALUE | KEY_QUERY_VALUE,
                null(),
                &mut scratch,
                &mut created,
            )
        },
        ERROR_SUCCESS,
        "create volatile test key"
    );
    unsafe { RegCloseKey(scratch) };
    assert_eq!(created, REG_CREATED_NEW_KEY);
    struct Scratch(Vec<u16>);
    impl Drop for Scratch {
        fn drop(&mut self) {
            unsafe {
                RegDeleteKeyW(HKEY_CURRENT_USER, self.0.as_ptr());
            }
        }
    }
    let _scratch = Scratch(wide(&key));
    let cmd = command(std::path::Path::new(r"C:\Program Files\轻划\snapling.exe"));
    assert!(!matches_entry(&key, &cmd));
    write(&key, &cmd, true).unwrap();
    assert!(matches_entry(&key, &cmd));
    write(&key, &cmd, false).unwrap();
    assert!(!matches_entry(&key, &cmd));
}
