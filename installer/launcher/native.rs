#[path = "../../src/windows_package.rs"]
mod package;
use package::{INSTALLER, Workspace, local_data};
#[cfg(test)]
use std::fs;

use super::dialog::Problem;
use std::{
    io,
    mem::size_of_val,
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::Path,
    process::Command,
    ptr::{null, null_mut},
    slice,
};
use windows_sys::Win32::{
    Security::{
        GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TOKEN_MANDATORY_LABEL,
        TOKEN_QUERY, TokenIntegrityLevel,
    },
    Storage::FileSystem::GetDiskFreeSpaceExW,
    System::{
        LibraryLoader::{
            FindResourceW, GetModuleHandleW, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadResource,
            LockResource, SetDefaultDllDirectories, SizeofResource,
        },
        SystemServices::SECURITY_MANDATORY_MEDIUM_RID,
        Threading::{GetCurrentProcess, OpenProcessToken},
    },
};

// Returned only when the user leaves the checked "Launch" option on Finish.
const LAUNCH: i32 = 73;
const MIB: u64 = 1024 * 1024;

fn integrity() -> io::Result<u32> {
    // GetTokenInformation writes both the aligned label and its SID to the buffer.
    let mut buf = [0usize; 32];
    let mut bytes = 0;
    let mut token = null_mut();
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(io::Error::last_os_error());
        }
        let token = OwnedHandle::from_raw_handle(token);
        if GetTokenInformation(
            token.as_raw_handle(),
            TokenIntegrityLevel,
            buf.as_mut_ptr().cast(),
            size_of_val(&buf) as u32,
            &mut bytes,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let sid = (*buf.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid;
        let count = u32::from(*GetSidSubAuthorityCount(sid));
        if count == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(*GetSidSubAuthority(sid, count - 1))
    }
}

fn available(path: &Path) -> io::Result<u64> {
    let path: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut bytes = 0;
    if unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut bytes, null_mut(), null_mut()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(bytes)
}

fn resource(id: u16) -> Result<&'static [u8], Problem> {
    // RCDATA belongs to the main module, which remains loaded until exit.
    unsafe {
        let module = GetModuleHandleW(null());
        let entry = FindResourceW(module, id as usize as _, 10usize as _);
        if entry.is_null() {
            return Err(Problem::Package);
        }
        let len = SizeofResource(module, entry);
        let data = LockResource(LoadResource(module, entry));
        if data.is_null() || len == 0 {
            return Err(Problem::Package);
        }
        Ok(slice::from_raw_parts(data.cast(), len as usize))
    }
}

fn verify(data: &[u8], digest: &[u8]) -> Result<(), Problem> {
    if package::sha256(data).as_ref().map(|value| value.as_slice()) == Some(digest) {
        Ok(())
    } else {
        Err(Problem::Package)
    }
}

impl Workspace {
    fn create(parent: &Path) -> io::Result<Self> {
        Self::new(parent, "SnaplingSetup-")
    }

    fn command(&self, silent: bool) -> Command {
        let mut cmd = Command::new(self.path.join(INSTALLER));
        cmd.current_dir(&self.path)
            .env("TEMP", &self.path)
            .env("TMP", &self.path);
        if silent {
            cmd.arg("/S");
        }
        cmd
    }
}

fn require_space(free: u64, payload: u64, installed: u64) -> Result<(), Problem> {
    // Non-solid NSIS decompresses each file directly to its destination.
    let needed = payload.saturating_add(installed).saturating_add(4 * MIB);
    if free < needed {
        return Err(Problem::Space(needed.div_ceil(MIB)));
    }
    Ok(())
}

fn check_integrity(level: u32) -> Result<(), Problem> {
    if level < SECURITY_MANDATORY_MEDIUM_RID as u32 {
        Err(Problem::Restricted)
    } else {
        Ok(())
    }
}

fn restart(status: i32, silent: bool, update: bool) -> bool {
    if update {
        status == 0
    } else {
        status == LAUNCH && !silent
    }
}

pub fn install(silent: bool, update: bool) -> Result<i32, Problem> {
    unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
    check_integrity(integrity().map_err(Problem::Profile)?)?;
    let base = local_data().map_err(Problem::Profile)?;
    let payload = resource(101)?;
    let meta = resource(102)?;
    if meta.len() != 40 || !payload.starts_with(b"MZ") {
        return Err(Problem::Package);
    }
    verify(payload, &meta[..32])?;
    let bytes = u64::from_le_bytes(meta[32..].try_into().map_err(|_| Problem::Package)?);
    require_space(
        available(&base).map_err(Problem::Profile)?,
        payload.len() as u64,
        bytes,
    )?;
    let status = {
        let mut work = Workspace::create(&base).map_err(Problem::Profile)?;
        // GetTempFileNameW and the legacy shell APIs used by NSIS have path limits.
        if work.path.as_os_str().encode_wide().count() + 40 >= 260 {
            return Err(Problem::Path);
        }
        let _lock = work.stage(payload).map_err(Problem::Profile)?;
        work.command(silent || update)
            .status()
            .map_err(Problem::Start)?
            .code()
            .unwrap_or(2)
    };
    if update && status != 0 {
        return Err(Problem::Update);
    }
    if restart(status, silent, update) {
        // Start from the original environment, after the scratch folder is gone.
        let app = base.join("Programs").join("Snapling");
        let mut cmd = Command::new(app.join("snapling.exe"));
        // Pass only the private workspace name, never a caller-supplied path.
        if update
            && let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
            && dir.parent() == Some(base.as_path())
            && let Some(name) = dir.file_name().and_then(|n| n.to_str())
            && package::update_name(name)
        {
            cmd.arg("--updated-from").arg(name);
        }
        cmd.current_dir(app).spawn().map_err(Problem::Launch)?;
        return Ok(0);
    }
    Ok(status)
}

#[cfg(test)]
mod tests;
