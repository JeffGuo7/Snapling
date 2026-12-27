use super::*;

#[test]
fn matches_codes_not_row_numbers() {
    let a=text("\u{feff}Quantity,Name,Part #\r\n0.1,\"Red, small\",0009\r\n20,Plain,x\r\n3,No,Removed\r\n0,Zero,X\r\n").unwrap();
    let b = text("货号\t数量\nx\t20.0\n0009\t0.3\nNew\t3\nX\t4").unwrap();
    assert_eq!(a.map.sku, Some(2));
    let r = compare(&a, &b).unwrap();
    assert_eq!(r.counts, [2, 1, 1, 0, 1]);
    assert_eq!(r.items[0].sku, "0009");
    assert_eq!(r.items[0].delta, "0.2");
    assert_eq!(r.items[0].rows(1), "3");
    assert_eq!(r.items[2].value(1), "—");
    assert_eq!(r.items[2].delta, "");
    assert_eq!(r.items[3].delta, "4");
    assert_eq!(r.select(None, "NEW"), [4]);
    assert_eq!(r.select(Some(Status::Same), "x"), [1]);
    assert_eq!(copy(&r, &r.select(None, "")).unwrap().lines().count(), 5);
}

#[test]
fn detects_different_localized_layouts_and_headerless_data() {
    for (id, qty) in [
        ("SKU", "On Hand"),
        ("货号", "库存"),
        ("品番", "在庫数"),
        ("상품 코드", "재고 수량"),
    ] {
        let b = text(&format!("December\n{qty};{id}\n10;Shirt 03")).unwrap();
        assert!(b.ready());
        assert_eq!(b.map.header, Some(1));
        assert_eq!(b.map.sku, Some(1));
        assert_eq!(b.count(), 1);
    }
    let plain = text("P001\t4\nP002\t3\n").unwrap();
    assert_eq!(plain.map.header, None);
    assert_eq!(plain.count(), 2);
    let mut unclear = text("SKU,Qty,Stock\nA,8,3").unwrap();
    assert!(!unclear.ready());
    unclear.map.qty = Some(2);
    assert!(unclear.ready());
    unclear.map.qty = unclear.map.sku;
    assert!(compare(&unclear, &plain).is_err());
    assert!(text("just a label").is_err());
    assert!(!text("SKU\tQty\n").unwrap().ready());
}

#[test]
fn anomalies_never_become_a_false_match_or_zero() {
    let a=text("SKU,Qty\nx,1\nx,1\n,5\ntrash,n/a\nneg,-0.1\nempty,\nprecise,0.0000001\nbig,1234567890123456\nA,2").unwrap();
    let b = text("SKU\t数量\nx\t2\n\t5\nA\t0\nneg\t2").unwrap();
    let r = compare(&a, &b).unwrap();
    assert_eq!(r.counts, [1, 0, 0, 8, 0]);
    let review = r.select(Some(Status::Review), "");
    assert!(review.iter().all(|&i| r.items[i].delta.is_empty()));
    let dups = r.select(None, "x");
    let lines = copy(&r, &dups).unwrap();
    assert_eq!(lines.lines().count(), 4);
    assert_eq!(
        lines
            .lines()
            .filter(|row| row.starts_with("x\t1\t\t"))
            .count(),
        2
    );
    assert!(lines.lines().any(|row| row.starts_with("x\t\t2\t")));
    assert_eq!(r.items.iter().find(|s| s.sku == "A").unwrap().delta, "-2");
}

#[test]
fn workbook_round_trip_and_clipboard_safety() {
    let a = text("SKU\tQty\n007\t3\n=2+2\t@cell\nA&B <4>\t0.1\n+ALPHA\t2").unwrap();
    let b = text("SKU\tQty\n007\t4\nA&B <4>\t0.2").unwrap();
    let r = compare(&a, &b).unwrap();
    let sel = r.select(None, "");
    let copy = copy(&r, &sel).unwrap();
    assert!(copy.contains("'=2+2\t'@cell"));
    assert!(copy.contains("'+ALPHA"));
    let bytes = export(&r, &sel).unwrap();
    let x = xlsx::read(&bytes).unwrap();
    let rows = &x.sheet().rows;
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[1].cells[0].text, "007");
    assert_eq!(rows[2].cells[0].text, "=2+2");
    assert!(!rows[2].cells[0].suspect);
    assert_eq!(rows[3].cells[0].text, "A&B <4>");
    assert_eq!(rows[3].cells[3].text, "0.1");
    assert!(xlsx::read(b"not a workbook").is_err());
    assert!(xlsx::read(&bytes[..bytes.len() / 2]).is_err());
    assert!(export(&r, &[999]).is_err());
}
#[test]
fn realistic_4225_rows_in_reverse_order() {
    let mut a = "Part #\tDescription\tBarcode\tSupersession\tManufacturer\tLocation\tQuantity\n"
        .to_string();
    let mut b = "SKU,Qty\n".to_string();
    for i in 0..4225 {
        a += &format!("P{i:05}\tname\tean\t\tvendor\tA\t{i}\n")
    }
    for i in (1..=4225).rev() {
        b += &format!("P{i:05},{}\n", i + usize::from(i % 10 == 0))
    }
    let r = compare(&text(&a).unwrap(), &text(&b).unwrap()).unwrap();
    assert_eq!(r.counts, [422, 1, 1, 0, 3802]);
    assert_eq!(r.select(None, "").len(), 424);
    assert!(
        r.items
            .iter()
            .filter(|i| i.status == Status::Changed)
            .all(|i| i.delta == "1")
    );
}
#[test]
fn bounds_and_numeric_precision() {
    for x in [
        "1e3", "1,000", "0,123", "123x", "++1", "2/1", "NaN", "∞", "1.2.3", "",
    ] {
        assert_eq!(quantity(x), None)
    }
    for x in ["0.000001", "1.05", "999999999999999.999999", "-0.04", "100"] {
        assert_eq!(decimal(quantity(x).unwrap()), x)
    }
    assert!(text(&"x\t".repeat(MAX_COLS + 1)).is_err());
    assert!(text("code\tqty\0junk").is_err());
    assert_eq!(letters(0), "A");
    assert_eq!(letters(26), "AA");
    assert_eq!(letters(127), "DX");
}

#[test]
fn csv_source_rows_ignore_embedded_breaks_and_preserve_blanks() {
    let a = text("Inventory\r\nPart #,Description,Quantity\r\n\r\n0007,\"Red,\tSmall\r\n\"\"3\"\"\",4\r\nQ2,\"Size; B\",2\r\n").unwrap();
    assert!(a.ready());
    assert_eq!(a.map.header, Some(1));
    let b = text("SKU\tQty\nQ2\t1\n0007\t2").unwrap();
    let r = compare(&a, &b).unwrap();
    assert_eq!(r.items[0].rows(0), "4");
    assert_eq!(r.items[1].rows(0), "5");
    assert_eq!(r.items[0].delta, "-2");
    assert!(text("SKU,Qty\nA,\"2\nB,3").is_err());
    assert!(text("SKU,Qty\nA,\"2\"oops\nB,3").is_err());
    assert!(text("SKU,Qty\nA,2\nB,").is_ok());
    assert!(text("SKU,Qty\rA,2\rB,3").is_ok());
}
