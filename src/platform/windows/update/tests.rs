use super::*;
fn scratch() -> std::path::PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
#[ignore = "requires access to the public website and GitHub Releases"]
fn live_update_no_install() {
    let release = latest().expect("fetch website manifest");
    println!("Published v{} ({} bytes)", release.version, release.bytes);
    release.confirm().expect("verify GitHub checksum");
    println!("GitHub checksum matches");
    let mut last = 0;
    let prepared = release
        .download(&scratch(), |n| {
            let pct = n * 100 / release.bytes;
            if pct >= last + 10 {
                last = pct;
                println!("{pct}%")
            }
            Ok(())
        })
        .expect("verify and stage public installer without launching");
    let dir = prepared.workspace.path.clone();
    assert_eq!(
        prepared.lock.metadata().unwrap().len(),
        release.bytes as u64
    );
    drop(prepared);
    assert!(!dir.exists());
}

fn fixture() -> Release {
    Release::parse(include_bytes!("../../../../website/release.json")).unwrap()
}

#[test]
fn offer_only_newer_stable_and_never_install_over_a_portable_copy() {
    let mut r = fixture();
    r.version = "0.10.0".into();
    assert_eq!(
        r.path(),
        "/JeffGuo7/Snapling/releases/download/v0.10.0/Snapling-Setup-x64.exe"
    );
    assert_eq!(
        State::checked(r.clone(), "0.9.99", true),
        State::Available(r.clone())
    );
    assert_eq!(State::checked(r.clone(), "0.10.0", true), State::Current);
    assert_eq!(State::checked(r.clone(), "1.0.0", true), State::Current);
    assert_eq!(State::checked(r.clone(), "0.9.99", false), State::Manual);
    assert_eq!(State::checked(r, "dev", true), State::Manual);
    for bad in [
        "v1.2.3",
        "1.2.3-rc",
        "1.2.3/../bad",
        "2.0",
        "01.02.3",
        "-1.2.3",
        "65536.0.0",
        "1.2.3.4",
    ] {
        assert!(version(bad).is_none());
    }
}

#[test]
fn reject_invalid_manifest_and_changed_download() {
    let good = serde_json::json!({"version":"1.0.0","bytes":3,"sha256":"1".repeat(64)});
    for (key, value) in [
        ("version", serde_json::json!("1.0.0/other")),
        ("bytes", 0.into()),
        ("bytes", (MAX + 1).into()),
        ("sha256", "x".repeat(64).into()),
        ("sha256", "a".into()),
    ] {
        let mut bad = good.clone();
        bad[key] = value;
        assert_eq!(
            Release::parse(bad.to_string().as_bytes()),
            Err(Error::Invalid)
        );
    }
    let mut r = Release::parse(good.to_string().as_bytes()).unwrap();
    r.digest = package::sha256(b"MZa")
        .unwrap()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert!(r.verify(b"MZa").is_ok());
    for bytes in [&b"MZ"[..], b"MZb", b"MZa!", b"www"] {
        assert_eq!(r.verify(bytes), Err(Error::Invalid));
    }
}

#[test]
fn cancelled_download_drops_even_a_queued_installer() {
    let mut c = Client::default();
    let (tx, rx) = mpsc::channel();
    c.events = Some(rx);
    tx.send(Ok(Event::Progress(60))).unwrap();
    assert!(!c.poll());
    assert_eq!(c.state, State::Downloading(60));
    let file = Prepared::new(
        Workspace::new(&scratch(), package::UPDATE_PREFIX).unwrap(),
        b"test only",
    )
    .unwrap();
    let folder = file.workspace.path.clone();
    tx.send(Ok(Event::Ready(file))).unwrap();
    c.click();
    assert_eq!(c.state, State::Idle);
    assert!(!c.poll() && !folder.exists());
    assert!(tx.send(Ok(Event::Progress(90))).is_err());
}

#[test]
fn failed_worker_allows_retry() {
    let (tx, rx) = mpsc::channel();
    let mut c = Client {
        events: Some(rx),
        ..Default::default()
    };
    drop(tx);
    assert!(!c.poll());
    assert_eq!(c.state, State::Failed(Error::Network));
    assert!(!c.busy());
}

#[test]
fn cleanup_is_scoped_to_an_update_workspace() {
    let base = scratch();
    let mut work = Workspace::new(&base, package::UPDATE_PREFIX).unwrap();
    drop(work.stage(b"test").unwrap());
    let id = work.path.file_name().unwrap().to_str().unwrap();
    for bad in [
        "../unrelated",
        "SnaplingUpdate-",
        "SnaplingSetup-123456789012345678901234",
        "SnaplingUpdate-12345678901234567890123/",
    ] {
        assert!(!package::update_name(bad));
    }
    let keep = work.path.join("unrelated");
    fs::write(&keep, b"keep").unwrap();
    clean(&base, id);
    assert!(!work.path.join(INSTALLER).exists());
    assert_eq!(fs::read(&keep).unwrap(), b"keep");
    fs::remove_file(keep).unwrap();
}
