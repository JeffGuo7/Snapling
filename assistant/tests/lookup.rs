//! Cross-sheet edits can only fill known, empty cells after confirmation.
use snapling_assistant::{action::Plan, book::Book, planner, session::Session};

fn setup(target: &str, source: &str, sheet: &str) -> Session {
    let mut b = Book::text(target).unwrap();
    let mut other = Book::text(source).unwrap().sheets.remove(0);
    other.name = sheet.into();
    b.sheets.push(other);
    let mut s = Session::default();
    s.load(b);
    s
}
fn value(s: &Session, r: usize, c: usize) -> &str {
    let g = s.document().unwrap().grid();
    g.text(&g.draft, r, c)
}
fn demo() -> Session {
    setup(
        "货号\t商品名\t单价\t数量\n001\t\t\t2\n1\t保留\t\t2\n03\t\t\t3\n04\t\t60\t4\n\t\t\t1\n005\t\t\t6",
        "单价\t商品名\t货号\n39.9\t茶杯\t001\n59.8\t杯垫\t1\n4\t暖壶\t03\n6\t暖壶\t03\n\t=1+1\t005",
        "商品资料",
    )
}
const OP: &str = "按货号从商品资料补全商品名和单价";
const PLAN: &str =
    r#"{"steps":[{"op":"lookup","sheet":"商品资料","key":"货号","columns":["商品名","单价"]}]}"#;
#[test]
fn fill_is_one_reversible_turn_and_every_value_has_evidence() {
    let mut s = demo();
    let rev = s.revision;
    let out = s.turn(rev, OP, None, &|| false).unwrap();
    let p = &out["lookup"];
    assert_eq!(p["fill"], 4);
    assert_eq!(p["deferred"], 6);
    assert_eq!(p["kept"], 2);
    assert_eq!(p["lines"][0]["source"], "B2");
    assert_eq!(p["lines"][1]["cell"], "C2");
    assert_eq!(p["lines"][2]["value"], "59.8");
    let other = s.lookup_page(s.revision, true, 0).unwrap();
    let skipped = &other["lookup"]["lines"];
    assert_eq!(skipped[0]["reason"], "lookupDuplicate");
    assert_eq!(skipped[2]["reason"], "lookupMissing");
    assert_eq!(skipped[3]["reason"], "lookupKey");
    assert_eq!(skipped[5]["reason"], "lookupNoValue");
    assert!(!s.unsaved());
    assert_eq!(value(&s, 1, 1), "");
    assert_eq!(s.confirm_lookup(rev, &|| false), Err("stale"));
    let current = s.revision;
    s.confirm_lookup(current, &|| false).unwrap();
    assert_eq!(s.confirm_lookup(current, &|| false), Err("stale"));
    assert_eq!(value(&s, 1, 1), "茶杯");
    assert_eq!(value(&s, 1, 2), "39.9");
    assert_eq!(value(&s, 2, 1), "保留");
    assert_eq!(value(&s, 2, 2), "59.8");
    assert_eq!(value(&s, 3, 1), "");
    assert_eq!(value(&s, 4, 2), "60");
    assert_eq!(value(&s, 6, 1), "=1+1");
    assert!(s.unsaved());
    let b = s.document().unwrap();
    assert!(!b.grid().numeric(&b.grid().draft, 6, 1));
    assert!(!b.sheets[1].dirty());
    s.history(true).unwrap();
    assert!(!s.unsaved());
    s.history(false).unwrap();
    assert_eq!(value(&s, 2, 2), "59.8");
}
#[test]
fn natural_phrases_are_equivalent_and_data_remains_local() {
    let mut s = demo();
    for phrase in [
        OP,
        "按货号补齐商品名、单价。",
        "帮我从商品资料按货号补全商品名和单价",
        "请你按照货号，从商品资料里补全商品名和单价。",
        "Fill Name and Price from Catalog by SKU",
        "商品台帳から品番で商品名と単価を補完",
        "제품표에서 품번 기준으로 상품명 및 단가 채우기",
    ] {
        let mut local;
        let t = if phrase.starts_with("Fill") {
            local = setup(
                "SKU\tName\tPrice\nA\t\t\nB\t\t",
                "SKU\tPrice\tName\nA\t20\tCup\nB\t3\tKey",
                "Catalog",
            );
            &mut local
        } else if phrase.starts_with("商品台帳") {
            local = setup(
                "品番\t商品名\t単価\nA\t\t\nB\t\t",
                "品番\t単価\t商品名\nA\t20\t杯\nB\t3\t皿",
                "商品台帳",
            );
            &mut local
        } else if phrase.starts_with("제품표") {
            local = setup(
                "품번\t상품명\t단가\nA\t\t\nB\t\t",
                "품번\t단가\t상품명\nA\t20\t컵\nB\t3\t접시",
                "제품표",
            );
            &mut local
        } else {
            &mut s
        };
        let out = t
            .turn(t.revision, phrase, None, &|| false)
            .unwrap_or_else(|e| panic!("{phrase}: {e}"));
        assert_eq!(out["lookup"]["fill"], 4, "{phrase}");
        assert!(!t.unsaved());
    }
    let payload = planner::payload(&s, "补全空白").unwrap();
    assert!(!payload.contains("商品资料") && !payload.contains("茶杯"));
    let plan = planner::decode(PLAN, &s).unwrap();
    assert_eq!(s.perform(s.revision, &plan, &|| false), Err("lookupReview"));
    let preview = s
        .try_intent(s.revision, "按编号补全", plan, &|| false)
        .unwrap();
    assert_eq!(preview["lookup"]["fill"], 4);
    s.clear_lookup();
    assert_eq!(s.confirm_lookup(s.revision, &|| false), Err("stale"));
}
#[test]
fn no_cross_sheet_scope_leak_or_late_approval() {
    let mut s = demo();
    let mut second = demo().book.unwrap().sheets.remove(1);
    second.name = "别的资料".into();
    s.book.as_mut().unwrap().sheets.push(second);
    let choose = s
        .turn(s.revision, "按货号补全商品名和单价", None, &|| false)
        .unwrap();
    assert_eq!(choose["lookupSources"].as_array().unwrap().len(), 2);
    assert_eq!(s.confirm_lookup(s.revision, &|| false), Err("stale"));
    assert_eq!(s.turn(s.revision, OP, None, &|| true), Err("cancelled"));
    assert_eq!(s.confirm_lookup(s.revision, &|| false), Err("stale"));
    s.turn(s.revision, OP, None, &|| false).unwrap();
    assert_eq!(s.confirm_lookup(s.revision, &|| true), Err("cancelled"));
    assert!(!s.unsaved());
    s.turn(s.revision, OP, None, &|| false).unwrap();
    s.select(1).unwrap();
    assert_eq!(s.confirm_lookup(s.revision, &|| false), Err("stale"));
    assert_eq!(
        s.turn(s.revision, OP, None, &|| false),
        Err("lookupUnavailable")
    );
    assert!(!s.unsaved());
    for invalid in [
        PLAN.replace("商品名", "货号"),
        PLAN.replace("商品名", "@B"),
        PLAN.replace("单价", "商品名"),
        PLAN.replace("}]", "},{\"op\":\"trim\"}]"),
        PLAN.replace("\"key\":", "\"path\":\"other.xlsx\",\"key\":"),
    ] {
        assert!(Plan::parse(&invalid).is_err(), "{invalid}")
    }
}
#[test]
fn spaces_hidden_values_and_locked_cells_are_preserved() {
    let mut s = demo();
    let b = s.book.as_mut().unwrap();
    b.sheets[1].rows[1].hidden = true;
    b.sheets[1].rows[2].cells[0].suspect = true;
    b.sheets[0].rows[6].cells[1].text = " ".into();
    let out = s.turn(s.revision, OP, None, &|| false).unwrap();
    assert_eq!(out["lookup"]["fill"], 0);
    assert_eq!(out["lookup"]["skipped"], true);
    assert!(!out.to_string().contains("茶杯"));
    assert_eq!(s.confirm_lookup(s.revision, &|| false), Err("unchanged"));
    let b = s.book.as_mut().unwrap();
    b.sheets[1].hidden_cols[2] = true;
    assert_eq!(
        s.lookup_sources(&|| false).unwrap()["lookupSources"][0]["fields"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(s.turn(s.revision, OP, None, &|| false), Err("column"));
    s.book.as_mut().unwrap().sheets[1].protected = true;
    assert_eq!(s.lookup_sources(&|| false), Err("lookupUnavailable"));
    assert!(!s.unsaved())
}
#[test]
fn pages_round_trip_without_sending_the_source_book() {
    let source = (0..41)
        .map(|x| format!("\nN{x}\tinfo{x}"))
        .collect::<String>();
    let target = (0..43).map(|x| format!("\nN{x}\t")).collect::<String>();
    let mut s = setup(
        &format!("ID\tName{target}"),
        &format!("ID\tName{source}"),
        "Data",
    );
    let out = s
        .turn(s.revision, "Fill Name from Data by ID", None, &|| false)
        .unwrap();
    assert_eq!(out["lookup"]["lines"].as_array().unwrap().len(), 8);
    assert_eq!(out["lookup"]["fill"], 41);
    assert_eq!(out["lookup"]["deferred"], 2);
    let end = s.lookup_page(s.revision, false, 99999).unwrap();
    assert_eq!(end["lookup"]["lines"][0]["source"], "B42");
    assert_eq!(end["lookup"]["lines"].as_array().unwrap().len(), 1);
    s.confirm_lookup(s.revision, &|| false).unwrap();
    assert_eq!(s.document().unwrap().changed(), 41);
    assert_eq!(value(&s, 42, 1), "");
    s.history(true).unwrap();
    assert_eq!(s.document().unwrap().changed(), 0);
}

#[test]
fn every_builtin_practice_joins_and_roundtrips_two_real_sheets() {
    for lang in 0..4 {
        let (b, prompt) = Book::lookup_example(lang).unwrap();
        let mut s = Session::default();
        s.language = lang;
        s.load(b);
        let preview = s.turn(s.revision, prompt, None, &|| false).unwrap();
        assert_eq!(preview["lookup"]["fill"], 7, "{lang}");
        assert_eq!(preview["lookup"]["deferred"], 5);
        s.confirm_lookup(s.revision, &|| false).unwrap();
        let b = s.document().unwrap();
        let reopened = Book::xlsx(b.export().unwrap()).unwrap();
        assert_eq!(reopened.sheets.len(), 2);
        assert_eq!(reopened.grid().source(1, 0), "001");
        assert_eq!(reopened.grid().source(1, 1), b.sheets[1].source(3, 1));
        assert_eq!(reopened.grid().source(1, 2), "39.9");
        assert_eq!(reopened.sheets[1].name, b.sheets[1].name);
        assert_eq!(reopened.sheets[1].source(4, 0), "A-04");
        assert_eq!(reopened.grid().source(4, 1), "");
    }
}

#[test]
fn a_skill_can_only_propose_a_join_and_disappears_on_the_wrong_sheet() {
    let extension = format!(
        "---\nname: product-match\ndescription: 匹配商品信息\n---\n\n```snapling-actions\n{PLAN}\n```\n"
    );
    let mut s = demo();
    s.registry
        .add(snapling_assistant::registry::Contribution::decode(&extension).unwrap())
        .unwrap();
    assert_eq!(s.snapshot()["plugins"][0]["matches"], true);
    let preview = s
        .turn(s.revision, "运行匹配商品信息", None, &|| false)
        .unwrap();
    assert_eq!(preview["lookup"]["fill"], 4);
    assert!(!s.unsaved());
    let plan = planner::decode(r#"{"steps":[{"op":"skill","id":"product-match"}]}"#, &s).unwrap();
    let next = s
        .try_intent(s.revision, "匹配商品信息", plan, &|| false)
        .unwrap();
    assert_eq!(preview, next);
    assert!(!s.unsaved());
    let result = s.confirm_lookup(s.revision, &|| false).unwrap();
    assert_eq!(result["lookupDone"]["first"]["cell"], "B4");
    assert_eq!(result["lookupDone"]["first"]["index"], 2);
    s.select(1).unwrap();
    assert_eq!(s.snapshot()["plugins"][0]["matches"], false);
    assert_eq!(s.confirm_lookup(s.revision, &|| false), Err("stale"));
}

#[test]
fn wrong_match_cannot_leak_through_locked_or_repeated_headers() {
    let mut s = setup(
        "Code\tName\tPrice\nP1\t\t10",
        "Code\tName\tName\nP1\twrong\tother",
        "Source",
    );
    assert_eq!(s.snapshot()["doc"]["canMatch"], false);
    assert_eq!(
        s.turn(s.revision, "Fill Name from Source by Code", None, &|| false),
        Err("ambiguous")
    );
    let mut s = setup(
        "ID\tName\n001\t\n1\t\nA1\t\nA2\t",
        "ID\tName\n1\tOne\nA1\tHidden\nA2\t=1+1",
        "Sheet & <Items>",
    );
    s.book.as_mut().unwrap().sheets[1].rows[2].cells[1].suspect = true;
    let out = s
        .turn(
            s.revision,
            "Fill Name from Sheet & <Items> by ID",
            None,
            &|| false,
        )
        .unwrap();
    assert_eq!(out["lookup"]["fill"], 2);
    assert!(!out.to_string().contains("Hidden"));
    s.confirm_lookup(s.revision, &|| false).unwrap();
    let bytes = s.document().unwrap().export().unwrap();
    let r = Book::xlsx(bytes).unwrap();
    assert_eq!(r.sheets[1].name, "Sheet & <Items>");
    assert_eq!(r.grid().source(1, 1), "");
    assert_eq!(r.grid().source(2, 1), "One");
    assert_eq!(r.grid().source(3, 1), "");
    assert_eq!(r.grid().source(4, 1), "=1+1");
    assert!(!r.grid().rows[4].cells[1].formula);
}

#[test]
fn cancellation_and_repeated_confirmation_cannot_apply_even_one_row() {
    use std::cell::Cell;
    let src = (0..2000)
        .map(|x| format!("\nP{x}\tValue-{x}"))
        .collect::<String>();
    let dst = (0..2000).map(|x| format!("\nP{x}\t")).collect::<String>();
    let mut s = setup(&format!("ID\tName{dst}"), &format!("ID\tName{src}"), "Data");
    let counter = Cell::new(0);
    let pending = s.turn(s.revision, "Fill Name from Data by ID", None, &|| {
        counter.set(counter.get() + 1);
        counter.get() > 20
    });
    assert_eq!(pending, Err("cancelled"));
    assert_eq!(s.confirm_lookup(s.revision, &|| false), Err("stale"));
    let page = s
        .turn(s.revision, "Fill Name from Data by ID", None, &|| false)
        .unwrap();
    assert_eq!(page["lookup"]["fill"], 2000);
    assert!(page.to_string().len() < 4096);
    assert_eq!(s.document().unwrap().changed(), 0);
    let revision = s.revision;
    s.turn(revision, "Fill Name from Data by ID", None, &|| false)
        .unwrap();
    assert_eq!(s.confirm_lookup(revision, &|| false), Err("stale"));
    assert!(!s.unsaved());
    s.confirm_lookup(s.revision, &|| false).unwrap();
    assert_eq!(s.document().unwrap().changed(), 2000);
    s.history(true).unwrap();
    assert_eq!(s.document().unwrap().changed(), 0);
}
