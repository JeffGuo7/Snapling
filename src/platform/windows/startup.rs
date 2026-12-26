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
                return Err("轻划安装路径过长，无法设置开机自启。");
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
        Err(ERROR)
    }
}

pub fn enabled() -> bool {
    std::env::current_exe().is_ok_and(|path| matches_entry(RUN, &command(&path)))
}
pub fn toggle() -> Result<bool, &'static str> {
    let cmd = command(&std::env::current_exe().map_err(|_| ERROR)?);
    let on = !matches_entry(RUN, &cmd);
    write(RUN, &cmd, on)?;
    Ok(on)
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
    let cmd = command(std::path::Path::new(r"C:\Program Files\轻划\snapling.exe"));
    assert!(!matches_entry(&key, &cmd));
    write(&key, &cmd, true).unwrap();
    assert!(matches_entry(&key, &cmd));
    write(&key, &cmd, false).unwrap();
    assert!(!matches_entry(&key, &cmd));
    assert_eq!(
        unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, wide(&key).as_ptr()) },
        ERROR_SUCCESS
    );
}
