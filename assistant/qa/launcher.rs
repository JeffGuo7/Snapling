//! Harmless stand-in for the companion during the main launcher's private
//! desktop smoke test. Only writes into the caller's newly created fixture.
use std::{env, fs::OpenOptions, io::Write};
fn main() {
    if env::var("SNAPLING_QA_ASSISTANT_PROBE").as_deref() != Ok("1") {
        return;
    }
    let dir = env::current_exe().unwrap().parent().unwrap().to_owned();
    let folder = dir.file_name().unwrap().to_str().unwrap();
    let mut args = env::args().skip(1).collect::<Vec<_>>();
    assert_eq!(args.remove(2), "--return-tool");
    assert!((2..=4).contains(&args.len()));
    assert_eq!(args[0], "--lang");
    assert!(folder.starts_with("snapling_qa_") && folder.ends_with(&args[1]));
    assert_eq!(dir.parent().unwrap().file_name().unwrap(), "ui-smoke");
    if args.get(2).is_some_and(|arg| arg == "--inline") {
        let mut line = String::new();
        let read = || {
            let mut s = String::new();
            std::io::stdin().read_line(&mut s).unwrap();
            s
        };
        std::io::stdin().read_line(&mut line).unwrap();
        match line.trim() {
            "\"capture\"" => println!("{{\"handoff\":\"capture\"}}"),
            "\"\"" => {
                assert_eq!(args[3], "--dictate");
                println!("{{\"type\":\"recording\"}}");
                println!("{{\"type\":\"meter\",\"seconds\":3,\"bars\":7}}");
                println!("{{\"type\":\"partial\",\"text\":\"6*\"}}");
                std::io::stdout().flush().unwrap();
                if read() == "finish\n" {
                    println!("{{\"type\":\"decoding\"}}");
                    if dir.join("fail-mic").exists() {
                        println!("{{\"error\":\"Test microphone busy\"}}");
                        return;
                    }
                    println!("{{\"heard\":\"6*7\"}}")
                }
            }
            "\"snapling-action/example.order-check/orders\"" => {
                std::fs::write(dir.join("inspection-received"), line).unwrap();
                println!("{{\"output\":\"rows 2, 3, 5\",\"progress\":\"2 / 2  ·  Review → Export\"}}");
            }
            "\"6*7\"" => println!("{{\"output\":\"42\"}}"),
            "\"(128+32)*0.85\"" => {
                std::fs::write(dir.join("draft-received"), line).unwrap();
                println!("{{\"review\":\"Test confirmation\",\"label\":\"OK\",\"ticket\":1}}");
                std::io::stdout().flush().unwrap();
                assert_eq!(read(), "1\n");
                std::fs::write(dir.join("approved"), "once").unwrap();
                println!("{{\"output\":\"136\"}}");
            }
            _ => panic!("Unexpected draft"),
        }
        return;
    }
    if args.len() == 4 {
        assert_eq!(&args[2..], ["--draft-stdin", "--submit-draft"]);
        let body = std::io::read_to_string(std::io::stdin()).unwrap();
        if body == "capture" {
            print!("capture");
            return;
        }
        assert_eq!(body, "(128+32)*0.85");
        std::fs::write(dir.join("draft-received"), body).unwrap();
        return;
    }
    OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(dir.join("assistant-started"))
        .unwrap()
        .write_all(args[1].as_bytes())
        .unwrap();
}
