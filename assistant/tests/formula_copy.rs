use snapling_assistant::{book::Book, intent::DEMO, session::Session};
use std::io::{Cursor, Read};
fn xml(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = String::new();
    zip.by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut out)
        .unwrap();
    out
}

fn apply(s: &mut Session, text: &str) {
    let result = s.turn(s.revision, text, None, &|| false).unwrap();
    assert!(result["applied"] == true, "{text} {result}");
}

#[test]
fn optional_links_include_cells_whose_cached_number_was_already_correct() {
    let raw = Book::text(DEMO[0]).unwrap().export().unwrap();
    for b in [Book::text(DEMO[0]).unwrap(), Book::xlsx(raw).unwrap()] {
        let mut s = Session::default();
        s.load(b);
        apply(&mut s, "运费改成6元，满100元包邮");
        apply(&mut s, "计算实付");
        let b = s.document().unwrap();
        assert_eq!(b.formula_columns(), 2);
        let vals = b.export().unwrap();
        let linked = b.export_linked().unwrap();
        assert!(!xml(&vals).contains("<f>"));
        assert!(!xml(&b.export().unwrap()).contains("<f>"));
        let sheet = xml(&linked);
        assert_eq!(sheet.matches("<f>").count(), 14);
        assert!(
            sheet.contains(r#"<f>IF(COUNT(B2,C2,D2)=3,ROUND(((B2*C2)+D2),2),"")</f><v>85.8</v>"#),
            "{sheet}"
        );
        assert!(
            sheet.contains(
                r#"<f>IF(COUNT(B3,C3)=2,ROUND(IF((B3*C3)&gt;=100,0,6),2),"")</f><v>0</v>"#
            )
        );
        let loaded = Book::xlsx(linked).unwrap();
        assert_eq!(loaded.grid().source(1, 5), "85.8");
        assert!(loaded.grid().locked(1, 5));
        assert!(loaded.grid().locked(2, 3));
        assert!(!loaded.grid().locked(1, 2));
        assert!(s.unsaved());
    }
}

#[test]
fn names_and_data_never_become_executable_formula_tokens() {
    let mut s = Session::default();
    s.load(Book::text("NOW()\t备注\n10\t=1+2\n5\t+123").unwrap());
    apply(&mut s, "实付 = [NOW()] * (100% - 10%)");
    let data = s.document().unwrap().export_linked().unwrap();
    let text = xml(&data);
    assert!(text.contains("<f>IF(COUNT(A2)=1,ROUND((A2*((100/100)-(10/100))),2)"));
    let after = Book::xlsx(data).unwrap();
    assert_eq!(after.grid().source(1, 2), "9");
    assert!(after.grid().locked(1, 2));
    assert_eq!(after.grid().source(1, 1), "=1+2");
    assert!(!after.grid().locked(1, 1));
}

#[test]
fn ineligible_copies_do_not_rewrite_inputs_or_leave_stale_links() {
    let mut s = Session::default();
    s.load(Book::text("单价\t数量\n¥19.95\t2").unwrap());
    apply(&mut s, "实付 = 单价 * 数量");
    let b = s.document().unwrap();
    assert_eq!(b.export_linked(), Err("formulaInput"));
    assert!(!xml(&b.export().unwrap()).contains("<f>"));
    s.load(Book::text(DEMO[0]).unwrap());
    apply(&mut s, "金额 = 单价 * 数量");
    s.registry
        .add(
            snapling_assistant::registry::Contribution::decode(include_str!(
                "../examples/bulk-price.snapling-action"
            ))
            .unwrap(),
        )
        .unwrap();
    apply(&mut s, "运行满三件打九折");
    assert_eq!(s.document().unwrap().formula_columns(), 0);
    assert_eq!(s.document().unwrap().export_linked(), Err("formulaInput"));
    s.history(true).unwrap();
    assert_eq!(s.document().unwrap().formula_columns(), 1);
    assert!(s.document().unwrap().export_linked().is_ok());
}
