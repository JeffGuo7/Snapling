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
        let mapped = s.plan(name);
        assert!(
            matches!(&mapped,Ok(plan) if matches!(plan.steps[0],snapling_assistant::action::Step::Extension{..})),
            "{lang} {name} {mapped:?}"
        );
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

#[test]
fn a_proposal_can_combine_enabled_skills_and_wasm_but_not_request_privileges() {
    use snapling_assistant::planner;
    let mut s = Session::default();
    s.load(Book::text(DEMO[0]).unwrap());
    let group = r#"{"steps":[{"op":"skill","id":"sample-orders"},{"op":"extension","id":"bulk-price","column":"折后价","inputs":["单价","数量"]},{"op":"calculate","column":"优惠","expression":"([单价]-[折后价])*[数量]"}]}"#;
    assert!(planner::decode(group, &s).is_err());
    s.registry
        .add(Contribution::decode(SKILLS[0]).unwrap())
        .unwrap();
    s.registry.add(Contribution::decode(BULK).unwrap()).unwrap();
    let payload = planner::payload(&s, "按技能整理再核对优惠").unwrap();
    assert!(payload.contains("sample-orders") && payload.contains("bulk-price"));
    assert!(
        !payload.contains("SL-401")
            && !payload.contains("snapling-actions")
            && !payload.contains("wasm")
    );
    for op in [
        r#"{"op":"skill","id":"sample-orders","script":"test"}"#,
        r#"{"op":"skill","id":"bulk-price"}"#,
        r#"{"op":"skill","id":"nonexistent"}"#,
        r#"{"op":"extension","id":"sample-orders","column":"x","inputs":["单价","数量"]}"#,
        r#"{"op":"skill","id":"sample-orders"},{"op":"skill","id":"sample-orders"},{"op":"trim"}"#,
    ] {
        assert!(
            planner::decode(&format!(r#"{{"steps":[{op}]}}"#), &s).is_err(),
            "{op}"
        );
    }
    let plan = planner::decode(group, &s).unwrap();
    assert_eq!(plan.steps.len(), 6);
    s.perform(s.revision, &plan, &|| false).unwrap();
    assert_eq!(value(&s, 1, 5), "87.8");
    assert_eq!(value(&s, 3, 7), "11.25");
    assert_eq!(value(&s, 3, 8), "5");
    s.history(true).unwrap();
    assert!(!s.unsaved());
    assert_eq!(s.document().unwrap().grid().draft.width, 5);
}

#[test]
fn custom_action_discovery_is_revocable_and_cannot_shadow_a_local_command() {
    let mut s = Session::default();
    let make = |id: &str, name: &str| {
        Contribution::decode(&BULK.replace("bulk-price", id).replace("满三件打九折", name)).unwrap()
    };
    s.registry
        .add(make("discount-test", "测试三件九折"))
        .unwrap();
    let matches = |s: &Session| {
        s.registry.contextual(0, s.document().ok().map(Book::grid))[0]["matches"] == true
    };
    assert!(!matches(&s));
    for raw in [
        "售价\t数量\n10\t3",
        "单价\t单价\t数量\n10\t10\t3",
        "单价\t折后单价\t数量\n10\t9\t3",
        "单价\t数量",
    ] {
        if let Ok(b) = Book::text(raw) {
            s.load(b);
            assert!(!matches(&s), "{raw}");
        }
    }
    let mut b = Book::text("单价\t数量\t折后单价\n10\t3\t9").unwrap();
    b.sheets[0].hidden_cols[2] = true;
    s.load(b);
    assert!(!matches(&s));
    let mut b = Book::text(DEMO[0]).unwrap();
    b.sheets[0].hidden_cols[2] = true;
    s.load(b);
    assert!(!matches(&s));
    s.load(Book::text(DEMO[0]).unwrap());
    assert!(matches(&s));
    let run = "运行测试3件9折。";
    assert!(s.plan(run).is_ok());
    assert!(s.plan("不要运行测试三件九折").is_err());
    s.registry.add(make("second", "测试3件9折")).unwrap();
    assert!(s.plan(run).is_err(), "ambiguous alias");
    assert!(s.plan("运行 discount-test").is_ok());
    s.remove("second").unwrap();
    s.remove("discount-test").unwrap();
    assert!(s.plan(run).is_err());
    let cmd = "清理首尾空格";
    let expected = s.plan(cmd).unwrap();
    s.registry.add(make("other", cmd)).unwrap();
    assert_eq!(s.plan(cmd).unwrap().steps, expected.steps);
    assert!(!s.unsaved());
}

#[test]
fn header_matching_resolves_new_outputs_in_step_order_without_running_any_operator() {
    let raw = SKILLS[0].replace(r#""source": "订单号""#, r#""source": "实付""#);
    let mut s = Session::default();
    s.load(Book::text(DEMO[0]).unwrap());
    s.registry.add(Contribution::decode(&raw).unwrap()).unwrap();
    let hints = || s.registry.contextual(0, s.document().ok().map(Book::grid));
    assert_eq!(hints()[0]["matches"], true);
    assert!(s.document().unwrap().grid().draft.changes.is_empty());
    s.turn(s.revision, "sample-orders", None, &|| false)
        .unwrap();
    assert_eq!(value(&s, 1, 5), "87.8");
    assert_eq!(s.snapshot()["plugins"][0]["matches"], false);
    s.history(true).unwrap();
    assert_eq!(s.snapshot()["plugins"][0]["matches"], true);
}
