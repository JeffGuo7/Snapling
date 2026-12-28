//! One short-lived worker per settings dialog. No control handles or form
//! pointers cross threads. The posted message just wakes the window so it can
//! drain its own channel, even if Windows has reused the HWND since then.
use super::{Choice, FINISHED, HWND, PROVIDERS, PostMessageW, base, read_credential, saved_key};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
    mpsc::{self, Receiver, Sender},
};

enum Request {
    Presence(usize),
    Test(usize, Choice, String),
}

pub(super) enum Reply {
    Presence(usize, bool),
    Tested(Result<(), String>),
}

#[derive(Default)]
pub(super) struct Tasks {
    revision: Arc<AtomicUsize>,
    channel: Option<Channel>,
}

struct Channel {
    send: Sender<Request>,
    receive: Receiver<(usize, Reply)>,
}

impl Tasks {
    pub fn start(h: HWND) -> Self {
        let address = h as usize;
        let revision = Arc::<AtomicUsize>::default();
        let current = revision.clone();
        let (send, requests) = mpsc::channel();
        let (answers, receive) = mpsc::channel();
        let worker = std::thread::Builder::new()
            .name("settings".into())
            .spawn(move || {
                while let Ok(request) = requests.recv() {
                    let answer = match request {
                        Request::Presence(index) => {
                            let saved = read_credential(&PROVIDERS[index].id, |_| ()).is_some();
                            (0, Reply::Presence(index, saved))
                        }
                        Request::Test(id, choice, draft) => {
                            let stale = || current.load(Ordering::Acquire) != id;
                            if stale() {
                                continue;
                            }
                            let result = test_key(&choice, draft, saved_key).and_then(|secret| {
                                if stale() {
                                    return Err("已取消".into());
                                }
                                snapling::provider::translate(
                                    &base(),
                                    &choice,
                                    secret,
                                    "Hello",
                                    false,
                                    stale,
                                )
                                .map(drop)
                            });
                            (id, Reply::Tested(result))
                        }
                    };
                    if answers.send(answer).is_err() {
                        break;
                    }
                    unsafe { PostMessageW(address as _, FINISHED, 0, 0) };
                }
            });
        Self {
            revision,
            channel: worker.ok().map(|_| Channel { send, receive }),
        }
    }

    fn send(&self, request: Request) -> bool {
        self.channel
            .as_ref()
            .is_some_and(|c| c.send.send(request).is_ok())
    }

    pub fn check(&self, index: usize) -> bool {
        self.send(Request::Presence(index))
    }

    pub fn cancel(&self) {
        self.revision.fetch_add(1, Ordering::AcqRel);
    }

    pub fn test(&self, choice: Choice, draft: String) -> bool {
        let id = self.revision.fetch_add(1, Ordering::AcqRel) + 1;
        self.send(Request::Test(id, choice, draft))
    }

    pub fn next(&self) -> Option<Reply> {
        let channel = self.channel.as_ref()?;
        while let Ok((id, answer)) = channel.receive.try_recv() {
            // Presence belongs to one provider. A test belongs to one edit,
            // including changes back to a previously selected model or key.
            if matches!(answer, Reply::Presence(..)) || id == self.revision.load(Ordering::Acquire)
            {
                return Some(answer);
            }
        }
        None
    }
}

impl Drop for Tasks {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn test_key(
    choice: &Choice,
    draft: String,
    lookup: impl FnOnce(&str) -> Option<String>,
) -> Result<String, String> {
    if draft.is_empty() {
        lookup(&choice.provider).ok_or_else(|| "请先填写此服务商的密钥。".into())
    } else if draft.bytes().all(|b| b.is_ascii_graphic()) {
        Ok(draft)
    } else {
        Err("请检查密钥中的空格或其他无效字符。".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> Choice {
        Choice {
            provider: "deepseek".into(),
            model: "mock".into(),
            ocr: Default::default(),
        }
    }

    #[test]
    fn test_uses_the_selected_provider_or_explicit_draft_only() {
        let choice = example();
        let missing = test_key(&choice, String::new(), |id| {
            assert_eq!(id, "deepseek");
            None
        });
        assert!(missing.is_err());
        for (input, ok) in [("draft", true), ("invalid key", false)] {
            let result = test_key(&choice, input.into(), |_| panic!("unexpected fallback"));
            assert_eq!(result.is_ok(), ok);
        }
    }

    #[test]
    fn edits_and_retests_reject_late_results_even_for_identical_choices() {
        let (send, requests) = mpsc::channel();
        let (results, receive) = mpsc::channel();
        let tasks = Tasks {
            revision: Default::default(),
            channel: Some(Channel { send, receive }),
        };
        let submit = || {
            assert!(tasks.test(example(), String::new()));
            let Request::Test(id, ..) = requests.try_recv().unwrap() else {
                unreachable!()
            };
            id
        };
        let first = submit();
        tasks.cancel();
        results.send((first, Reply::Tested(Ok(())))).unwrap();
        assert!(tasks.next().is_none());
        let second = submit();
        let third = submit();
        results.send((second, Reply::Tested(Ok(())))).unwrap();
        results.send((0, Reply::Presence(3, true))).unwrap();
        results
            .send((third, Reply::Tested(Err("failed".into()))))
            .unwrap();
        assert!(matches!(tasks.next(), Some(Reply::Presence(3, true))));
        assert!(matches!(tasks.next(), Some(Reply::Tested(Err(_)))));
        assert!(tasks.next().is_none());
    }
}
