//! Install only two pinned data files selected by the user, never code.
use super::{
    speech::protocol::{Pack, user_dir},
    tr,
};
use sha2::{Digest, Sha256};
use snapling_assistant::Result;
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

const BAD: &str = "voiceInvalid";

pub fn select(stop: impl Fn() -> bool) -> Result<&'static str> {
    let folder = rfd::FileDialog::new()
        .set_title(tr("voicePick"))
        .pick_folder()
        .ok_or("cancelled")?;
    let pack = [Pack::Light, Pack::Multi]
        .into_iter()
        .find(|pack| {
            pack.assets(&folder).iter().all(|(file, len, _)| {
                folder
                    .join(file)
                    .symlink_metadata()
                    .is_ok_and(|d| d.is_file() && d.len() == *len)
            })
        })
        .ok_or(BAD)?;
    let dest = user_dir(pack).ok_or(BAD)?;
    install(&folder, &dest, pack, &stop)?;
    Ok(match pack {
        Pack::Light => "light",
        Pack::Multi => "multi",
    })
}

fn install(folder: &Path, dest: &Path, pack: Pack, stop: &impl Fn() -> bool) -> Result<()> {
    if dest.exists() {
        return Err("exists");
    }
    let parent = dest.parent().ok_or(BAD)?;
    fs::create_dir_all(parent).map_err(|_| BAD)?;
    let tmp = tempfile::tempdir_in(parent).map_err(|_| BAD)?;
    for (name, len, expected) in pack.assets(folder) {
        let mut src = fs::File::open(folder.join(name))
            .map_err(|_| BAD)?
            .take(len + 1);
        let mut output = fs::File::create_new(tmp.path().join(name)).map_err(|_| BAD)?;
        let mut hash = Sha256::new();
        let mut buf = vec![0; 128 * 1024];
        loop {
            if stop() {
                return Err("cancelled");
            }
            let n = src.read(&mut buf).map_err(|_| BAD)?;
            if n == 0 {
                break;
            }
            output.write_all(&buf[..n]).map_err(|_| BAD)?;
            hash.update(&buf[..n]);
        }
        if src.limit() != 1 || format!("{:x}", hash.finalize()) != expected {
            return Err(BAD);
        }
        output.sync_all().map_err(|_| BAD)?;
    }
    if stop() {
        return Err("cancelled");
    }
    fs::rename(tmp.path(), dest).map_err(|_| BAD)?;
    let _ = tmp.keep();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_partial_or_unverified_weights() {
        let src = tempfile::tempdir().unwrap();
        let dest = src.path().join("pack");
        fs::write(src.path().join("model.int8.onnx"), "unverified").unwrap();
        assert_eq!(install(src.path(), &dest, Pack::Light, &|| false), Err(BAD));
        assert_eq!(
            install(src.path(), &dest, Pack::Light, &|| true),
            Err("cancelled")
        );
        assert!(!dest.exists());
    }
}
