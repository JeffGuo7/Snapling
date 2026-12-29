//! Desktop spreadsheets are a picker, not a search index. Only an explicit
//! request enumerates the top level. The frontend receives display names
//! and opaque indices, never paths. The file is not opened until picked.
use serde_json::{Value, json};
use snapling_assistant::Result;
use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

const NONE: &str = "noDesktopFiles";
#[derive(Debug)]
pub(super) struct Choice {
    path: PathBuf,
    name: String,
    size: u64,
    modified: Option<SystemTime>,
    command: Option<String>,
}

#[cfg(windows)]
pub(super) fn local_drive(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    if !path.is_absolute() || path.components().any(|c| matches!(c, Component::ParentDir)) {
        return false;
    }
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    let Prefix::Disk(letter) = prefix.kind() else {
        return false;
    };
    let drive = [u16::from(letter), b':' as u16, b'\\' as u16, 0];
    // SAFETY: drive is the root of an absolute Win32 path, nul-terminated.
    matches!(unsafe { GetDriveTypeW(drive.as_ptr()) }, 2 | 3)
}

fn available(path: &Path) -> Option<(u64, Option<SystemTime>)> {
    let metadata = path.symlink_metadata().ok()?;
    if !metadata.is_file() || metadata.len() > snapling::inventory::MAX_BYTES as u64 {
        return None;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::*;
        let skip = FILE_ATTRIBUTE_HIDDEN
            | FILE_ATTRIBUTE_SYSTEM
            | FILE_ATTRIBUTE_OFFLINE
            | FILE_ATTRIBUTE_REPARSE_POINT
            | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS
            | FILE_ATTRIBUTE_RECALL_ON_OPEN;
        if metadata.file_attributes() & skip != 0 {
            return None;
        }
    }
    Some((metadata.len(), metadata.modified().ok()))
}

impl Choice {
    pub(super) fn into_path(self) -> Result<PathBuf> {
        if available(&self.path) != Some((self.size, self.modified)) {
            return Err("conflict");
        }
        Ok(self.path)
    }
    pub(super) fn summary(&self) -> Value {
        json!({"name":self.name,"matched":self.command.is_some(),"task":self.command})
    }
}

fn after_marker(input: &str) -> &str {
    let lower = input.to_ascii_lowercase();
    for marker in [
        "桌面上的",
        "桌面上",
        "桌面里的",
        "桌面里",
        "桌面的",
        "桌面",
        "desktop",
        "デスクトップの",
        "デスクトップ",
        "바탕 화면의",
        "바탕화면의",
        "바탕 화면",
        "바탕화면",
    ] {
        if let Some(i) = lower.find(marker) {
            return input[i + marker.len()..]
                .trim_start_matches([' ', ':', '：', '「', '“', '《', '"', '/']);
        }
    }
    ""
}
/// If a speaker pointed to "that sheet" or dictated an inexact file
/// name, keep the explicitly separated instruction in the editable picker.
/// Never guess a file or strip a negative condition from the request.
pub(super) fn unbound_task(command: &str) -> &str {
    let raw = after_marker(command);
    let Some((subject, task)) = [
        raw.split_once(['，', ',', '、', '：', ':', '。', '；', ';']),
        raw.strip_prefix("and ").map(|s| ("", s)),
        raw.split_once(" and "),
        raw.split_once("然后"),
        raw.split_once("열고 "),
    ]
    .into_iter()
    .flatten()
    .min_by_key(|(subject, _)| subject.len()) else {
        return "";
    };
    let subject = subject.to_ascii_lowercase();
    if subject.chars().count() > 128
        || [
            "不",
            "别",
            "勿",
            "禁止",
            "never",
            "without",
            "not ",
            "n't",
            "しない",
            "하지 마",
        ]
        .iter()
        .any(|s| subject.contains(s))
    {
        return "";
    }
    let task = task.trim();
    let task = task.strip_prefix("and ").unwrap_or(task).trim();
    if task.is_empty()
        || task
            .chars()
            .all(|c| c.is_ascii_punctuation() || c.is_numeric())
    {
        return "";
    }
    task
}

fn match_command(raw: &str, name: &str, stem: &str) -> Option<String> {
    let tail = [name, stem].iter().find_map(|n| {
        if n.trim().is_empty() {
            return None;
        }
        raw.get(..n.len())
            .filter(|v| v.eq_ignore_ascii_case(n))
            .map(|_| &raw[n.len()..])
    })?;
    // "Orders" must not match "Orders2027" or the wrong extension.
    if tail.starts_with(|c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        && tail != "."
    {
        return None;
    }
    let mut tail = tail.trim_start_matches([
        '”', '」', '》', '"', '，', ',', ' ', '。', ':', '：', ';', '；', '、', '.',
    ]);
    for word in [
        "这张表格",
        "这个表格",
        "这张表",
        "这个表",
        "表格",
        "里的",
        "里面的",
        "上的",
        "中的",
        "中",
        "里",
        "的",
        "を開いて",
        "열고",
        "을 열고",
        "를 열고",
        "and ",
    ] {
        if let Some(rest) = tail.strip_prefix(word) {
            tail = rest.trim_start_matches([' ', '，', ',', '、', '。', ';', '；'])
        }
    }
    Some(tail.trim().to_owned())
}

fn list(dir: &Path, command: &str, stop: &impl Fn() -> bool) -> Result<Vec<Choice>> {
    if command.len() > 2048 {
        return Err("invalid");
    }
    #[cfg(windows)]
    if !local_drive(dir) {
        return Err(NONE);
    }
    let target = after_marker(command);
    let mut choices = Vec::new();
    for file in fs::read_dir(dir).map_err(|_| NONE)?.take(4096).flatten() {
        if stop() {
            return Err("cancelled");
        }
        let path = file.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with(['.','~']) || name.chars().any(|c|c.is_control()||matches!(c,'\u{061c}'|'\u{200b}'|'\u{200e}'|'\u{200f}'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'\u{feff}')){continue}
        if !path.extension().is_some_and(|s| {
            ["xlsx", "csv", "tsv"]
                .iter()
                .any(|x| s.eq_ignore_ascii_case(x))
        }) {
            continue;
        }
        let Some((size, modified)) = available(&path) else {
            continue;
        };
        let Some(stem) = path.file_stem().and_then(|n| n.to_str()) else {
            continue;
        };
        let command = match_command(target, name, stem);
        choices.push(Choice {
            name: name.to_string(),
            path,
            size,
            modified,
            command,
        });
    }
    if choices.is_empty() {
        return Err(NONE);
    }
    // An exact basename is preferable to a short prefix. A collision such
    // as orders.csv and orders.xlsx always leaves both choices on screen.
    if let Some(longest) = choices
        .iter()
        .filter_map(|c| c.command.as_ref().map(String::len))
        .min()
    {
        choices.retain(|c| c.command.as_ref().is_some_and(|x| x.len() == longest))
    }
    choices.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.name.cmp(&b.name)));
    choices.truncate(24);
    Ok(choices)
}

pub(super) fn desktop(command: &str, stop: &impl Fn() -> bool) -> Result<Vec<Choice>> {
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("SNAPLING_QA_DESKTOP") {
        return list(Path::new(&dir), command, stop);
    }
    list(&dirs::desktop_dir().ok_or(NONE)?, command, stop)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[cfg(windows)]
    fn network_or_relative_paths_never_enumerated() {
        for path in [
            r"\\server\share",
            r"\\?\UNC\server\share",
            r"C:\Users\..\Shared",
            r"relative",
        ] {
            assert!(!local_drive(Path::new(path)));
        }
    }
    #[test]
    fn names_only_until_explicit_pick() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        for file in [
            "订单.xlsx",
            "订单明细.csv",
            "订单明细.tsv",
            "~$样例.xlsx",
            "readme.md",
            "work.xlsm",
            "报告.xlsx.exe",
        ] {
            fs::write(dir.join(file), b"not a valid book").unwrap();
        }
        fs::create_dir(dir.join("sub.xlsx")).unwrap();
        let mut items = list(dir, "请打开桌面上的订单明细，看看这张表。", &|| false).unwrap();
        assert_eq!(items.len(), 2);
        for item in &items {
            let view = item.summary();
            assert_eq!(view["task"], "看看这张表。");
            assert!(!view.to_string().contains("not a valid book"));
            assert!(
                !view
                    .to_string()
                    .contains(&dir.file_name().unwrap().to_string_lossy()[..])
            )
        }
        let changed = items.remove(0);
        fs::write(&changed.path, b"edited").unwrap();
        assert_eq!(changed.into_path(), Err("conflict"));
        assert_eq!(list(dir, "", &|| false).unwrap().len(), 3);
        assert_eq!(list(dir, "", &|| true).unwrap_err(), "cancelled");
        let choices = list(
            dir,
            "打开桌面上的《订单.xlsx》，把空白运费填成六元",
            &|| false,
        )
        .unwrap();
        assert_eq!(choices.len(), 1);
        assert_eq!(choices[0].summary()["task"], "把空白运费填成六元")
    }
    #[test]
    fn a_spoken_reference_can_omit_a_file_but_not_a_condition() {
        for (input, task) in [
            ("打开桌面上那个表，帮我计算实付", "帮我计算实付"),
            (
                "轻划，帮我看看桌面上的表格，然后把运费改成六元。",
                "然后把运费改成六元。",
            ),
            (
                "Open the spreadsheet on my desktop and check table",
                "check table",
            ),
            ("デスクトップのシートを開いて、表を確認", "表を確認"),
            ("바탕 화면의 시트를 열고 표 검사", "표 검사"),
            ("桌面上的表不要改，把金额填成8", ""),
            ("打开桌面上的文件", ""),
            (
                "打开桌面上那个表然后清理首尾空格，再计算实付",
                "清理首尾空格，再计算实付",
            ),
            ("桌面上的订单，", ""),
        ] {
            assert_eq!(unbound_task(input), task, "{input}");
        }
        for raw in ["Orders2", "orders-archive", "orders.csv", "orders_test"] {
            assert!(match_command(raw, "Orders.xlsx", "Orders").is_none());
        }
    }
    #[test]
    fn multilingual_commands() {
        for (input, name, task) in [
            (
                "Open desktop Invoices.xlsx, check table",
                "Invoices",
                "check table",
            ),
            ("デスクトップの注文を開いて、表を確認", "注文", "表を確認"),
            ("바탕 화면의 주문을 열고 표 검사", "주문", "표 검사"),
            (
                "帮我把桌面上的订单里的空白运费填成九元",
                "订单",
                "空白运费填成九元",
            ),
        ] {
            assert_eq!(
                match_command(after_marker(input), &format!("{name}.xlsx"), name).unwrap(),
                task
            );
        }
    }
}
