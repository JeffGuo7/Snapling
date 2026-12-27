//! Windows staging shared by the update client and the setup bootstrapper.
use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::windows::{ffi::OsStringExt, fs::OpenOptionsExt},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    slice,
};
use windows_sys::{
    Win32::{
        Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash},
        System::Com::{CoCreateGuid, CoTaskMemFree},
        UI::Shell::{FOLDERID_LocalAppData, SHGetKnownFolderPath},
    },
    core::GUID,
};

pub const INSTALLER: &str = "Snapling-Install.exe";
pub const UPDATE_PREFIX: &str = "SnaplingUpdate-";

pub fn update_name(name: &str) -> bool {
    name.strip_prefix(UPDATE_PREFIX)
        .is_some_and(|id| id.len() == 24 && id.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub fn local_data() -> io::Result<PathBuf> {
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

pub fn sha256(data: &[u8]) -> Option<[u8; 32]> {
    let mut actual = [0; 32];
    let len = u32::try_from(data.len()).ok()?;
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
    (status >= 0).then_some(actual)
}

pub struct Workspace {
    pub path: PathBuf,
    staged: bool,
}

impl Workspace {
    pub fn new(parent: &Path, prefix: &str) -> io::Result<Self> {
        let mut id = GUID::default();
        let hr = unsafe { CoCreateGuid(&mut id) };
        if hr < 0 {
            return Err(io::Error::from_raw_os_error(hr));
        }
        let name = format!(
            "{prefix}{:08x}{:016x}",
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

    pub fn stage(&mut self, data: &[u8]) -> io::Result<File> {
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
            .share_mode(1) // FILE_SHARE_READ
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
