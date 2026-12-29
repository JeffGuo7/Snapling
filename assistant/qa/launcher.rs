//! Harmless stand-in for the companion during the main launcher's private
//! desktop smoke test. Only writes into the caller's newly created fixture.
use std::{env, fs::OpenOptions, io::Write};
fn main() {
    if env::var("SNAPLING_QA_ASSISTANT_PROBE").as_deref() != Ok("1") {
        return;
    }
    let dir = env::current_exe().unwrap().parent().unwrap().to_owned();
    let folder = dir.file_name().unwrap().to_str().unwrap();
    let args = env::args().skip(1).collect::<Vec<_>>();
    assert_eq!(args.len(), 2);
    assert_eq!(args[0], "--lang");
    assert!(folder.starts_with("snapling_qa_") && folder.ends_with(&args[1]));
    assert_eq!(dir.parent().unwrap().file_name().unwrap(), "ui-smoke");
    OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(dir.join("assistant-started"))
        .unwrap()
        .write_all(args[1].as_bytes())
        .unwrap();
}
