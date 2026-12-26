//! Spawn this test binary as a controllable local worker. No shell, model, or network.
use super::*;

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
        _ => unreachable!(),
    }
}

#[test]
fn rejected_requests_do_not_launch_pi() {
    let call = |deadline, stale| {
        run_pi(
            &mut Command::new("must-not-start-snapling-test-helper"),
            vec![],
            vec![],
            deadline,
            &|| stale,
        )
        .unwrap_err()
        .kind()
    };
    assert_eq!(call(Instant::now(), false), ErrorKind::TimedOut);
    assert_eq!(
        call(Instant::now() + Duration::from_secs(2), true),
        ErrorKind::Interrupted
    );
}

#[test]
fn reply_frame_accepts_unicode_and_rejects_missing_newline() {
    let mut bytes = "第一条\nsecond\n".as_bytes();
    assert_eq!(read_line(&mut bytes).unwrap(), "第一条\n");
    assert_eq!(read_line(&mut bytes).unwrap(), "second\n");
    assert_eq!(
        read_line(&mut bytes).unwrap_err().kind(),
        ErrorKind::InvalidData
    );
}

#[test]
fn blocked_image_write_and_ocr_read_can_be_cancelled() {
    let start = Instant::now();
    let err = run_pi(
        &mut command("blocked"),
        b"{}".to_vec(),
        vec![0; 4 * 1024 * 1024],
        start + Duration::from_secs(5),
        &|| start.elapsed() > Duration::from_millis(80),
    )
    .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Interrupted);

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
