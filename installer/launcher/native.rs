use super::dialog::Problem;
use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    mem::size_of_val,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    process::Command,
    ptr::{null, null_mut},
    slice,
};
use windows_sys::{
    Win32::{
        Security::{
            Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash},
            GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation,
            TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TokenIntegrityLevel,
        },
        Storage::FileSystem::{FILE_SHARE_READ, GetDiskFreeSpaceExW},
        System::{
            Com::{CoCreateGuid, CoTaskMemFree},
            LibraryLoader::{
                FindResourceW, GetModuleHandleW, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadResource,
                LockResource, SetDefaultDllDirectories, SizeofResource,
            },
            SystemServices::SECURITY_MANDATORY_MEDIUM_RID,
            Threading::{GetCurrentProcess, OpenProcessToken},
        },
        UI::Shell::{FOLDERID_LocalAppData, SHGetKnownFolderPath},
    },
    core::GUID,
};

const INSTALLER: &str = "Snapling-Install.exe";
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

fn local_data() -> io::Result<PathBuf> {
    let mut raw = null_mut();
    // Use the Windows known folder, never an inherited TEMP, current directory,
    // command-line parameter or arbitrary environment-supplied path.
    unsafe {
        let hr = SHGetKnownFolderPath(&FOLDERID_LocalAppData, 0, null_mut(), &mut raw);
        if hr < 0 || raw.is_null() {
            CoTaskMemFree(raw.cast());
            return Err(io::Error::from_raw_os_error(hr));
        }
        let mut n = 0;
        while *raw.add(n) != 0 {
            n += 1;
        }
        let path = PathBuf::from(OsString::from_wide(slice::from_raw_parts(raw, n)));
        CoTaskMemFree(raw.cast());
        if path.is_absolute() {
            Ok(path)
        } else {
            Err(io::ErrorKind::InvalidInput.into())
        }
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
    let mut actual = [0; 32];
    let len = u32::try_from(data.len()).map_err(|_| Problem::Package)?;
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            null(),
            0,
            data.as_ptr(),
            len,
            actual.as_mut_ptr(),
            actual.len() as u32,
        )
    };
    if status < 0 || actual != digest {
        return Err(Problem::Package);
    }
    Ok(())
}

struct Workspace {
    path: PathBuf,
    staged: bool,
}

impl Workspace {
    fn create(parent: &Path) -> io::Result<Self> {
        let mut id = GUID::default();
        let hr = unsafe { CoCreateGuid(&mut id) };
        if hr < 0 {
            return Err(io::Error::from_raw_os_error(hr));
        }
        let name = format!(
            "SnaplingSetup-{:08x}{:016x}",
            id.data1,
            u64::from_be_bytes(id.data4)
        );
        let dir = parent.join(name);
        // Exclusive creation. Never adopt a pre-existing folder.
        fs::create_dir(&dir)?;
        Ok(Self {
            path: dir,
            staged: false,
        })
    }

    fn stage(&mut self, data: &[u8]) -> io::Result<File> {
        let path = self.path.join(INSTALLER);
        let mut out = OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(&path)?;
        self.staged = true;
        out.write_all(data)?;
        out.sync_all()?;
        drop(out);

        // Verify bytes on disk with a read handle denying replacement or writes
        // until the installer exits.
        let mut file = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(path)?;
        if file.metadata()?.len() != data.len() as u64 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut buf = [0; 65536];
        for chunk in data.chunks(buf.len()) {
            file.read_exact(&mut buf[..chunk.len()])?;
            if &buf[..chunk.len()] != chunk {
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
        Ok(file)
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

impl Drop for Workspace {
    fn drop(&mut self) {
        // NSIS removes its own scratch files. Never recursively delete an
        // installation directory or any other content left by another process.
        if self.staged {
            let _ = fs::remove_file(self.path.join(INSTALLER));
        }
        let _ = fs::remove_dir(&self.path);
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

pub fn install(silent: bool) -> Result<i32, Problem> {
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
        work.command(silent)
            .status()
            .map_err(Problem::Start)?
            .code()
            .unwrap_or(2)
    };
    if status == LAUNCH && !silent {
        // Start from the original environment, after the scratch folder is gone.
        let app = base.join("Programs").join("Snapling");
        Command::new(app.join("snapling.exe"))
            .current_dir(app)
            .spawn()
            .map_err(Problem::Launch)?;
        return Ok(0);
    }
    Ok(status)
}

#[cfg(test)]
mod tests;
