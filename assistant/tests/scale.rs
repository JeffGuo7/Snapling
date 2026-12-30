//! Synthetic load and transaction checks. No real workbook needed.
use snapling_assistant::{book::Book, session::Session};
use std::{cell::Cell, fmt::Write, time::Instant};

fn orders(rows: usize) -> String {
    let mut source = String::from("订单号,单价,数量,运费\n");
    for i in 1..=rows {
        writeln!(
            &mut source,
            "S-{i:05},12.50,{},{}",
            i % 7 + 1,
            if i % 5 == 0 { "" } else { "8" }
        )
        .unwrap()
    }
    source
}
#[test]
fn cancellation_after_the_first_step_rolls_back_the_entire_visible_turn() {
    let mut s = Session::default();
    s.load(Book::text(&orders(501)).unwrap());
    let rev = s.revision;
    let budget = Cell::new(0);
    let result = s.turn(
        rev,
        "把空白运费填成8，然后计算实付",
        None,
        &|| {
            budget.set(budget.get() + 1);
            budget.get() > 620
        },
    );
    assert_eq!(result, Err("cancelled"));
    assert!(budget.get() > 620);
    assert!(!s.unsaved());
    assert_eq!(s.revision, rev);
    assert_eq!(s.document().unwrap().changed(), 0);
    assert!(!s.document().unwrap().grid().can_undo());
}
#[test]
fn bounds_hold_for_large_history_and_page_requests() {
    let mut s = Session::default();
    s.load(Book::text(&orders(1300)).unwrap());
    for i in 1..=55 {
        s.turn(
            s.revision,
            &format!("第2行的数量改成{}", i + 2),
            None,
            &|| false,
        )
        .unwrap();
    }
    let g = s.document().unwrap().grid();
    let snap = g.snapshot(usize::MAX, false);
    assert_eq!(snap["start"], 1250);
    assert_eq!(snap["rows"].as_array().unwrap().len(), 50);
    for _ in 0..40 {
        s.history(true).unwrap()
    }
    assert_eq!(s.history(true), Err("history"));
    s.history(false).unwrap();
    s.turn(s.revision, "把空白运费填成8", None, &|| false)
        .unwrap();
    assert_eq!(s.history(false), Err("history"));
}

#[test]
#[ignore = "opt-in load measurement, use the release profile"]
fn synthetic_orders() {
    for n in [10_000, 50_000] {
        let csv = orders(n);
        let mut session = Session::default();
        let step = Instant::now();
        session.load(Book::text(&csv).unwrap());
        let open = step.elapsed().as_millis();
        let step = Instant::now();
        session
            .turn(
                session.revision,
                "把空白运费填成8，然后计算实付",
                None,
                &|| false,
            )
            .unwrap();
        let turn = step.elapsed().as_millis();
        let step = Instant::now();
        session
            .turn(
                session.revision,
                "把订单号为S-00001的数量改成5",
                None,
                &|| false,
            )
            .unwrap();
        let follow = step.elapsed().as_millis();
        let step = Instant::now();
        let json = session.snapshot().to_string();
        let snapshot = step.elapsed().as_micros();
        assert!(json.len() < 60_000);
        let step = Instant::now();
        let bytes = session.document().unwrap().export().unwrap();
        let export = step.elapsed().as_millis();
        let step = Instant::now();
        let read = Book::xlsx(bytes).unwrap();
        let reopen = step.elapsed().as_millis();
        assert_eq!(read.grid().source(1, 4), "70.5");
        assert_eq!(read.grid().source(n, 3), "8");
        assert_eq!(read.grid().rows.len(), n + 1);
        drop(read);
        let step = Instant::now();
        let linked = session.document().unwrap().export_linked().unwrap();
        let link_ms = step.elapsed().as_millis();
        let read = Book::xlsx(linked).unwrap();
        assert!(read.grid().locked(1, 4));
        assert_eq!(read.grid().source(1, 4), "70.5");
        assert_eq!(read.grid().rows.len(), n + 1);
        println!(
            "rows={n} open_ms={open} apply_ms={turn} follow_ms={follow} snapshot_us={snapshot} export_verify_ms={export} reopen_xlsx_ms={reopen} linked_verify_ms={link_ms} snapshot_bytes={}",
            json.len()
        );
    }
}

#[test]
#[ignore = "opt-in cross-sheet measurement in the release profile"]
fn synthetic_dispatch() {
    const ROWS: usize = 20_000;
    let mut a = String::from("SKU,Name,Price,Quantity");
    let mut b = String::from("Name,SKU,Price");
    for i in 0..ROWS {
        write!(&mut a, "\nP{i:05},,,2").unwrap();
        let j = ROWS - i - 1;
        write!(&mut b, "\nItem{j:05},P{j:05},39.9").unwrap();
    }
    let mut book = Book::text(&a).unwrap();
    let mut other = Book::text(&b).unwrap();
    other.grid_mut().name = "Catalog".into();
    book.sheets.extend(other.sheets);
    let original = book.export().unwrap();
    let mut s = Session::default();
    let tick = Instant::now();
    s.load(Book::xlsx(original).unwrap());
    let read = tick.elapsed().as_millis();
    let tick = Instant::now();
    let result = s
        .turn(
            s.revision,
            "Fill Name and Price from Catalog by SKU",
            None,
            &|| false,
        )
        .unwrap();
    let preview = tick.elapsed().as_millis();
    let bytes = result.to_string().len();
    assert!(bytes < 4096);
    assert_eq!(result["lookup"]["fill"], ROWS * 2);
    assert_eq!(result["lookup"]["deferred"], 0);
    assert!(!s.unsaved());
    let tick = Instant::now();
    s.confirm_lookup(s.revision, &|| false).unwrap();
    let confirm = tick.elapsed().as_micros();
    assert_eq!(s.document().unwrap().changed(), 2 * ROWS);
    let tick = Instant::now();
    let xlsx = s.document().unwrap().export().unwrap();
    let export = tick.elapsed().as_millis();
    let verified = Book::xlsx(xlsx).unwrap();
    assert_eq!(verified.grid().source(1, 1), "Item00000");
    assert_eq!(verified.grid().source(ROWS, 1), "Item19999");
    assert_eq!(verified.grid().source(ROWS / 2, 2), "39.9");
    assert_eq!(verified.sheets[1].source(1, 0), "Item19999");
    s.history(true).unwrap();
    assert!(!s.unsaved());
    eprintln!(
        "dispatch rows={ROWS} read_ms={read} preview_ms={preview} confirm_us={confirm} export_verify_ms={export} preview_bytes={bytes}"
    );
}

#[test]
#[ignore = "opt-in measurement for high cardinality product rankings"]
fn synthetic_ranking() {
    const N: usize = 50_000;
    let mut source = String::from("商品,单价,数量");
    for i in 1..=N {
        write!(&mut source, "\nP{i:05},0.01,{i}").unwrap();
    }
    let mut s = Session::default();
    s.load(Book::text(&source).unwrap());
    let start = Instant::now();
    s.turn(
        s.revision,
        "不含运费一共卖了多少钱，哪个商品销售额最高？",
        None,
        &|| false,
    )
    .unwrap();
    let query_ms = start.elapsed().as_millis();
    let a = s.snapshot();
    assert_eq!(a["insight"]["value"], "12500250");
    assert_eq!(a["insight"]["groups"], N);
    assert_eq!(a["insight"]["items"][0]["name"], "P50000");
    assert_eq!(a["insight"]["items"][0]["value"], "500");
    let bytes = a["insight"].to_string().len();
    assert!(bytes < 4096);
    let start = Instant::now();
    s.turn(s.revision, "这款卖了几件", Some("A50001"), &|| false)
        .unwrap();
    let detail_ms = start.elapsed().as_millis();
    let b = s.snapshot();
    assert_eq!(b["insight"]["value"], "50000");
    assert_eq!(b["insight"]["filtered"], N - 1);
    assert!(!s.unsaved());
    println!("groups={N} query_ms={query_ms} detail_ms={detail_ms} answer_bytes={bytes}");
}
