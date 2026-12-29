use snapling_assistant::{
    action::Plan,
    book::{Book, save_new},
    registry::Registry,
};
use std::fs;
fn example() -> Book {
    Book::text("货号\t单价\t数量\t运费\t备注\n001\t19.95\t2\t\t=1+2\n002\t8\t1\t9\t+tag\n003\t10\t3\t\t🎉 & <好>").unwrap()
}
fn edit(b: &mut Book) {
    let p=Plan::parse(r#"{"steps":[{"op":"fill","column":"运费","value":"6"},{"op":"calculate","column":"实付","expression":"单价*数量+运费"}]}"#).unwrap();
    let next = b
        .grid()
        .preview(&p, &Registry::default(), &|| false, &mut None)
        .unwrap();
    b.grid_mut().commit(next)
}
#[test]
fn preserves_code_like_text_and_leading_zeroes() {
    let mut b = example();
    let source = b.export().unwrap();
    b = Book::xlsx(source).unwrap();
    assert!(!b.grid().locked(1, 4));
    edit(&mut b);
    let bytes = b.export().unwrap();
    let after = Book::xlsx(bytes).unwrap();
    let grid = after.grid();
    assert_eq!(grid.source(1, 0), "001");
    assert_eq!(grid.source(1, 4), "=1+2");
    assert!(!grid.locked(1, 4));
    assert_eq!(grid.source(3, 4), "🎉 & <好>");
    assert_eq!(grid.source(1, 5), "45.9");
    assert_eq!(grid.source(2, 5), "17");
    assert_eq!(grid.source(3, 5), "36");
    assert!(grid.numeric(&grid.draft, 1, 5));
}
#[test]
fn replaces_selected_book_with_backup_and_detects_content_change() {
    let tmp = tempfile::tempdir().unwrap();
    let original = tmp.path().join("中文 表格 测试.xlsx");
    let initial = example().export().unwrap();
    save_new(&original, &initial).unwrap();
    let mut b = Book::open(&original).unwrap();
    edit(&mut b);
    assert_eq!(save_new(&original, &initial), Err("exists"));
    assert_eq!(fs::read(&original).unwrap(), initial);
    let already = tmp.path().join("中文 表格 测试.snapling-backup-1.xlsx");
    fs::write(&already, b"reserved").unwrap();
    let backup = b.replace_with_backup().unwrap();
    assert_ne!(already, backup);
    assert_eq!(fs::read(backup).unwrap(), initial);
    assert_eq!(fs::read(already).unwrap(), b"reserved");
    assert_eq!(Book::open(&original).unwrap().grid().source(1, 5), "45.9");
    assert_eq!(b.replace_with_backup(), Err("conflict"));
    fs::write(&original, b"external").unwrap();
    assert_eq!(b.replace_with_backup(), Err("conflict"));
    assert_eq!(fs::read(&original).unwrap(), b"external");
}
#[test]
fn lock_files_and_csv_never_replaced() {
    let tmp = tempfile::tempdir().unwrap();
    let csv = tmp.path().join("old.csv");
    fs::write(&csv, "a,b\n01,1\n").unwrap();
    assert_eq!(
        Book::open(&csv).unwrap().replace_with_backup(),
        Err("format")
    );
    let original = tmp.path().join("list.xlsx");
    let initial = example().export().unwrap();
    save_new(&original, &initial).unwrap();
    let mut b = Book::open(&original).unwrap();
    edit(&mut b);
    fs::write(tmp.path().join("~$list.xlsx"), b"owner").unwrap();
    assert_eq!(b.replace_with_backup(), Err("busyFile"));
    assert_eq!(fs::read(&original).unwrap(), initial);
}
#[test]
fn rejects_malformed_archives_and_empty_inputs() {
    assert!(Book::xlsx(b"invalid".to_vec()).is_err());
    assert!(Book::text("").is_err());
    assert!(Book::text("\n\r").is_err());
    assert!(Book::text(" \n").is_err());
}
#[test]
#[ignore = "needs a synthetic independent office fixture"]
fn office_roundtrip() {
    let dir = std::path::PathBuf::from(std::env::var_os("SNAPLING_FIXTURE").unwrap());
    let mut b = Book::open(&dir.join("orders.xlsx")).unwrap();
    assert_eq!(b.sheets.len(), 2);
    assert!(b.grid().locked(1, 5));
    assert!(b.grid().rows[3].hidden);
    edit(&mut b);
    save_new(&dir.join("result.xlsx"), &b.export().unwrap()).unwrap();
}
