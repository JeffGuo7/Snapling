//! One private pipe per launcher submission. No listener or persistent runtime.
//! The same Agent holds its own one-use approvals; no plan comes from the UI.
use super::{agent::Agent, import_voice, registry::Registry, speech, tr};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Read, Write},
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

fn emit(v: Value) -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "{v}")?;
    out.flush()
}
fn review(value: &Value) -> Value {
    let kind = value["review"].as_str().unwrap_or("invalid");
    let mut lines = vec![tr(kind).to_owned()];
    for key in ["provider", "detail"] {
        if let Some(text) = value[key].as_str() {
            lines.push(text.to_owned())
        }
    }
    let mut details = Vec::new();
    if let Some(steps) = value["steps"].as_array() {
        let ids = steps.iter().filter_map(Value::as_str).collect::<Vec<_>>();
        // A compact preview uses localized names, and keeps every canonical ID
        // and the full sequence available even when the status strip is clipped.
        if let Some(progress) = value["progress"].as_str()
            && kind == "steps"
        {
            details.push(progress.to_owned());
            details.extend(
                ids.iter()
                    .enumerate()
                    .map(|(i, id)| format!("{}. {id}", i + 1)),
            );
        } else {
            lines.push(ids.join(" → "));
        }
    }
    if kind == "route" {
        lines.push(tr("routeNotice").into())
    }
    if let Some(text) = value["input"].as_str().filter(|s| !s.is_empty()) {
        lines.push(text.to_owned())
    }
    if let Some(prompt) = value["instruction"].as_str() {
        if kind == "route" {
            details.push(prompt.to_owned())
        } else {
            lines.push(prompt.to_owned())
        }
    }
    if let Some(tools) = value["tools"].as_array() {
        details.push(tr("tools").to_owned());
        details.extend(tools.iter().map(Value::to_string))
    }
    let action = if matches!(kind, "call" | "route" | "external") {
        tr("send")
    } else {
        tr("confirm")
    };
    json!({"review":lines.join("\n\n"),"details":details.join("\n"),"label":action,"ticket":value["ticket"],"dialog":kind=="device","progress":value["progress"]})
}

// Only compact UI events cross the pipe. Keep the strongest peak in each
// interval and avoid repaints when both the clock and level are unchanged.
#[derive(Default)]
struct Feedback {
    last: Option<(Instant, u64, u8)>,
    peak: f64,
    preview: String,
}

impl Feedback {
    fn next(&mut self, v: Value, now: Instant) -> Option<Value> {
        match v["type"].as_str()? {
            "recording" | "decoding" => Some(v),
            "partial" => {
                let text = v["text"].as_str()?.trim();
                if text.is_empty() || text == self.preview {
                    return None;
                }
                self.preview = text.to_owned();
                Some(v)
            }
            "level" => {
                let seconds = v["seconds"].as_u64()?.min(30);
                self.peak = self.peak.max(v["value"].as_f64()?.clamp(0., 1.));
                if self.last.is_some_and(|(last, _, _)| {
                    now.duration_since(last) < Duration::from_millis(150)
                }) {
                    return None;
                }
                let bars = (std::mem::take(&mut self.peak).sqrt() * 12.).ceil() as u8;
                let old = self.last.replace((now, seconds, bars));
                if old.is_some_and(|(_, s, b)| (s, b) == (seconds, bars)) {
                    return None;
                }
                Some(json!({"type":"meter","seconds":seconds,"bars":bars}))
            }
            _ => None,
        }
    }
}

pub(super) fn run(voice: bool) -> io::Result<()> {
    let mut input = io::BufReader::new(io::stdin());
    let mut line = String::new();
    (&mut input).take(16384).read_line(&mut line)?;
    if !line.ends_with('\n') {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let draft: String = serde_json::from_str(&line)?;
    if draft.len() > 2048 || draft.contains('\0') {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let state = Arc::new(AtomicU8::new(speech::RECORDING));
    let stop = || state.load(Ordering::Acquire) == speech::CANCEL;
    let control = state.clone();
    let current = thread::current();
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        loop {
            let mut token = String::new();
            if (&mut input).take(32).read_line(&mut token).is_err() || !token.ends_with('\n') {
                break;
            }
            if voice && token == "finish\n" {
                control.store(speech::FINISH, Ordering::Release);
                current.unpark();
            } else if let Ok(n) = token.trim().parse::<u64>() {
                if tx.try_send(n).is_err() {
                    break;
                }
            } else {
                break;
            }
        }
        control.store(speech::CANCEL, Ordering::Release);
        current.unpark();
    });
    let error = |key: &str| emit(json!({"error":tr(key)}));
    if voice {
        let Some(&model) = speech::installed().first() else {
            emit(json!({"review":tr("voicePick"),"label":tr("confirm"),"ticket":1,"dialog":true}))?;
            if rx.recv() != Ok(1) || stop() {
                return Ok(());
            }
            return match import_voice::select(stop) {
                Ok(_) => emit(json!({"notice":tr("voiceReady")})),
                Err(e) => error(e),
            };
        };
        let mut feedback = Feedback::default();
        return match speech::listen(&state, model, |v| {
            if let Some(event) = feedback.next(v, Instant::now())
                && emit(event).is_err()
            {
                state.store(speech::CANCEL, Ordering::Release)
            }
        }) {
            Ok(text) => emit(json!({"heard":text})),
            Err(e) => error(e),
        };
    }
    let mut registry = Registry::load();
    let mut agent = Agent::default();
    let mut request = json!({"op":"run","text":draft});
    loop {
        let result = match agent.handle(&mut registry, request, stop) {
            Ok(v) => v,
            Err(e) => return error(e),
        };
        if stop() {
            return Ok(());
        }
        let Some(ticket) = result["ticket"].as_u64() else {
            return emit(result);
        };
        emit(review(&result))?;
        if rx.recv() != Ok(ticket) || stop() {
            return Ok(());
        }
        request = json!({"op":"approve","ticket":ticket});
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn meter_is_bounded_and_interim_text_never_commits() {
        let mut feedback = Feedback::default();
        let start = Instant::now();
        let mut level = |at, peak| {
            feedback.next(
                json!({"type":"level","value":peak,"seconds":at/1000}),
                start + Duration::from_millis(at),
            )
        };
        assert_eq!(level(0, 0.).unwrap()["bars"], 0);
        assert!(level(65, 1.).is_none());
        assert_eq!(level(195, 0.).unwrap()["bars"], 12);
        assert!(level(390, 1.).is_none());
        assert_eq!(level(1050, 1.).unwrap()["seconds"], 1);
        let interim = json!({"type":"partial","text":"运费"});
        assert_eq!(feedback.next(interim.clone(), start), Some(interim.clone()));
        assert!(feedback.next(interim, start).is_none());
        assert!(
            feedback
                .next(json!({"type":"heard","text":"x"}), start)
                .is_none()
        );
    }
    #[test]
    fn short_progress_keeps_ids_in_details() {
        let v = review(
            &json!({"review":"steps","progress":"0 / 2 · A → B","steps":["demo.format","system.save"],"input":"sample"}),
        );
        assert_eq!(v["progress"], "0 / 2 · A → B");
        assert!(v["details"].as_str().unwrap().contains("2. system.save"));
        assert!(!v["review"].as_str().unwrap().contains("demo.format"));
        assert!(v["review"].as_str().unwrap().contains("sample"));
    }
    #[test]
    fn review_shows_destination_task_and_entire_catalog_without_control_data() {
        let v = review(
            &json!({"review":"route","ticket":7,"input":"test body","provider":"mock-provider","tools":[["example.a","alpha"]],"instruction":"test prompt"}),
        );
        for item in ["mock-provider", "test body"] {
            assert!(v["review"].as_str().unwrap().contains(item))
        }
        for item in ["example.a", "test prompt"] {
            assert!(v["details"].as_str().unwrap().contains(item))
        }
        assert_eq!(v["ticket"], 7);
        assert!(v["handoff"].is_null());
    }
}
