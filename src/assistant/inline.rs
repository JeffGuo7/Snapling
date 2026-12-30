//! Transient launcher sessions. File verification, process creation and blocking
//! pipe I/O stay off the UI thread. Dropping the session closes the control pipe.
use super::{DIGEST, UNAVAILABLE, verify};
use serde_json::{Value, json};
use snapling::locale::{self, t};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError},
    },
    thread,
};

pub(crate) struct Session {
    requests: SyncSender<String>,
    inbox: Receiver<Value>,
    ticket: Option<u64>,
    voice: bool,
    done: bool,
    cancelled: Arc<AtomicBool>,
}
impl Drop for Session {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}
fn failure() -> Value {
    json!({"error":t(UNAVAILABLE)})
}

impl Session {
    pub fn start(text: &str, voice: bool, wake: fn()) -> Result<Self, &'static str> {
        let digest = DIGEST.ok_or(UNAVAILABLE)?;
        let text = super::draft(text)?.to_owned();
        let lang = locale::ui().tag();
        let (requests, commands) = mpsc::sync_channel::<String>(2);
        let (tx, inbox) = mpsc::sync_channel(8);
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        thread::Builder::new()
            .name("launcher-task".into())
            .spawn(move || {
                let push = |value| {
                    tx.send(value).map_err(|_| io::ErrorKind::BrokenPipe)?;
                    wake();
                    Ok::<_, io::Error>(())
                };
                let run = || -> io::Result<()> {
                    let path = std::env::current_exe()?
                        .with_file_name(format!("snapling-hub{}", std::env::consts::EXE_SUFFIX));
                    let guard = verify(&path, digest)?;
                    let mut cmd = Command::new(&path);
                    cmd.current_dir(path.parent().ok_or(io::ErrorKind::NotFound)?)
                        .args(["--lang", lang, "--return-tool", "--inline"])
                        .stdin(Stdio::piped())
                        .stdout(Stdio::piped())
                        .stderr(Stdio::null());
                    if voice {
                        cmd.arg("--dictate");
                    }
                    if stop.load(Ordering::Acquire) {
                        return Ok(());
                    }
                    let mut child = cmd.spawn()?;
                    drop(guard);
                    let mut input = child.stdin.take().unwrap();
                    let mut output = BufReader::new(child.stdout.take().unwrap());
                    let pump = || -> io::Result<()> {
                        writeln!(input, "{}", json!(text))?;
                        thread::Builder::new()
                            .name("launcher-control".into())
                            .spawn(move || {
                                for command in commands {
                                    if writeln!(input, "{command}").is_err() {
                                        break;
                                    }
                                }
                            })?;
                        loop {
                            let mut line = String::new();
                            (&mut output).take(512 * 1024).read_line(&mut line)?;
                            if !line.ends_with('\n') {
                                return Err(io::ErrorKind::InvalidData.into());
                            }
                            let value: Value = serde_json::from_str(&line)?;
                            let more = value["ticket"].is_u64() || value["type"].is_string();
                            push(value)?;
                            if !more {
                                return Ok(());
                            }
                        }
                    };
                    let result = pump();
                    if result.is_err() {
                        let _ = child.kill();
                    }
                    let _ = child.wait();
                    result
                };
                if run().is_err() {
                    let _ = push(failure());
                }
            })
            .map_err(|_| UNAVAILABLE)?;
        Ok(Self {
            requests,
            inbox,
            ticket: None,
            voice,
            cancelled,
            done: false,
        })
    }

    pub fn approve(&mut self) -> bool {
        self.ticket
            .take()
            .is_some_and(|id| self.requests.try_send(id.to_string()).is_ok())
    }
    pub fn finish_voice(&mut self) -> bool {
        std::mem::take(&mut self.voice) && self.requests.try_send("finish".into()).is_ok()
    }

    pub fn poll(&mut self) -> Option<Value> {
        if self.done {
            return None;
        }
        let value = match self.inbox.try_recv() {
            Ok(v) => v,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => failure(),
        };
        if let Some(id) = value["ticket"].as_u64()
            && value["review"].is_string()
        {
            self.ticket = Some(id);
            self.voice = false;
        } else if !matches!(value["type"].as_str(), Some("recording" | "decoding")) {
            self.done = true;
        }
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_a_fresh_review_for_every_approval() {
        let (tx, inbox) = mpsc::sync_channel(1);
        let (requests, commands) = mpsc::sync_channel(1);
        let mut session = Session {
            requests,
            inbox,
            ticket: None,
            voice: false,
            cancelled: Default::default(),
            done: false,
        };
        assert!(!session.approve());
        for id in 1..=2 {
            tx.send(json!({"review":"details","ticket":id})).unwrap();
            session.poll().unwrap();
            assert!(!session.finish_voice());
            assert!(session.approve());
            assert!(!session.approve());
            assert_eq!(commands.recv().unwrap(), id.to_string());
        }
        drop(session);
        assert!(commands.recv().is_err());
    }
}
