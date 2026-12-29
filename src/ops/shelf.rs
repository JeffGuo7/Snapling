//! Session-only snippets and bounded, read-only discovery. No persistent index.
use super::{BAD, Result, local};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

#[derive(Default)]
pub struct Clips(Vec<String>);
impl Clips {
    pub fn push(&mut self, text: &str) -> Result<()> {
        if text.trim().is_empty() || text.contains('\0') || text.chars().count() > 4096 {
            return Err("请输入 1 到 4096 个字符");
        }
        self.0.retain(|v| v != text);
        self.0.insert(0, text.into());
        self.0.truncate(20);
        Ok(())
    }
    pub fn items(&self) -> &[String] {
        &self.0
    }
}

#[derive(Default)]
pub struct Matches {
    pub paths: Vec<PathBuf>,
    pub partial: bool,
}
fn link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    meta.is_symlink()
}
pub fn directory(path: &Path) -> Result<()> {
    local(path)?;
    let meta = path.symlink_metadata().map_err(|_| BAD)?;
    if link(&meta) || !meta.is_dir() {
        return Err(BAD);
    }
    Ok(())
}

pub fn search(root: &Path, query: &str, images: bool) -> Result<Matches> {
    directory(root)?;
    let query = query.trim().to_lowercase();
    if query.len() > 2048 {
        return Err(BAD);
    }
    let words: Vec<_> = query.split_whitespace().collect();
    let mut dirs = std::collections::VecDeque::from([(root.to_owned(), 0)]);
    let mut found = std::collections::BinaryHeap::new();
    let mut partial = false;
    let mut scanned = 0;
    let start = Instant::now();
    'walk: while let Some((dir, depth)) = dirs.pop_front() {
        if directory(&dir).is_err() {
            partial = true;
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            if depth == 0 {
                return Err(BAD);
            }
            partial = true;
            continue;
        };
        for entry in entries {
            if scanned >= 12000 || start.elapsed() > Duration::from_secs(2) {
                partial = true;
                break 'walk;
            }
            scanned += 1;
            let Ok(entry) = entry else {
                partial = true;
                continue;
            };
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                partial = true;
                continue;
            };
            if name.starts_with('.') || name.chars().any(char::is_control) {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                partial = true;
                continue;
            };
            if link(&meta) {
                continue;
            }
            if meta.is_dir() {
                if depth < 8 && dirs.len() < 1024 {
                    dirs.push_back((path, depth + 1))
                } else {
                    partial = true
                }
                continue;
            }
            if !meta.is_file() {
                continue;
            }
            let name = name.to_lowercase();
            if images
                && !matches!(
                    name.rsplit_once('.').map(|v| v.1),
                    Some("jpg" | "jpeg" | "png")
                )
            {
                continue;
            }
            if !words.iter().all(|word| name.contains(word)) {
                continue;
            }
            found.push((
                std::cmp::Reverse(meta.modified().unwrap_or(SystemTime::UNIX_EPOCH)),
                path,
            ));
            if found.len() > 100 {
                found.pop();
                partial = true
            }
        }
    }
    Ok(Matches {
        paths: found
            .into_sorted_vec()
            .into_iter()
            .map(|(_, p)| p)
            .collect(),
        partial,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_clips_are_bounded_and_deduplicated() {
        let mut c = Clips::default();
        for n in 0..25 {
            c.push(&n.to_string()).unwrap()
        }
        c.push("8").unwrap();
        assert_eq!(c.items().len(), 20);
        assert_eq!(c.items()[0], "8");
        assert_eq!(c.items()[19], "5");
        assert!(c.push("   ").is_err());
        assert!(c.push(&"한".repeat(4097)).is_err());
    }
    #[test]
    fn search_respects_selection_filters_and_budget() {
        let dir = std::env::temp_dir().join(format!("snapling-files-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let nested = dir.join("日本語");
        fs::create_dir(&nested).unwrap();
        for name in ["Hello 你好.PNG", "hello.png.bak", ".hidden.jpg", "한글.jpg"] {
            fs::write(nested.join(name), []).unwrap()
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(&dir, nested.join("loop")).unwrap();
        assert_eq!(search(&dir, "", true).unwrap().paths.len(), 2);
        assert_eq!(
            search(&dir, "你 HELLO", false).unwrap().paths,
            [nested.join("Hello 你好.PNG")]
        );
        assert!(search(&dir, "never", false).unwrap().paths.is_empty());
        for n in 0..105 {
            fs::write(dir.join(n.to_string()), []).unwrap()
        }
        let r = search(&dir, "", false).unwrap();
        assert_eq!(r.paths.len(), 100);
        assert!(r.partial);
        fs::remove_dir_all(dir).unwrap();
    }
}
