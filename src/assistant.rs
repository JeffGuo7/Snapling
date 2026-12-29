//! Optional, build-pinned desktop companion. No polling, server or WebView in
//! the launcher. A normal build ignores even an executable with this name.
use snapling::companion::verify;
use std::{
    io::{self, Write},
    process::{Command, Stdio},
};

const DIGEST: Option<&str> = option_env!("SNAPLING_ASSISTANT_SHA256");
const UNAVAILABLE: &str = "无法验证轻划助手，请检查组件是否完整。";

pub(crate) fn enabled() -> bool {
    DIGEST.is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub(crate) fn shortcut(input: &str) -> bool {
    matches!(
        input.trim().to_ascii_lowercase().as_str(),
        "助手"
            | "轻划助手"
            | "表格助手"
            | "assistant"
            | "sheet assistant"
            | "アシスタント"
            | "表計算アシスタント"
            | "도우미"
            | "표 도우미"
    )
}

fn spawn(draft: &str, digest: &str) -> io::Result<()> {
    let path = std::env::current_exe()?.with_file_name(format!(
        "snapling-assistant{}",
        std::env::consts::EXE_SUFFIX
    ));
    let _guard = verify(&path, digest)?;
    let mut cmd = Command::new(&path);
    cmd.current_dir(path.parent().ok_or(io::ErrorKind::NotFound)?)
        .args(["--lang", snapling::locale::ui().tag()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .stdin(Stdio::null());
    if !draft.is_empty() {
        cmd.arg("--draft-stdin").stdin(Stdio::piped());
    }
    let mut child = cmd.spawn()?;
    let sent = child
        .stdin
        .take()
        .map_or(Ok(()), |mut pipe| pipe.write_all(draft.as_bytes()));
    // Reap on Unix without waiting on the UI thread.
    #[cfg(unix)]
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    sent
}

pub(crate) fn open(input: &str) -> Result<(), &'static str> {
    let draft = if shortcut(input) { "" } else { input.trim() };
    if draft.len() > 2048 || draft.encode_utf16().count() > 1400 {
        return Err("这条指令太长，请拆成几步。");
    }
    spawn(draft, DIGEST.ok_or(UNAVAILABLE)?).map_err(|_| UNAVAILABLE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::{fs, path::Path};
    #[test]
    fn commands_are_exact_and_never_swallow_longer_drafts() {
        for query in [
            "助手",
            " 表格助手 ",
            "ASSISTANT",
            "アシスタント",
            "표 도우미",
        ] {
            assert!(shortcut(query));
        }
        assert!(!shortcut("请助手算下金额"));
        assert_eq!(open(&"中".repeat(700)), Err("这条指令太长，请拆成几步。"));
    }
    #[test]
    fn an_unpinned_or_modified_companion_cannot_start() {
        let known = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let expected = format!("{:x}", Sha256::digest(fs::read(&known).unwrap()));
        assert!(verify(&known, &expected).is_ok());
        assert!(verify(&known, &"0".repeat(64)).is_err());
        if DIGEST.is_none() {
            assert!(!enabled());
            assert_eq!(open("助手"), Err(UNAVAILABLE));
        }
    }
}
