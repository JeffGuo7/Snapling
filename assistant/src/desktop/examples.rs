//! Optional local examples. Only read the catalog when the user asks for
//! extensions on the built-in exercise. No polling, auto-enable or script paths.
use snapling_assistant::{book::read_file, intent::LANGUAGES, registry::Contribution};
use std::path::{Path, PathBuf};

fn regular(path: &Path, dir: bool) -> bool {
    let Ok(meta) = path.symlink_metadata() else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::*;
        if meta.file_attributes()
            & (FILE_ATTRIBUTE_REPARSE_POINT
                | FILE_ATTRIBUTE_OFFLINE
                | FILE_ATTRIBUTE_RECALL_ON_OPEN
                | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS)
            != 0
        {
            return false;
        }
    }
    if dir { meta.is_dir() } else { meta.is_file() }
}

fn root() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.with_file_name("examples");
    #[cfg(debug_assertions)]
    let dir = if dir.parent().is_some_and(|p| p.ends_with("target/debug")) || !dir.exists() {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("examples")
    } else {
        dir
    };
    regular(&dir, true).then_some(dir)
}

fn paths(folder: &Path, skills: bool) -> Vec<PathBuf> {
    if !regular(folder, true) {
        return Vec::new();
    }
    let Ok(files) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    files
        .take(64)
        .flatten()
        .map(|entry| entry.path())
        .filter_map(|p| {
            if skills {
                regular(&p, true).then(|| p.join("SKILL.md"))
            } else {
                p.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("snapling-action"))
                    .then_some(p)
            }
        })
        .collect()
}

pub(super) fn browse(language: usize) -> Vec<Contribution> {
    let Some(folder) = root() else {
        return Vec::new();
    };
    let skill_dir = folder.join(LANGUAGES[language]);
    let mut files = paths(&folder, false);
    files.extend(paths(&skill_dir, true));
    files.sort();
    files
        .into_iter()
        .take(8)
        .filter_map(|file| {
            if !regular(&file, false) {
                return None;
            }
            let raw = read_file(&file, 32_768).ok()?;
            Contribution::decode(std::str::from_utf8(&raw).ok()?).ok()
        })
        .collect()
}
