//! Packaged desktop applications cannot write into their installation directory.
//! Only an explicit NO_PACKAGE result enables the web installer's update path.
use super::*;
use std::{ffi::OsString, path::PathBuf, sync::OnceLock};
use windows::{
    Storage::ApplicationData,
    Win32::System::WinRT::{RO_INIT_SINGLETHREADED, RoInitialize, RoUninitialize},
};
use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;

static LOCAL: OnceLock<PathBuf> = OnceLock::new();
#[cfg(test)]
pub fn simulate(folder: PathBuf) {
    assert!(folder.is_dir());
    LOCAL.set(folder).unwrap();
}

pub fn local_folder() -> Option<PathBuf> {
    LOCAL.get().cloned()
}
pub fn packaged() -> bool {
    LOCAL.get().is_some()
}

pub struct Runtime;
impl Drop for Runtime {
    fn drop(&mut self) {
        unsafe { RoUninitialize() };
    }
}
fn has_identity(status: u32) -> Result<bool, ()> {
    match status {
        APPMODEL_ERROR_NO_PACKAGE => Ok(false),
        ERROR_INSUFFICIENT_BUFFER => Ok(true),
        _ => Err(()),
    }
}
pub fn initialize() -> Result<Option<Runtime>, ()> {
    if !has_identity(unsafe { GetCurrentPackageFullName(&mut 0, null_mut()) })? {
        return Ok(None);
    }
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED) }.map_err(|_| ())?;
    let runtime = Runtime;
    let folder = ApplicationData::Current()
        .and_then(|data| data.LocalFolder())
        .and_then(|folder| folder.Path())
        .map_err(|_| ())?;
    let path = PathBuf::from(folder.to_os_string());
    if !path.is_absolute() || !path.is_dir() {
        return Err(());
    }
    LOCAL.set(path).map_err(|_| ())?;
    Ok(Some(runtime))
}

// The manifest normally supplies --install-plugin. A packaged desktop activation
// may also pass the document as the only argument. Both use the normal review UI.
pub fn plugin_arg(
    mut args: impl Iterator<Item = OsString>,
    packaged: bool,
) -> Result<Option<PathBuf>, ()> {
    let Some(first) = args.next() else {
        return Ok(None);
    };
    if first == "--install-plugin" {
        return args
            .next()
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .map(Some)
            .ok_or(());
    }
    let path = PathBuf::from(first);
    Ok((packaged
        && path.is_absolute()
        && path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("snapling"))
        && args.next().is_none())
    .then_some(path))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_identity_never_enables_classic_updates() {
        assert_eq!(has_identity(APPMODEL_ERROR_NO_PACKAGE), Ok(false));
        assert_eq!(has_identity(ERROR_INSUFFICIENT_BUFFER), Ok(true));
        assert!(has_identity(ERROR_ACCESS_DENIED).is_err());
    }

    #[test]
    fn document_activation_is_narrow() {
        let parse = |args: &[&str], packaged| plugin_arg(args.iter().map(OsString::from), packaged);
        let file = r"C:\test plugins\核对.Snapling";
        assert_eq!(parse(&[file], true), Ok(Some(file.into())));
        assert_eq!(parse(&[file], false), Ok(None));
        for packaged in [true, false] {
            assert_eq!(
                parse(&["--install-plugin", file], packaged),
                Ok(Some(file.into()))
            );
            assert!(parse(&["--install-plugin"], packaged).is_err());
            for args in [
                &[file, "extra"][..],
                &[r"C:\foo.exe"],
                &["relative.snapling"],
                &["--background"],
            ] {
                assert_eq!(parse(args, packaged), Ok(None));
            }
        }
    }
}
