//! Shared translation dispatch. Credentials are resolved only after local validation.
use crate::{engine, provider};
use std::{
    io::{self, BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};
pub struct Reply {
    pub id: usize,
    pub src: String,
    pub result: Result<String, String>,
    pub dict: bool,
}

// Each instance owns exactly one direction. Closing its stdin also ends it
// if the desktop app exits, even during a translation.
pub fn model_process() -> Result<(), Box<dyn std::error::Error>> {
    let exe = std::env::current_exe()?;
    let base = exe.parent().ok_or("目录异常")?;
    engine::init(base)?;
    let mut model: Option<engine::Engine> = None;
    for row in io::stdin().lock().lines() {
        let s: String = serde_json::from_str(&row?)?;
        let pair = engine::direction(&s);
        if model.as_ref().is_none_or(|m| m.pair != pair) {
            drop(model.take());
            model = Some(engine::Engine::load(base, pair)?);
        }
        let result = model
            .as_mut()
            .unwrap()
            .translate(&s, || false)
            .map_err(|e| e.to_string());
        println!("{}", serde_json::to_string(&result)?);
        io::stdout().flush()?;
    }
    Ok(())
}
struct Server {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Server {
    fn new() -> io::Result<Self> {
        let mut child = crate::quiet(&mut Command::new(std::env::current_exe()?))
            .arg("--model")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Self {
            input: child.stdin.take().unwrap(),
            output: BufReader::new(child.stdout.take().unwrap()),
            child,
        })
    }
    fn run(&mut self, s: &str) -> io::Result<Result<String, String>> {
        writeln!(self.input, "{}", serde_json::to_string(s)?)?;
        let mut line = String::new();
        self.output.read_line(&mut line)?;
        Ok(serde_json::from_str(&line)?)
    }
}

#[derive(Default)]
pub struct Translator {
    server: Option<Server>,
}
impl Translator {
    pub fn loaded(&self) -> bool {
        self.server.is_some()
    }
    pub fn release(&mut self) {
        self.server = None;
    }
    pub fn confirmed_image(
        &mut self,
        id: usize,
        crop: &crate::ocr::Crop,
        context: Context<'_>,
        stale: impl Fn() -> bool,
    ) -> Option<Reply> {
        if stale() {
            return None;
        }
        self.release();
        let (src, result) = match context
            .choice
            .as_ref()
            .ok_or_else(|| context.missing.to_owned())
            .and_then(|choice| provider::vision(context.base, choice, crop, context.key, &stale))
        {
            Ok((src, text)) => (src, Ok(text)),
            Err(e) => (String::new(), Err(e)),
        };
        (!stale()).then_some(Reply {
            id,
            src,
            result,
            dict: false,
        })
    }
    pub fn translate(
        &mut self,
        id: usize,
        input: Result<String, &'static str>,
        context: Context<'_>,
        stale: impl Fn() -> bool,
    ) -> Option<Reply> {
        self.dispatch(id, input, context, stale, false)
    }
    pub fn screenshot(
        &mut self,
        id: usize,
        input: Result<String, &'static str>,
        context: Context<'_>,
        stale: impl Fn() -> bool,
    ) -> Option<Reply> {
        self.dispatch(id, input, context, stale, true)
    }
    fn dispatch(
        &mut self,
        id: usize,
        input: Result<String, &'static str>,
        context: Context<'_>,
        stale: impl Fn() -> bool,
        layout: bool,
    ) -> Option<Reply> {
        let Context {
            base,
            choice,
            missing,
            key,
        } = context;
        if stale() {
            return None;
        }
        let mut dict = false;
        let (src, error) = match input {
            Ok(text) => (text, None),
            Err(err) => (String::new(), Some(err)),
        };
        let result = if let Some(e) = error {
            Err(e.to_string())
        } else if src.trim().is_empty() {
            Err("请输入或粘贴要翻译的文字。".into())
        } else if src.chars().count() > 4096 {
            Err("文字超过 4096 个字符，请分段翻译。".into())
        } else if choice.is_none() {
            Err(missing.into())
        } else if let Some(online) = choice.filter(|c| !c.offline()) {
            self.server = None;
            key(&online.provider)
                .ok_or_else(|| provider::KEY_ERROR.to_owned())
                .and_then(|secret| provider::translate(base, &online, secret, &src, layout, &stale))
        } else if !layout && let Some(s) = engine::lookup(base, &src) {
            dict = true;
            Ok(s)
        } else {
            if self.server.is_none() {
                self.server = Server::new().ok()
            }
            let mut run = |line: &str| match self.server.as_mut().map(|m| m.run(line)) {
                Some(Ok(v)) => v,
                _ => {
                    self.server = None;
                    Err("模型启动失败，请检查 models 文件夹和运行库。".into())
                }
            };
            if layout {
                let mut rows = Vec::new();
                for line in src.lines() {
                    if stale() {
                        return None;
                    }
                    match screenshot_row(line, &mut run) {
                        Ok(text) => rows.push(text),
                        Err(e) => {
                            return Some(Reply {
                                id,
                                src,
                                result: Err(e),
                                dict: false,
                            });
                        }
                    }
                }
                Ok(rows.join("\n"))
            } else {
                run(&src)
            }
        };

        (!stale()).then_some(Reply {
            id,
            src,
            result,
            dict,
        })
    }
}

/// OPUS occasionally echoes short menu labels twice. Only retry locally
/// for simple English labels with no repeated words in the source.
pub fn screenshot_row(
    line: &str,
    mut run: impl FnMut(&str) -> Result<String, String>,
) -> Result<String, String> {
    let first = run(line)?;
    if line.len() > 64 || !line.chars().all(|c| c.is_ascii_alphabetic() || c == ' ') {
        return Ok(first);
    }
    let words = line.split_ascii_whitespace().collect::<Vec<_>>();
    if words.is_empty()
        || words.len() > 5
        || words
            .iter()
            .enumerate()
            .any(|(i, w)| words[..i].iter().any(|a| a.eq_ignore_ascii_case(w)))
    {
        return Ok(first);
    }
    let Some(half) = repeated_label(&first) else {
        return Ok(first);
    };
    let title = words
        .iter()
        .map(|word| {
            let mut s = word.to_string();
            s[..1].make_ascii_uppercase();
            s
        })
        .collect::<Vec<_>>()
        .join(" ");
    if title != line
        && let Ok(second) = run(&title)
        && !second.trim().is_empty()
        && repeated_label(&second).is_none()
    {
        return Ok(second);
    }
    Ok(half.to_owned())
}
fn repeated_label(s: &str) -> Option<&str> {
    let half = s.get(..s.len() / 2)?;
    (half.chars().count() >= 2
        && half.chars().all(|c| matches!(c, '\u{3400}'..='\u{9fff}'))
        && half == &s[half.len()..])
        .then_some(half)
}
#[test]
fn only_collapse_unintended_offline_repetitions() {
    assert_eq!(
        screenshot_row("Save", |_| Ok("保存保存".into())).unwrap(),
        "保存"
    );
    assert_eq!(
        screenshot_row("Go go", |_| Ok("前进前进".into())).unwrap(),
        "前进前进"
    );
    assert_eq!(
        screenshot_row("Meeting reminder", |s| Ok(if s == "Meeting Reminder" {
            "会议提醒"
        } else {
            "提醒会议提醒会议"
        }
        .into()))
        .unwrap(),
        "会议提醒"
    );
}

pub struct Context<'a> {
    pub base: &'a Path,
    pub choice: Option<provider::Choice>,
    pub missing: &'static str,
    pub key: fn(&str) -> Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn context() -> Context<'static> {
        Context {
            base: Path::new("."),
            choice: Some(provider::Choice {
                provider: "deepseek".into(),
                model: "demo".into(),
                ocr: Default::default(),
            }),
            missing: "未配置",
            key: |_| panic!("unexpected credential access"),
        }
    }
    #[test]
    fn reject_before_credentials_or_network() {
        let mut t = Translator::default();
        assert!(
            t.translate(1, Ok("hello".into()), context(), || true)
                .is_none()
        );
        for input in [
            Err("未识别"),
            Ok(String::new()),
            Ok(" \n".into()),
            Ok("字".repeat(4097)),
        ] {
            let reply = t.translate(1, input, context(), || false).unwrap();
            assert!(reply.result.is_err());
        }
        assert!(!t.loaded());
    }
}
