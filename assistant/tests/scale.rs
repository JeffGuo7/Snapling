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
