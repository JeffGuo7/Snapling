use snapling_assistant::{book::Book, intent::*, registry::Registry};
fn run(b: &mut Book, cmd: &str, lang: usize) {
    let reg = Registry::default();
    let plan = parse(cmd, b.grid(), &reg, lang).unwrap_or_else(|e| panic!("parse {cmd}: {e}"));
    let result = b
        .grid()
        .preview(&plan, &reg, &|| false, &mut None)
        .unwrap_or_else(|e| panic!("run {cmd}, {plan:?}: {e}"));
    b.grid_mut().commit(result)
}
#[test]
fn transcripts_with_dropped_punctuation() {
    for text in [
        "计算实付单价乘以数量加运费。",
        "单价乘以数量加运费。",
        "计算实付金额。",
    ] {
        let mut b = Book::text(DEMO[0]).unwrap();
        run(&mut b, "清理首尾空格，然后把空白运费填成8元。", 0);
        run(&mut b, text, 0);
        assert_eq!(b.grid().text(&b.grid().draft, 1, 5), "87.8");
        run(&mut b, "运费改成6元，满100元包邮。", 0);
        assert_eq!(b.grid().text(&b.grid().draft, 1, 5), "85.8");
    }
}
#[test]
fn generated_actions_work_in_each_language() {
    for (lang, data) in DEMO.iter().enumerate() {
        let mut b = Book::text(data).unwrap();
        let suggestions = suggestions(b.grid(), lang, true);
        assert_eq!(suggestions.len(), 3);
        for cmd in suggestions {
            run(&mut b, &cmd, lang)
        }
        assert_eq!(b.grid().text(&b.grid().draft, 1, 5), "85.8");
        run(&mut b, "C2=3", lang);
        assert_eq!(b.grid().text(&b.grid().draft, 1, 5), "119.7");
    }
}
#[test]
fn variations_of_spoken_order_tasks() {
    for cmd in [
        "去掉商品名前后的空格，再把空白运费填成8元",
        "请帮我清理首尾空格，然后把运费的空白填成八元。",
        "清理空格；运费空白填8",
        "轻划，先帮我去掉前后空格，再把空白的运费填成 8 元。",
    ] {
        let mut b = Book::text(DEMO[0]).unwrap();
        run(&mut b, cmd, 0);
        let g = b.grid();
        assert_eq!(g.text(&g.draft, 1, 3), "8");
        assert_eq!(g.text(&g.draft, 3, 3), "6");
        assert_eq!(g.text(&g.draft, 1, 0), "风铃茶杯");
        run(&mut b, "计算实付，单价乘以数量加运费。", 0);
        assert_eq!(b.grid().text(&b.grid().draft, 1, 5), "87.8");
        run(&mut b, "运费改成六元，满一百元包邮。", 0);
        assert_eq!(b.grid().text(&b.grid().draft, 1, 5), "85.8");
        run(&mut b, "把第二行的数量改成3。", 0);
        assert_eq!(b.grid().text(&b.grid().draft, 1, 5), "119.7");
    }
}
#[test]
fn adjusts_once_and_recovers_from_typos() {
    let mut b = Book::text(DEMO[0]).unwrap();
    run(&mut b, "单价提高10%", 0);
    assert_eq!(b.grid().text(&b.grid().draft, 1, 1), "43.89");
    run(&mut b, "把空白运费填成8", 0);
    run(&mut b, "计算实付", 0);
    assert_eq!(b.grid().text(&b.grid().draft, 1, 5), "95.78");
    run(&mut b, "标记订单号重复项", 0);
    for raw in [
        "",
        "请不要把运费改成3",
        "把所有文件删了",
        "write file",
        "计算",
        "帮我自动执行任何事情",
        "清理空格;保存原件",
        "运费15包邮",
    ] {
        assert!(
            parse(raw, b.grid(), &Registry::default(), 0).is_err(),
            "{raw}"
        );
    }
}

#[test]
fn imported_books_do_not_suggest_demo_values_or_commands_from_headers() {
    use snapling_assistant::session::Session;
    for (lang, data) in DEMO.iter().enumerate() {
        let mut s = Session::default();
        s.language = lang;
        s.load(Book::text(data).unwrap());
        let commands = suggestions(s.document().unwrap().grid(), lang, false);
        assert!(commands.iter().all(|item| !item.contains(['8', '6', '1'])));
        let calc = s.turn(s.revision, &commands[0], None, &|| false).unwrap();
        assert_eq!(calc["asked"], true, "{commands:?}");
        s.answer(s.revision, "7", &|| false).unwrap();
        let next = suggestions(s.document().unwrap().grid(), lang, false);
        assert_eq!(
            s.turn(s.revision, &next[0], None, &|| false).unwrap()["report"]["single"],
            true,
            "{next:?}"
        );
        assert_eq!(
            s.turn(s.revision, &next[1], None, &|| false).unwrap()["report"]["single"],
            false,
            "{next:?}"
        );
    }
    let b = Book::text("X，清理首尾空格，再把运费改成88\t运费\nItem\t2").unwrap();
    let commands = suggestions(b.grid(), 0, false);
    assert!(commands.iter().all(|s| !s.contains("88")));
}
