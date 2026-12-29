//! Verify first-party, build-pinned companion executables before starting
//! them. Plugin and model input must never supply the path or the digest.
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::{self, Read},
    path::Path,
};

/// Refuse final symlinks and hold the verified file across CreateProcess.
/// On Unix the application directory must be controlled by the installer.
pub fn verify(path: &Path, expected: &str) -> io::Result<fs::File> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() || meta.len() > 64 * 1024 * 1024 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(1); // FILE_SHARE_READ
    }
    let file = options.open(path)?;
    let mut sha = Sha256::new();
    io::copy(&mut (&file).take(64 * 1024 * 1024 + 1), &mut sha)?;
    if !format!("{:x}", sha.finalize()).eq_ignore_ascii_case(expected) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(file)
}
