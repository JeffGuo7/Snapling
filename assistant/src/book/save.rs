use super::*;
use std::{
    fs::File,
    io::{Read, Write},
};
use tempfile::NamedTempFile;

const SAVE: &str = "save";

pub fn read_file(path: &Path, max: usize) -> Result<Vec<u8>> {
    let meta = path.symlink_metadata().map_err(|_| "read")?;
    if !meta.is_file() {
        return Err("read");
    }
    if meta.len() > max as u64 {
        return Err(BIG);
    }
    let file = File::open(path).map_err(|_| "read")?;
    if !file.metadata().map_err(|_| "read")?.is_file() {
        return Err("read");
    }
    let mut bytes = Vec::new();
    file.take(max as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "read")?;
    if bytes.len() > max {
        return Err(BIG);
    }
    if bytes.len() as u64 != meta.len() {
        return Err("conflict");
    }
    Ok(bytes)
}
fn stage(to: &Path, bytes: &[u8]) -> Result<NamedTempFile> {
    let mut temp = NamedTempFile::new_in(to.parent().ok_or(SAVE)?).map_err(|_| SAVE)?;
    temp.write_all(bytes)
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|_| SAVE)?;
    if read_file(temp.path(), MAX_BYTES)? != bytes {
        return Err("verify");
    }
    Ok(temp)
}

pub fn save_new(to: &Path, bytes: &[u8]) -> Result<()> {
    if !to
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("xlsx"))
    {
        return Err("format");
    }
    if to.symlink_metadata().is_ok() {
        return Err("exists");
    }
    stage(to, bytes)?
        .persist_noclobber(to)
        .map_err(|e| match e.error.kind() {
            std::io::ErrorKind::AlreadyExists => "exists",
            _ => SAVE,
        })?;
    Ok(())
}

impl Book {
    pub fn check_source(&self) -> Result<()> {
        if let (Some(file), Some(expected)) = (&self.path, self.digest) {
            let now = read_file(file, MAX_BYTES).map_err(|_| "conflict")?;
            if <[u8; 32]>::from(Sha256::digest(&now)) != expected {
                return Err("conflict");
            }
        }
        Ok(())
    }

    /// Prepare a verified backup next to an explicitly selected XLSX. This
    /// cannot be called through a planner action or through the MCP transport.
    pub fn replace_with_backup(&self) -> Result<PathBuf> {
        use std::fs::{self, OpenOptions};
        if !self.can_replace() {
            return Err("busyFile");
        }
        let source = self.source.as_ref().ok_or("format")?;
        let file = self.path.as_deref().ok_or("format")?;
        if self.changed() == 0 {
            return Err("unchanged");
        }
        self.check_source()?;
        let rendered = self.export()?;
        let stem = file.file_stem().and_then(|n| n.to_str()).ok_or(SAVE)?;
        let busy = file.with_file_name(format!("~${}.xlsx", stem));
        if busy.exists() {
            return Err("busyFile");
        }
        let mut options = OpenOptions::new();
        options.read(true);
        // Exclude open writers while comparing the selected snapshot and
        // replacing its directory entry. Excel normally also denies deletion.
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_DELETE, FILE_SHARE_READ};
            options.share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE);
        }
        let guard = options.open(file).map_err(|_| "busyFile")?;
        guard.try_lock().map_err(|_| "busyFile")?;
        let metadata = guard.metadata().map_err(|_| SAVE)?;
        if metadata.permissions().readonly() {
            return Err("busyFile");
        }
        let temp = stage(file, &rendered)?;
        #[cfg(unix)]
        temp.as_file()
            .set_permissions(metadata.permissions())
            .map_err(|_| SAVE)?;
        let mut original = Vec::with_capacity(source.len());
        (&guard)
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut original)
            .map_err(|_| "conflict")?;
        if source != &original || !file.symlink_metadata().is_ok_and(|m| m.is_file()) {
            return Err("conflict");
        }
        let backup = (1..=1000)
            .map(|n| file.with_file_name(format!("{stem}.snapling-backup-{n}.xlsx")))
            .find(|p| p.symlink_metadata().is_err())
            .ok_or("exists")?;
        #[cfg(windows)]
        fs::hard_link(file, &backup).map_err(|_| SAVE)?;
        #[cfg(not(windows))]
        save_new(&backup, source)?;
        // Never remove the backup even on an unsuccessful replace.
        let current = fs::symlink_metadata(file).map_err(|_| "conflict")?;
        if !current.is_file()
            || current.len() != metadata.len()
            || current.modified().ok() != metadata.modified().ok()
        {
            return Err("conflict");
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if current.dev() != metadata.dev() || current.ino() != metadata.ino() {
                return Err("conflict");
            }
            self.check_source()?;
        }
        #[cfg(windows)]
        {
            // Windows won't replace an opened destination with MoveFileEx.
            // ReplaceFile preserves the original ACL and named streams.
            drop(guard);
            self.check_source()?;
            if let Err(code) = replace_windows(file, temp) {
                if matches!(file.try_exists(), Ok(false)) {
                    let _ = fs::hard_link(&backup, file);
                }
                return Err(code);
            }
        }
        #[cfg(not(windows))]
        temp.persist(file).map_err(|_| "busyFile")?;
        if read_file(file, MAX_BYTES)? != rendered {
            return Err("verify");
        }
        Ok(backup)
    }
}
#[cfg(windows)]
#[allow(unsafe_code)]
fn replace_windows(file: &Path, temp: NamedTempFile) -> Result<()> {
    use std::{os::windows::ffi::OsStrExt, ptr::null};
    use windows_sys::Win32::Storage::FileSystem::ReplaceFileW;
    fn wide(p: &Path) -> Vec<u16> {
        p.as_os_str().encode_wide().chain([0]).collect()
    }
    let dest = wide(file);
    let path = temp.into_temp_path();
    let src = wide(&path);
    // SAFETY: both strings are NUL-terminated and live across the synchronous
    // call. Flags are zero: ACL merge errors must stop the replacement.
    if unsafe { ReplaceFileW(dest.as_ptr(), src.as_ptr(), null(), 0, null(), null()) } == 0 {
        return Err("busyFile");
    }
    Ok(())
}
