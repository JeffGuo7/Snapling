use snapling_assistant::{book::Book, intent::DEMO, session::Session};
fn example() -> Session {
    let mut s = Session::default();
    s.load(Book::text(DEMO[0]).unwrap());
    s
}
fn ask(s: &mut Session, text: &str) -> serde_json::Value {
    s.turn(s.revision, text, None, &|| false)
        .unwrap_or_else(|err| panic!("{text}: {err}"))
}
fn value(s: &Session, r: usize, c: usize) -> &str {
    let g = s.document().unwrap().grid();
    g.text(&g.draft, r, c)
}
#[test]
fn correcting_a_fill_twice_preserves_existing_values_and_history() {
    let mut s = example();
    ask(&mut s, "清理首尾空格，再把空白运费填成8");
    ask(&mut s, "刚才填的改成6元");
    assert_eq!(value(&s, 1, 3), "6");
    assert_eq!(value(&s, 2, 3), "0");
    assert_eq!(value(&s, 6, 3), "8");
    assert_eq!(value(&s, 1, 0), "风铃茶杯");
    ask(&mut s, "改成七元");
    assert_eq!(value(&s, 1, 3), "7");
    assert_eq!(value(&s, 5, 3), "0");
    ask(&mut s, "撤销上一步");
    assert_eq!(value(&s, 1, 3), "6");
    ask(&mut s, "重做");
    assert_eq!(value(&s, 1, 3), "7");
    let rev = s.revision;
    assert_eq!(s.turn(rev - 1, "改成4", None, &|| false), Err("stale"));
    assert!(s.turn(rev, "改成随便多少", None, &|| false).is_err());
    assert_eq!(value(&s, 1, 3), "7");
    assert_eq!(s.revision, rev);
}
#[test]
fn references_are_explicit_and_cannot_cross_a_document_boundary() {
    let mut s = example();
    assert_eq!(
        s.turn(s.revision, "把这一格改成4", None, &|| false),
        Err("chooseCell")
    );
    s.turn(s.revision, "把这一格改成4", Some("C2"), &|| false)
        .unwrap();
    assert_eq!(value(&s, 1, 2), "4");
    assert_eq!(value(&s, 2, 2), "1");
    s.load(Book::text(DEMO[0]).unwrap());
    assert_eq!(s.turn(s.revision, "改成5", None, &|| false), Err("context"));
    assert_eq!(value(&s, 1, 2), "2");
    assert_eq!(
        s.turn(s.revision, "改成5", None, &|| true),
        Err("cancelled")
    );
}
#[test]
fn reviews_cover_every_changed_cell_even_off_the_first_page() {
    let mut s = example();
    ask(&mut s, "清理首尾空格，再把空白运费填成8");
    ask(&mut s, "计算实付");
    let v = ask(&mut s, "查看改动");
    assert_eq!(v["diff"]["count"], 14);
    assert_eq!(v["diff"]["lines"][1]["before"], "  风铃茶杯   ");
    let g = s.document().unwrap().grid();
    assert_eq!(g.review(usize::MAX)["lines"][1]["address"], "F8");
    assert_eq!(g.review(usize::MAX)["lines"][1]["index"], 6);
}
#[test]
fn local_questions_leave_the_workbook_unchanged() {
    let mut s = example();
    let rev = s.revision;
    let scan = ask(&mut s, "请帮我检查一下这张表。");
    assert_eq!(scan["report"]["items"][0]["spaces"], 3);
    assert_eq!(scan["report"]["items"][1]["blanks"], 3);
    let stats = ask(&mut s, "运费一共多少？");
    assert_eq!(stats["report"]["items"][0]["stats"]["sum"], "14");
    assert_eq!(stats["report"]["items"][0]["count"], 4);
    assert_eq!(stats["report"]["items"][0]["stats"]["average"], "3.5");
    assert!(!s.unsaved());
    assert_eq!(s.revision, rev);
}
#[test]
fn adjusting_thresholds_recalculates_linked_columns() {
    let mut s = example();
    ask(&mut s, "运费6元，满100包邮");
    ask(&mut s, "计算实付");
    ask(&mut s, "把包邮门槛改成150元");
    assert_eq!(value(&s, 2, 5), "134");
    ask(&mut s, "运费改成10元");
    assert_eq!(value(&s, 2, 5), "138");
    ask(&mut s, "满100包邮");
    assert_eq!(value(&s, 2, 5), "128");
}
