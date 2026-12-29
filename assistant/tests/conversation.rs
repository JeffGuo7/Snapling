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

#[test]
fn targeted_edits_and_followups_change_one_matching_row() {
    let mut s = example();
    ask(&mut s, "把订单号为 SL-401 的数量改成三件");
    assert_eq!(value(&s, 1, 2), "3");
    assert_eq!(value(&s, 2, 2), "1");
    ask(&mut s, "改成5");
    assert_eq!(value(&s, 1, 2), "5");
    ask(&mut s, "运费改为每件3元");
    assert_eq!(value(&s, 1, 3), "15");
    ask(&mut s, "第2行数量改为2");
    assert_eq!(value(&s, 1, 3), "6");
    ask(&mut s, "新增一列状态，统一填成待处理");
    assert_eq!(value(&s, 2, 5), "待处理");
    ask(&mut s, "将订单号是SL-402的状态改为已发货");
    assert_eq!(value(&s, 2, 5), "已发货");
    assert_eq!(value(&s, 1, 5), "待处理");
    let rev = s.revision;
    for (name, expected) in [
        ("把状态是待处理的数量改为5", "multipleMatches"),
        ("把订单号为sl-402的状态改成已退款", "noMatch"),
        ("新增一列状态，填成已退款", "existing"),
        ("去掉空格，然后把错字改成5", "column"),
    ] {
        assert_eq!(
            s.turn(s.revision, name, None, &|| false),
            Err(expected),
            "{name}"
        );
        assert_eq!(s.revision, rev);
    }
    assert_eq!(value(&s, 1, 0), "  风铃茶杯   ");
}
#[test]
fn multiple_languages_address_exact_rows() {
    for (l, cmd) in [
        "把订单号为SL-401的数量改成3",
        "Where Order = SL-401, set Qty to 3",
        "注文番号がSL-401の行の数量を3に変更",
        "주문번호가 SL-401인 행의 수량을 3으로 변경",
    ]
    .iter()
    .enumerate()
    {
        let mut s = Session::default();
        s.language = l;
        s.load(Book::text(DEMO[l]).unwrap());
        ask(&mut s, cmd);
        assert_eq!(value(&s, 1, 2), "3");
        assert_eq!(value(&s, 2, 2), "1")
    }
}
#[test]
fn speech_corrections_and_literal_text_do_not_invent_data() {
    let mut s = example();
    for raw in [
        "别把运费改成8",
        "把空白运费填成abc",
        "把运费设置为一百二元",
        "满100包邮，不足200收8元",
        "把空白单加填为3",
        "数量改为每件",
        "一列没找到的列改为8",
        "把单价改成十十",
        "C2=3, D2=4",
        "把数量改成2然后随便处理",
    ] {
        assert!(s.turn(s.revision, raw, None, &|| false).is_err(), "{raw}");
        assert!(!s.unsaved());
    }
    ask(&mut s, "把第2行商品改成礼盒 A 二元");
    assert_eq!(value(&s, 1, 0), "礼盒 A 二元");
    ask(&mut s, "把第2行订单号改成0012");
    assert_eq!(value(&s, 1, 4), "0012");
    ask(&mut s, "运费6元满100包邮");
    ask(&mut s, "改成满一百五十元包邮");
    assert_eq!(value(&s, 2, 3), "6");
    ask(&mut s, "把单价打八五折");
    assert_eq!(value(&s, 1, 1), "33.92");
}

#[test]
fn a_dropped_space_or_read_aloud_number_should_not_change_a_column_name() {
    let mut s = Session::default();
    s.language = 1;
    s.load(Book::text(DEMO[1]).unwrap());
    assert!(ask(&mut s, "Please check this table.")["report"].is_object());
    ask(&mut s, "Trim spaces, then fill blank shipping with eight.");
    assert_eq!(value(&s, 1, 0), "Glass cup");
    ask(&mut s, "Calculate total.");
    assert_eq!(value(&s, 1, 5), "87.8");
    ask(&mut s, "Shipping 6, free from 100.");
    assert_eq!(value(&s, 1, 5), "85.8");
    s.turn(s.revision, "Set this cell to three.", Some("C2"), &|| false)
        .unwrap();
    assert_eq!(value(&s, 1, 5), "119.7");
    assert!(ask(&mut s, "Show changes.")["diff"].is_object());
    ask(&mut s, "Undo.");
    assert_eq!(value(&s, 1, 5), "85.8");
    assert!(
        ask(&mut s, "Sum total.")["report"]["single"]
            .as_bool()
            .unwrap()
    );
    ask(&mut s, "Shipping 8, free from 100.");
    ask(&mut s, "Change that to6.");
    assert_eq!(value(&s, 1, 3), "6");
    ask(&mut s, "Mark duplicates in order.");
}
#[test]
fn korean_and_japanese_workflow_uses_the_same_data_rules() {
    for (lang, delivery, calc, edit, after) in [
        (
            2,
            "送料を6円にして、100円以上で無料。",
            "支払額",
            "このセルを3に変更",
            "さっきの値を4に変更",
        ),
        (
            3,
            "배송비는 6원, 100원 이상 무료 배송.",
            "결제액",
            "이 셀을 3으로 변경",
            "방금 값을 4로 변경",
        ),
    ] {
        let mut s = Session::default();
        s.language = lang;
        s.load(Book::text(DEMO[lang]).unwrap());
        ask(&mut s, delivery);
        ask(&mut s, calc);
        assert_eq!(value(&s, 1, 5), "85.8");
        s.turn(s.revision, edit, Some("C2"), &|| false).unwrap();
        assert_eq!(value(&s, 1, 5), "119.7");
        ask(&mut s, after);
        assert_eq!(value(&s, 1, 5), "159.6");
    }
}

#[test]
fn missing_numbers_prompt_then_resume_and_undo_as_one() {
    let mut s = example();
    let cmd = "清理首尾空格，然后计算实付";
    assert_eq!(ask(&mut s, cmd)["asked"], true);
    let q = &s.snapshot()["question"];
    assert_eq!(q["count"], 3);
    assert_eq!(q["column"], "运费");
    assert_eq!(q["address"], "D2");
    assert_eq!(value(&s, 1, 0), "  风铃茶杯   ");
    assert!(!s.unsaved());
    let rev = s.revision;
    for bad in [
        "不确定",
        "8 或 9",
        "按原运费",
        "八元然后清空",
        "三点",
        "加三块",
        "6.5.5",
        "=1+2",
    ] {
        assert_eq!(s.answer(rev, bad, &|| false), Err("replyNumber"), "{bad}");
        assert_eq!(s.revision, rev)
    }
    assert_eq!(s.answer(rev, "8", &|| true), Err("cancelled"));
    assert_eq!(
        s.answer(rev, "空白的统一按八块钱算。", &|| false).unwrap()["applied"],
        true
    );
    assert!(s.snapshot()["question"].is_null());
    assert_eq!(value(&s, 1, 3), "8");
    assert_eq!(value(&s, 2, 3), "0");
    assert_eq!(value(&s, 3, 3), "6");
    assert_eq!(value(&s, 1, 5), "87.8");
    assert_eq!(value(&s, 1, 0), "风铃茶杯");
    ask(&mut s, "撤销");
    assert!(!s.unsaved());
    assert!(s.history(true).is_err());
}
#[test]
fn questions_do_not_leak_between_documents_or_revisions() {
    let mut s = Session::default();
    s.language = 1;
    s.load(Book::text("Price,Qty,Shipping\n,2,\n40,3,1").unwrap());
    let cmd = "Total = Price * Qty + Shipping";
    ask(&mut s, cmd);
    let rev = s.revision;
    assert_eq!(s.snapshot()["question"]["column"], "Price");
    assert_eq!(
        s.answer(rev, "Use twenty-five.", &|| false).unwrap()["asked"],
        true
    );
    assert_eq!(s.snapshot()["question"]["column"], "Shipping");
    assert_eq!(s.answer(rev, "4", &|| false), Err("stale"));
    assert!(!s.unsaved());
    let last = s.revision;
    assert_eq!(s.answer(last, "cancel", &|| false).unwrap()["restore"], cmd);
    assert!(s.snapshot()["question"].is_null());
    assert!(!s.unsaved());
    ask(&mut s, cmd);
    s.answer(s.revision, "25", &|| false).unwrap();
    s.answer(s.revision, "fill with six", &|| false).unwrap();
    assert_eq!(value(&s, 1, 3), "56");
    assert_eq!(value(&s, 2, 3), "121");
    s.history(true).unwrap();
    assert!(!s.unsaved());
    ask(&mut s, cmd);
    s.load(Book::text(DEMO[1]).unwrap());
    assert_eq!(s.answer(s.revision, "8", &|| false), Err("stale"));
    assert!(!s.unsaved())
}

#[test]
fn copy_is_a_local_request_for_a_picker_not_a_plan_or_file_instruction() {
    use snapling_assistant::conversation::{Shortcut, shortcut};
    let mut s = example();
    for phrase in [
        "另存一份",
        "保存副本。",
        "Save a copy.",
        "コピーを保存",
        "사본 저장",
    ] {
        assert_eq!(shortcut(phrase), Some(Shortcut::Copy), "{phrase}");
        assert!(s.turn(s.revision, phrase, None, &|| false).is_err());
    }
    for phrase in [
        "另存含公式副本",
        "Save a copy with formulas",
        "数式付きで保存",
        "수식 포함 저장",
    ] {
        assert_eq!(shortcut(phrase), Some(Shortcut::FormulaCopy));
        assert!(s.turn(s.revision, phrase, None, &|| false).is_err());
    }
    for phrase in [
        "不要保存",
        "保存并覆盖",
        "保存为 C:\\Users\\test.xlsx",
        "save copy to example.xlsx",
        "don't save",
        "保存しないで",
        "저장하지 마",
    ] {
        assert_eq!(shortcut(phrase), None, "{phrase}");
    }
    assert!(!s.unsaved());
}
