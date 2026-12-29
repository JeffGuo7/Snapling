use snapling_assistant::{
    action::Plan,
    grid::Grid,
    registry::{Contribution, Registry},
};
fn demo() -> Grid {
    Grid::new(
        snapling::inventory::read_delimited(
            "商品\t单价\t数量\t运费\n  A   \t1.25\t2\t\nB\t8.2\t3\t5\nA\t21\t5\t4",
        )
        .unwrap(),
    )
}
fn run(g: &mut Grid, s: &str) -> Result<(), &'static str> {
    let p = Plan::parse(&format!(r#"{{"steps":[{s}]}}"#))?;
    let d = g.preview(&p, &Registry::default(), &|| false, &mut None)?;
    g.commit(d);
    Ok(())
}
#[test]
fn full_task_with_handoff_and_undo() {
    let mut g = demo();
    run(
        &mut g,
        r#"{"op":"trim","column":"商品"},{"op":"fill","column":"运费","value":"8"}"#,
    )
    .unwrap();
    assert_eq!(g.draft.changes.len(), 2);
    run(
        &mut g,
        r#"{"op":"calculate","column":"实付","expression":"单价*数量+运费"}"#,
    )
    .unwrap();
    assert_eq!(g.text(&g.draft, 1, 4), "10.5");
    run(&mut g,r#"{"op":"shipping","column":"运费","expression":"单价*数量","base":"6","threshold":"100"}"#).unwrap();
    assert_eq!(g.text(&g.draft, 1, 4), "8.5");
    assert_eq!(g.text(&g.draft, 3, 4), "105");
    run(
        &mut g,
        r#"{"op":"set","column":"@C","row":2,"value":"100"}"#,
    )
    .unwrap();
    assert_eq!(g.text(&g.draft, 1, 4), "125");
    assert_eq!(g.text(&g.draft, 1, 3), "0");
    g.undo().unwrap();
    assert_eq!(g.text(&g.draft, 1, 4), "8.5");
    g.redo().unwrap();
    assert_eq!(g.text(&g.draft, 1, 4), "125");
    run(
        &mut g,
        r#"{"op":"duplicates","column":"核对","source":"商品","label":"重复"}"#,
    )
    .unwrap();
    assert_eq!(g.text(&g.draft, 1, 5), "重复");
    assert_eq!(g.text(&g.draft, 2, 5), "");
    assert_eq!(g.text(&g.draft, 3, 5), "重复");
    assert_eq!(
        run(
            &mut g,
            r#"{"op":"calculate","column":"单价","expression":"实付*2"}"#
        ),
        Err("cycle")
    );
    assert_eq!(g.text(&g.draft, 1, 4), "125");
    assert_eq!(
        run(
            &mut g,
            r#"{"op":"set","column":"实付","row":2,"value":"0"}"#
        ),
        Err("computed")
    );
}
#[test]
fn one_invalid_step_cancels_the_entire_batch_and_reports_location() {
    let g = demo();
    let p = Plan::parse(
        r#"{"steps":[{"op":"trim"},{"op":"calculate","column":"金额","expression":"单价+运费"}]}"#,
    )
    .unwrap();
    let mut at = None;
    assert_eq!(
        g.preview(&p, &Registry::default(), &|| false, &mut at)
            .unwrap_err(),
        "missingValue"
    );
    assert_eq!(at.as_deref(), Some("D2"));
    assert!(!g.dirty() && !g.can_undo());
    assert_eq!(
        g.preview(&p, &Registry::default(), &|| true, &mut at)
            .unwrap_err(),
        "cancelled"
    );
}
#[test]
fn restricted_file_and_controls_are_never_modified() {
    let mut g = demo();
    g.rows[1].hidden = true;
    g.rows[2].cells[1].suspect = true;
    assert_eq!(
        run(
            &mut g,
            r#"{"op":"set","column":"商品","row":2,"value":"unsafe"}"#
        ),
        Err("row")
    );
    assert_eq!(
        run(&mut g, r#"{"op":"assign","column":"单价","value":"0"}"#),
        Err("locked")
    );
    assert_eq!(
        run(
            &mut g,
            r#"{"op":"assign","column":"商品","value":"\u202enote"}"#
        ),
        Err("invalid")
    );
    assert_eq!(run(&mut g, r#"{"op":"trim","path":"bad"}"#), Err("invalid"));
    assert_eq!(run(&mut g, r#"{"op":"save"}"#), Err("invalid"));
    assert!(!g.dirty());
}
#[test]
fn repeated_headers_need_an_explicit_column_address() {
    let mut g = Grid::new(snapling::inventory::read_delimited("A,A\n1,2\n").unwrap());
    assert_eq!(
        run(&mut g, r#"{"op":"assign","column":"A","value":"3"}"#),
        Err("ambiguous")
    );
    run(&mut g, r#"{"op":"assign","column":"@B","value":"3"}"#).unwrap();
    assert_eq!(g.text(&g.draft, 1, 0), "1");
    assert_eq!(g.text(&g.draft, 1, 1), "3");
}
#[test]
fn skill_metadata_is_not_an_execution_channel() {
    let s = "---\nname: clean-price\ndescription: 清理商品并且补上运费\n---\n\n```snapling-actions\n{\"steps\":[{\"op\":\"trim\"}]}\n```";
    let mut r = Registry::default();
    r.add(Contribution::decode(s).unwrap()).unwrap();
    let p = r.command("清理商品并且补上运费", 0).unwrap();
    let g = demo();
    let d = g.preview(&p, &r, &|| false, &mut None).unwrap();
    assert_eq!(d.changes.len(), 1);
    assert!(Contribution::decode(&s.replace("trim", "script")).is_err());
}

#[test]
fn header_inspection_is_local_bounded_and_omits_hidden_values() {
    let mut b = snapling_assistant::book::Book::text(
        "地区\t隐藏列\t数量\n南京\t不应出现\t3\n华北\t不可见\t6",
    )
    .unwrap();
    let g = b.grid_mut();
    g.hidden_cols[1] = true;
    g.rows[2].hidden = true;
    let options = g.header_choices();
    assert_eq!(options.len(), 2);
    let text = serde_json::to_string(&options).unwrap();
    assert!(!text.contains("隐藏列") && !text.contains("不应出现") && !text.contains("华北"));
    assert_eq!(options[1]["fields"][1]["key"], "C");
    assert_eq!(options[1]["fields"][1]["text"], "3");
    assert!(g.snapshot(0, false).get("headers").is_none());
    assert!(g.set_header(3).is_err());
    assert!(!g.dirty());
}
