//! Spawn this test binary as a controllable local worker. No shell, model, or network.
use super::*;
use crate::provider::Choice;
use crate::translation::{Context, MODEL_FAILED, MODEL_TIMED_OUT, Translator};

fn command(mode: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([
            "--exact",
            "translation::process::tests::fixture",
            "--ignored",
            "--nocapture",
        ])
        .env("SNAPLING_PIPE_FIXTURE", mode);
    command
}

#[test]
#[ignore = "subprocess used by the pipe tests"]
fn fixture() {
    let Ok(mode) = std::env::var("SNAPLING_PIPE_FIXTURE") else {
        return;
    };
    let mut input = io::stdin().lock();
    match mode.as_str() {
        "blocked" => thread::sleep(Duration::from_secs(10)),
        "eof" => {
            let mut data = Vec::new();
            input.read_to_end(&mut data).unwrap();
            println!("received {} bytes", data.len());
        }
        "lines" => {
            println!("\nready");
            for request in input.lines() {
                let request = request.unwrap();
                if request.is_empty() {
                    continue;
                }
                let text: String = serde_json::from_str(&request).unwrap();
                match text.as_str() {
                    "slow" => thread::sleep(Duration::from_secs(10)),
                    "broken" => println!("invalid"),
                    _ => println!("{}", serde_json::json!({"Ok": text})),
                }
            }
        }
        _ => unreachable!(),
    }
}

fn ready() -> JsonProcess {
    let mut process = JsonProcess::start(&mut command("lines")).unwrap();
    // Drain the test harness preamble before exercising the real request protocol.
    let deadline = Instant::now() + Duration::from_secs(5);
    for _ in 0..10 {
        let line = process
            .exchange(vec![], vec![], deadline, &|| false)
            .unwrap();
        if line.trim() == "ready" {
            return process;
        }
    }
    panic!("mock process did not start")
}

#[test]
fn cancelled_screenshot_drops_server_and_next_request_succeeds() {
    let mut translator = Translator {
        server: Some(ready()),
    };
    let context = Context {
        base: std::path::Path::new("."),
        choice: Some(Choice {
            provider: "offline".into(),
            model: "mock".into(),
            ocr: Default::default(),
        }),
        key: |_| panic!("unexpected credential access"),
        missing: "missing",
    };
    let start = Instant::now();
    let reply = translator.screenshot(42, Ok("First\nslow\nLast".into()), context, || {
        start.elapsed() > Duration::from_millis(80)
    });
    assert!(reply.is_none());
    assert!(!translator.loaded());
    assert!(start.elapsed() < Duration::from_secs(4));

    translator.server = Some(ready());
    for text in ["new", "下一行", "newline\nand quote\""] {
        let deadline = Instant::now() + Duration::from_secs(4);
        assert_eq!(
            translator.offline_line(text, deadline, &|| false).unwrap(),
            text
        );
        assert!(translator.loaded());
    }
    translator.release();
    assert!(!translator.loaded());
}

#[test]
fn timeout_and_bad_json_invalidate_the_offline_server() {
    for (text, timeout_ms, message) in [
        ("slow", 80, MODEL_TIMED_OUT),
        ("broken", 4000, MODEL_FAILED),
    ] {
        let mut translator = Translator {
            server: Some(ready()),
        };
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        assert_eq!(
            translator
                .offline_line(text, deadline, &|| false)
                .unwrap_err(),
            message
        );
        assert!(!translator.loaded());
    }
}

#[test]
fn blocked_image_write_and_ocr_read_can_be_cancelled() {
    let mut client = JsonProcess::start(&mut command("blocked")).unwrap();
    let start = Instant::now();
    let err = client
        .exchange(
            b"{}".to_vec(),
            vec![0; 4 * 1024 * 1024],
            start + Duration::from_secs(5),
            &|| start.elapsed() > Duration::from_millis(80),
        )
        .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Interrupted);
    assert!(client.child.0.is_none());

    let start = Instant::now();
    let err = run_to_end(
        &mut command("blocked"),
        vec![1],
        start + Duration::from_secs(5),
        &|| start.elapsed() > Duration::from_millis(80),
    )
    .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Interrupted);
    let err = run_to_end(
        &mut command("blocked"),
        vec![2],
        Instant::now() + Duration::from_millis(80),
        &|| false,
    )
    .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::TimedOut);
}

#[test]
fn dropping_a_stalled_worker_closes_its_stdout() {
    let (child, _input, mut output) = Process::spawn(&mut command("blocked")).unwrap();
    let (send, done) = mpsc::channel();
    thread::spawn(move || {
        let _ = send.send(io::copy(&mut output, &mut io::sink()));
    });
    drop(child);
    done.recv_timeout(Duration::from_secs(4)).unwrap().unwrap();
}

#[test]
fn ocr_receives_eof_and_framing_has_a_limit() {
    let result = run_to_end(
        &mut command("eof"),
        vec![0; 131072],
        Instant::now() + Duration::from_secs(5),
        &|| false,
    )
    .unwrap();
    assert!(result.contains("received 131072 bytes"));
    for data in [b"truncated".to_vec(), vec![b'x'; MAX_OUTPUT as usize + 1]] {
        let err = read_line(&mut data.as_slice()).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidData);
    }
}
