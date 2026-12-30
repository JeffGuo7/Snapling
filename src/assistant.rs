//! Optional, build-pinned desktop companion. No polling, server or WebView in
//! the launcher. A normal build ignores even an executable with this name.
use snapling::companion::verify;
use std::{
    io::{self, Read, Write},
    process::{Command, Stdio},
};

mod inline;
pub(crate) use inline::Session;

pub(crate) fn management(input: &str) -> bool {
    let s = input.trim().strip_prefix("/ ").unwrap_or(input).trim();
    shortcut(s)
        || matches!(s, "import skill" | "导入技能" | "导入 Skill")
        || ["mcp ", "MCP ", "连接 MCP "]
            .iter()
            .any(|prefix| s.starts_with(prefix))
}

const DIGEST: Option<&str> = option_env!("SNAPLING_ASSISTANT_SHA256");
const UNAVAILABLE: &str = "无法验证轻划助手，请检查组件是否完整。";

pub(crate) fn enabled() -> bool {
    DIGEST.is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub(crate) fn shortcut(input: &str) -> bool {
    matches!(
        input.trim().to_ascii_lowercase().as_str(),
        "助手" | "轻划助手" | "assistant" | "アシスタント" | "도우미"
    )
}

/// Prefer a request over a fuzzy plugin hit. Unmatched launcher text already
/// has an inline action and an explicit literal translation shortcut.
pub(crate) fn task(input: &str) -> bool {
    let q = input.trim().to_ascii_lowercase();
    q.starts_with("/ ")
        || [
            "帮我",
            "请帮我",
            "请把",
            "请将",
            "打开",
            "open ",
            "整理一下",
            "整理表格",
            "整理这张表",
            "把表格",
            "mcp ",
            "skill.",
            "导入技能",
            "读取文本",
            "文件列表",
            "整理文件",
            "整理文本",
            "窗口管理",
            "窗口列表",
            "左半屏",
            "右半屏",
            "最大化",
            "切换到",
            "计算 ",
            "换算 ",
            "calculate ",
            "convert ",
            "计算一下",
            "算一下",
            "用轻划",
            "please ",
            "help me ",
            "do this ",
            "お願い",
            "してください",
            "해 줘",
            "해주세요",
        ]
        .iter()
        .any(|s| {
            q.starts_with(s)
                || (matches!(*s, "してください" | "해 줘" | "해주세요") && q.ends_with(s))
        })
}

type ReturnTool = fn(String);
fn spawn(draft: &str, digest: &str, on_tool: Option<ReturnTool>) -> io::Result<()> {
    let path = std::env::current_exe()?
        .with_file_name(format!("snapling-hub{}", std::env::consts::EXE_SUFFIX));
    let _guard = verify(&path, digest)?;
    let mut cmd = Command::new(&path);
    cmd.current_dir(path.parent().ok_or(io::ErrorKind::NotFound)?)
        .args(["--lang", snapling::locale::ui().tag()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .stdin(Stdio::null());
    if on_tool.is_some() {
        cmd.arg("--return-tool").stdout(Stdio::piped());
    }
    if !draft.is_empty() {
        cmd.args(["--draft-stdin", "--submit-draft"])
            .stdin(Stdio::piped());
    }
    let mut child = cmd.spawn()?;
    let sent = child
        .stdin
        .take()
        .map_or(Ok(()), |mut pipe| pipe.write_all(draft.as_bytes()));
    // A single bounded ID, never a path, command line or script. Resolve
    // against the current catalog on the receiving side, after the view hides.
    if let (Some(stdout), Some(deliver)) = (child.stdout.take(), on_tool) {
        std::thread::spawn(move || {
            let mut id = String::new();
            let ok = stdout.take(65).read_to_string(&mut id).is_ok();
            if child.wait().is_ok_and(|s| s.success())
                && ok
                && (3..=64).contains(&id.len())
                && id.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-')
                })
            {
                deliver(id)
            } else if option_env!("SNAPLING_LAB").is_some()
                && std::env::args_os()
                    .nth(1)
                    .is_some_and(|v| v == "--menu-preview")
            {
                // Release the one-shot preview even when dismissed without a tool.
                deliver(String::new())
            }
        });
    } else {
        #[cfg(unix)]
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
    sent
}

pub(crate) fn open(input: &str) -> Result<(), &'static str> {
    open_with(input, None)
}
pub(crate) fn open_with(input: &str, on_tool: Option<ReturnTool>) -> Result<(), &'static str> {
    spawn(draft(input)?, DIGEST.ok_or(UNAVAILABLE)?, on_tool).map_err(|_| UNAVAILABLE)
}
fn draft(input: &str) -> Result<&str, &'static str> {
    let draft = if shortcut(input) {
        ""
    } else {
        input
            .trim()
            .strip_prefix("/ ")
            .unwrap_or(input.trim())
            .trim()
    };
    if draft.len() > 2048 || draft.encode_utf16().count() > 1400 {
        return Err("这条指令太长，请拆成几步。");
    }
    Ok(draft)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::{fs, path::Path};
    #[test]
    fn commands_are_exact_and_never_swallow_longer_drafts() {
        for query in ["助手", " 轻划助手 ", "ASSISTANT", "アシスタント", "도우미"] {
            assert!(shortcut(query));
        }
        assert!(!shortcut("请助手算下金额"));
        assert!(!shortcut("表格助手"));
        for q in [
            "帮我算一下 8*12",
            "/ 清洗",
            "Please calculate 8",
            "整理してください",
            "정리해 줘",
        ] {
            assert!(task(q));
        }
        for q in [
            "22",
            "https://example.com",
            "/home/test",
            "Hello world",
            "表格助手",
        ] {
            assert!(!task(q));
        }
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
