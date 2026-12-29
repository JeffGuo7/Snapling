use base64::{Engine as _, engine::general_purpose::STANDARD};
use snapling_assistant::{book::Book, intent::DEMO, registry::Contribution, session::Session};
const BULK: &str = include_str!("../examples/bulk-price.snapling-action");
const SKILLS: [&str; 4] = [
    include_str!("../examples/zh-CN/sample-orders/SKILL.md"),
    include_str!("../examples/en-US/sample-orders/SKILL.md"),
    include_str!("../examples/ja-JP/sample-orders/SKILL.md"),
    include_str!("../examples/ko-KR/sample-orders/SKILL.md"),
];
fn value(s: &Session, r: usize, c: usize) -> &str {
    let g = s.document().unwrap().grid();
    g.text(&g.draft, r, c)
}
#[test]
fn wasm_is_reproducible_and_works_in_all_locales() {
    let src = include_str!("../examples/bulk-price.wat");
    let manifest = serde_json::from_str::<serde_json::Value>(BULK).unwrap();
    assert_eq!(
        manifest["wasm"],
        STANDARD.encode(wat::parse_str(src).unwrap())
    );
    for (lang, example) in DEMO.iter().enumerate() {
        let mut s = Session::default();
        s.language = lang;
        s.load(Book::text(example).unwrap());
        let name = manifest["names"][lang].as_str().unwrap();
        assert!(s.registry.command(name, lang).is_none());
        s.registry.add(Contribution::decode(BULK).unwrap()).unwrap();
        s.turn(s.revision, name, None, &|| false).unwrap();
        assert_eq!(value(&s, 1, 5), "39.9");
        assert_eq!(value(&s, 3, 5), "11.25");
        s.turn(s.revision, "C2=3", None, &|| false).unwrap();
        assert_eq!(value(&s, 1, 5), "35.91");
        assert_eq!(s.remove("bulk-price"), Err("pluginUsed"));
        s.close();
        s.remove("bulk-price").unwrap();
    }
}
#[test]
fn sample_skills_use_real_drafts_and_one_undo() {
    for (lang, skill) in SKILLS.iter().enumerate() {
        let mut s = Session::default();
        s.language = lang;
        let cmd = Contribution::decode(skill).unwrap();
        let operations = cmd.summary(lang);
        s.registry.add(cmd).unwrap();
        s.load(Book::text(DEMO[lang]).unwrap());
        s.turn(
            s.revision,
            operations["title"].as_str().unwrap(),
            None,
            &|| false,
        )
        .unwrap();
        assert_eq!(value(&s, 1, 5), "87.8");
        assert_eq!(value(&s, 2, 3), "0");
        assert_eq!(value(&s, 5, 6), "");
        s.history(true).unwrap();
        assert!(!s.unsaved());
    }
}
#[test]
fn skills_cannot_add_host_privileges() {
    for raw in [
        "file",
        "exec",
        "save",
        "load",
        "network",
        "clipboard",
        "listen",
    ] {
        assert!(
            Contribution::decode(&SKILLS[0].replace("\"trim\"", &format!("\"{raw}\""))).is_err()
        );
    }
    assert!(Contribution::decode(&[SKILLS[0], SKILLS[0]].concat()).is_err());
    assert!(
        Contribution::decode(&BULK.replace("\"version\": 1", "\"version\":1,\"path\":\"worker\""))
            .is_err()
    );
}
