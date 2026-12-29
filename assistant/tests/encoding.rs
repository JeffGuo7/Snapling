use snapling_assistant::book::{Book, Input};
use std::fs;
#[test]
fn unicode_text_and_legacy_exports_are_explicit_and_lossless() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("data.csv");
    let tsv = "数量\t名称\r\n21\t器皿\r\n";
    for little in [true, false] {
        let raw = "\u{feff}"
            .encode_utf16()
            .chain(tsv.encode_utf16())
            .flat_map(|n| {
                if little {
                    n.to_le_bytes()
                } else {
                    n.to_be_bytes()
                }
            })
            .collect::<Vec<_>>();
        fs::write(&file, &raw).unwrap();
        assert_eq!(Book::open(&file).unwrap().grid().source(1, 1), "器皿");
        fs::write(&file, &raw[..raw.len() - 1]).unwrap();
        assert!(Book::open(&file).is_err());
    }
    for (i, (encoding, name)) in [
        (encoding_rs::GB18030, "商品价格"),
        (encoding_rs::SHIFT_JIS, "お茶"),
        (encoding_rs::EUC_KR, "가격"),
        (encoding_rs::WINDOWS_1252, "café"),
    ]
    .iter()
    .enumerate()
    {
        let text = format!("ID,Name\n0003,{name}");
        let (raw, _, error) = encoding.encode(&text);
        assert!(!error);
        fs::write(&file, raw).unwrap();
        let Input::Choose(table) = Book::begin(&file).unwrap() else {
            panic!("must ask before decoding")
        };
        let options = table.choices().unwrap();
        assert!(
            options
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v["id"] == i && v["preview"] == text)
        );
        let book = table.choose(i).unwrap();
        assert_eq!(book.grid().source(1, 1), *name);
        assert!(!book.can_replace());
        let back = Book::xlsx(book.export().unwrap()).unwrap();
        assert_eq!(back.grid().source(1, 0), "0003");
        assert_eq!(back.grid().source(1, 1), *name);
    }
}
