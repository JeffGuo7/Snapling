use serde_json::{Value, json};
use snapling_assistant::{
    action::{Plan, Step},
    book::Book,
    planner,
    session::Session,
};

fn session(data: &str) -> Session {
    let mut s = Session::default();
    s.load(Book::text(data).unwrap());
    s
}
fn demo(lang: usize) -> Session {
    let mut s = Session::default();
    s.language = lang;
    s.load(Book::sample(lang).unwrap());
    s
}
fn ask(s: &mut Session, text: &str) -> Value {
    let rev = s.revision;
    let reply = s.turn(rev, text, None, &|| false).unwrap();
    assert_eq!(reply["answered"], true, "{text}: {reply}");
    s.snapshot()["insight"].clone()
}
fn model(s: &mut Session, text: &str, body: Value) -> Value {
    let rev = s.revision;
    planner::respond(s, rev, text, &body.to_string(), &|| false).unwrap();
    s.snapshot()["insight"].clone()
}
fn query(s: &mut Session, spec: Value) -> Value {
    model(s, "check", json!({"query":spec}))
}
const BOSS: &str =
    "老板让我给个数，告诉我今天一共卖了多少钱，不算运费，再看看哪个商品的销售额最高。";

#[test]
fn visible_total_not_a_new_column_and_local_followups_keep_scope() {
    let mut s = demo(0);
    let a = ask(&mut s, BOSS);
    assert_eq!(a["value"], "600.3");
    assert_eq!(
        a["items"][0],
        json!({"name":"海盐香薰","value":"136","rows":1,"first":{"cell":"A6","index":4}})
    );
    assert_eq!(a["noDate"], true);
    assert_eq!(a["items"].as_array().unwrap().len(), 3);
    let units = ask(&mut s, "换成销量呢？");
    assert_eq!(units["noDate"], true);
    assert_eq!(units["items"][0]["name"], "小叶茶匙");
    assert_eq!(units["value"], "18");
    let least = ask(&mut s, "那最低呢");
    assert_eq!(least["items"][0]["value"], "1");
    let top = ask(&mut s, "只看前五名");
    assert_eq!(top["items"].as_array().unwrap().len(), 5);
    let filtered = ask(&mut s, "只看有运费的");
    assert_eq!(filtered["value"], "5");
    assert_eq!(filtered["filtered"], 2);
    assert_eq!(filtered["omitted"], 3);
    assert_eq!(ask(&mut s, "取消筛选")["value"], "18");
    assert!(!s.unsaved());
    assert_eq!(s.document().unwrap().grid().draft.width, 5);
    s.turn(s.revision, "清理首尾空格", None, &|| false).unwrap();
    assert!(s.snapshot()["insight"].is_null());
    assert!(s.follow_up("那最低呢", &|| false).is_none());
}
#[test]
fn all_four_locales_can_answer_and_switch_metrics_without_a_provider() {
    for (lang, (q, u)) in [
        ("不含运费一共卖了多少钱？", "按销量看"),
        ("What are total sales by product?", "By units"),
        ("商品別の売上合計は？", "販売数で"),
        ("상품별 총 매출은?", "판매량순"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut s = demo(lang);
        assert_eq!(ask(&mut s, q)["value"], "600.3");
        assert_eq!(ask(&mut s, u)["value"], "18");
        assert!(!s.unsaved());
    }
}
#[test]
fn stable_trimmed_grouping_checked_decimal_ties_and_first_evidence() {
    let mut s = session(
        "Item\tSale\n beta\t0.1\nalpha\t0.3\nbeta \t0.2\nn/a\tfree\n\t90\nalpha\t\nhidden\t190",
    );
    s.book.as_mut().unwrap().grid_mut().rows[7].hidden = true;
    let a = query(
        &mut s,
        json!({"expression":"[Sale]","groupBy":"Item","limit":1}),
    );
    assert_eq!(a["value"], "0.6");
    assert_eq!(a["omitted"], 3);
    assert_eq!(a["first"], json!({"index":3,"cell":"B5"}));
    assert_eq!(a["groups"], 2);
    assert_eq!(a["items"][0]["name"], "alpha");
    assert_eq!(a["tied"], true);
    let a = query(
        &mut s,
        json!({"expression":"[Sale]","groupBy":"Item","stat":"average","order":"asc"}),
    );
    assert_eq!(a["value"], "0.2");
    assert_eq!(a["items"][0]["value"], "0.15");
    assert_eq!(a["items"][0]["rows"], 2);
    assert!(!s.unsaved());
}
#[test]
fn conditions_and_count_are_explicit_and_dont_drop_whole_table_filters() {
    let mut s = demo(0);
    let a = query(
        &mut s,
        json!({"expression":"[单价]*[数量]","groupBy":"商品","filter":{"column":"数量","op":"ge","value":"2"}}),
    );
    assert_eq!(a["value"], "386.8");
    assert_eq!(a["filtered"], 2);
    let b = query(
        &mut s,
        json!({"stat":"count","filter":{"column":"运费","op":"blank"}}),
    );
    assert_eq!(b["value"], "3");
    let c = query(
        &mut s,
        json!({"stat":"count","filter":{"column":"订单号","op":"eq","value":"NOT-A-KEY"}}),
    );
    assert_eq!(c["value"], "0");
    assert!(c["items"].as_array().unwrap().is_empty());
}
#[test]
fn rejects_mixed_units_bogus_dates_and_ambiguous_columns() {
    for (data, cmd, spec, error) in [
        (
            "Price\n$10\n€10",
            "Total",
            json!({"expression":"[Price]"}),
            "units",
        ),
        (
            "Date\tPrice\n2023-01-01\t1",
            "today",
            json!({"expression":"[Price]"}),
            "exactDate",
        ),
        (
            "A\tA\n1\t2",
            "sum",
            json!({"expression":"[A]"}),
            "ambiguous",
        ),
        (
            "Price\nn/a\n",
            "sum",
            json!({"expression":"[Price]"}),
            "noValues",
        ),
        (
            "Qty\tPrice\n0\t1",
            "sum",
            json!({"expression":"[Price]/[Qty]"}),
            "zero",
        ),
    ] {
        let mut s = session(data);
        let rev = s.revision;
        let out = planner::respond(
            &mut s,
            rev,
            cmd,
            &json!({"query":spec}).to_string(),
            &|| false,
        );
        assert_eq!(out, Err(error), "{data}");
        assert!(!s.unsaved());
    }
}
#[test]
fn unknown_operations_mixed_modes_hidden_formula_rows_and_late_replies_fail_closed() {
    let mut s = demo(0);
    let rev = s.revision;
    for data in [
        json!({"query":{"expression":"[数量]"},"steps":[]}),
        json!({"query":{"stat":"count","order":"asc","format":"script"}}),
        json!({"query":{"expression":"=external()"}}),
        json!({"query":{"expression":"[数量]","limit":0}}),
        json!({"query":{"expression":"[数量]","limit":11}}),
        json!({"query":{"expression":"[数量]","stat":"count"}}),
        json!({"query":{"expression":"[数量]","filter":{"column":"@A","op":"shell"}}}),
        json!({"ask":"yes\nno"}),
        json!({"inspect":"shipping","run":true}),
        json!({"inspect":"script"}),
        json!({"steps":[{"op":"trim","path":"private"}]}),
    ] {
        assert!(
            planner::respond(&mut s, rev, "test", &data.to_string(), &|| false).is_err(),
            "{data}"
        );
    }
    let g = s.book.as_mut().unwrap().grid_mut();
    g.hidden_cols[0] = true;
    g.rows[2].cells[2].formula = true;
    let raw = r#"{"query":{"expression":"[数量]","groupBy":"@A"}}"#;
    assert_eq!(
        planner::respond(&mut s, rev, "question", raw, &|| false),
        Err("column")
    );
    let a = query(&mut s, json!({"expression":"[数量]"}));
    assert_eq!(a["omitted"], 1);
    assert_eq!(a["value"], "17");
    assert!(planner::decode(raw, &s).is_err());
    s.advance();
    assert_eq!(
        planner::respond(&mut s, rev, "test", raw, &|| false),
        Err("stale")
    );
    assert!(!s.unsaved());
}

#[test]
fn shipment_readiness_suggests_without_filling_anything_and_replies_only_touch_blanks() {
    let mut s = demo(0);
    let a = ask(
        &mut s,
        "帮我把这批订单整理到能发货，别瞎填，哪里需要我拍板就问我。",
    );
    assert_eq!(a["items"][0]["spaces"], 3);
    assert_eq!(a["items"][1]["blanks"], 3);
    assert_eq!(a["missingAddress"], true);
    assert!(!s.unsaved());
    let old = s.revision;
    let preview = ask(&mut s, "没填的运费按六块，顺便清理空格");
    assert_eq!(preview["type"], "proposal");
    assert_eq!(preview["count"], 6);
    assert!(!s.unsaved());
    let latest = s.revision;
    assert_eq!(s.apply_proposal(old, &|| false), Err("stale"));
    assert_eq!(s.apply_proposal(latest, &|| true), Err("cancelled"));
    s.apply_proposal(latest, &|| false).unwrap();
    let g = s.document().unwrap().grid();
    assert_eq!(g.text(&g.draft, 1, 0), "风铃茶杯");
    assert_eq!(g.text(&g.draft, 1, 3), "6");
    assert_eq!(g.text(&g.draft, 2, 3), "0");
    assert_eq!(g.text(&g.draft, 6, 3), "8");
    assert_eq!(s.apply_proposal(latest, &|| false), Err("stale"));
    s.history(true).unwrap();
    assert!(!s.unsaved());
}
#[test]
fn model_changes_wait_for_acceptance_even_after_clarification() {
    let mut s = demo(0);
    let a = model(
        &mut s,
        "每笔加运费",
        json!({"steps":[{"op":"calculate","column":"实付","expression":"[单价]*[数量]+[运费]"}]}),
    );
    assert!(a.is_null());
    assert_eq!(s.snapshot()["question"]["count"], 3);
    s.answer(s.revision, "八块", &|| false).unwrap();
    let info = &s.snapshot()["insight"];
    assert_eq!(info["type"], "proposal");
    assert_eq!(info["count"], 11);
    assert!(!s.unsaved());
    let rev = s.revision;
    s.dismiss_insight(rev).unwrap();
    assert_eq!(s.apply_proposal(rev, &|| false), Err("stale"));
    let b = model(
        &mut s,
        "算实际收款",
        json!({"steps":[{"op":"trim","column":"商品"},{"op":"fill","column":"运费","value":"6"},{"op":"calculate","column":"实付","expression":"[单价]*[数量]+[运费]"}]}),
    );
    assert_eq!(b["count"], 14);
    assert!(!s.unsaved());
    s.apply_proposal(s.revision, &|| false).unwrap();
    assert_eq!(
        query(&mut s, json!({"expression":"[实付]"}))["value"],
        "632.3"
    );
    s.perform(
        s.revision,
        &Plan::single(Step::Set {
            column: "数量".into(),
            row: 2,
            value: "3".into(),
        }),
        &|| false,
    )
    .unwrap();
    let g = s.document().unwrap().grid();
    assert_eq!(g.text(&g.draft, 1, 5), "125.7");
    assert!(s.snapshot()["insight"].is_null());
}
#[test]
fn changed_inputs_invalidate_a_pending_action_and_private_rows_never_reach_the_provider() {
    let mut s = demo(0);
    let a = model(&mut s, "trim", json!({"steps":[{"op":"trim"}]}));
    assert_eq!(a["items"][0]["first"]["after"], "风铃茶杯");
    let rev = s.revision;
    let packet = planner::payload(&s, "check").unwrap();
    for value in ["风铃茶杯", "SL-401", "proposal", "items", "600.3", "sheets"] {
        assert!(!packet.contains(value))
    }
    s.load(Book::sample(0).unwrap());
    assert_eq!(s.apply_proposal(rev, &|| false), Err("stale"));
    assert!(!s.unsaved());
}

#[test]
fn bare_and_corrected_shipping_amounts_do_not_touch_a_prior_zero() {
    let mut s = demo(0);
    let info = ask(&mut s, "发货前帮我检查订单，拿不准的先问我");
    assert_eq!(info["askFee"], true);
    let a = ask(&mut s, "六块");
    assert_eq!(a["steps"][0]["value"], "6");
    let first = s.revision;
    let b = ask(&mut s, "还是八块吧");
    assert_eq!(b["steps"][0]["value"], "8");
    assert_eq!(b["count"], 3);
    assert!(!s.unsaved());
    assert_eq!(s.apply_proposal(first, &|| false), Err("stale"));
    s.turn(s.revision, "应用到草稿", None, &|| false).unwrap();
    let g = s.document().unwrap().grid();
    assert_eq!(g.text(&g.draft, 1, 3), "8");
    assert_eq!(g.text(&g.draft, 2, 3), "0");
    assert_eq!(g.text(&g.draft, 3, 3), "6");
    assert!(s.follow_up("六块", &|| false).is_none());
}

#[test]
fn an_edits_only_response_can_never_satisfy_a_question_about_totals() {
    let mut s = demo(0);
    let rev = s.revision;
    let malicious = r#"{"steps":[{"op":"fill","column":"运费","value":"0"}]}"#;
    for request in [
        BOSS,
        "不改表，看看销售额",
        "按地区统计前十名",
        "最高的是谁？",
    ] {
        let raw = planner::payload(&s, request).unwrap();
        assert!(planner::contract(&raw).contains("READ-ONLY"));
        assert_eq!(
            planner::respond(&mut s, rev, request, malicious, &|| false),
            Err("queryEdit")
        );
        assert!(!s.proposal_pending());
        assert!(!s.unsaved());
    }
    assert!(
        s.question_or_task("只统计数量至少两件的商品，按销售额列前三", None, &|| false)
            .is_none()
    );
    assert!(
        s.question_or_task("发货前帮我检查订单", None, &|| false)
            .is_some()
    );
    assert!(s.question_or_task(BOSS, None, &|| false).is_some());
}

#[test]
fn an_unhandled_condition_never_becomes_an_unfiltered_answer() {
    let mut s = demo(0);
    for q in [
        "华东的销售额合计",
        "数量至少两件的商品销售额最高的是哪款",
        "三月份卖了多少钱",
        "不含退货的销售额有多少",
        "按门店统计销量最多的产品",
        "销售额超过一百元的产品排行",
        "茶杯卖了多少钱",
        "不存在的商品销量是多少",
    ] {
        assert!(s.question_or_task(q, None, &|| false).is_none(), "{q}");
    }
    assert!(s.snapshot()["insight"].is_null());
    let a = ask(&mut s, "风铃茶杯卖了多少钱？");
    assert_eq!(a["value"], "79.8");
    assert_eq!(a["filtered"], 6);
    assert_eq!(a["spec"]["filter"]["value"], "风铃茶杯");
    assert_eq!(ask(&mut s, "按销量看")["value"], "2");
    assert_eq!(ask(&mut s, "取消筛选")["value"], "18");
    assert_eq!(
        ask(&mut s, "不含运费，一共卖了多少钱？哪款商品销售额最高？")["value"],
        "600.3"
    );
    assert!(!s.unsaved());
    let mut s = session("门店\t销售额\n北\t20\n甲\t30\n北\t20\n乙\t-2\n丙\t20");
    let a = ask(&mut s, "按门店统计销售额，从低到高列出前两名");
    assert_eq!(a["groups"], 4);
    assert_eq!(a["items"][0]["value"], "-2");
    assert_eq!(a["items"][1]["value"], "20");
}

#[test]
fn a_pronoun_can_only_refer_to_a_visible_matching_ranked_product() {
    let mut s = demo(0);
    let a = ask(&mut s, BOSS);
    assert_eq!(a["productRanking"], true);
    let question = "这款卖了几件？";
    for focus in [None, Some("B6"), Some("A7x"), Some("A2")] {
        assert_eq!(
            s.turn(s.revision, question, focus, &|| false),
            Err("pickProduct")
        );
    }
    s.turn(s.revision, question, Some("A6"), &|| false).unwrap();
    let a = s.snapshot()["insight"].clone();
    assert_eq!(a["spec"]["filter"]["value"], "海盐香薰");
    assert_eq!(a["value"], "2");
    assert_eq!(a["noDate"], true);
    assert_eq!(ask(&mut s, "那最高呢")["value"], "2");
    assert_eq!(ask(&mut s, "它一共卖了多少钱")["value"], "136");
    ask(&mut s, "取消筛选");
    assert_eq!(ask(&mut s, "第一名卖了几件")["value"], "2");
    query(
        &mut s,
        json!({"expression":"[单价]*[数量]","groupBy":"商品","filter":{"column":"数量","op":"ge","value":"2"}}),
    );
    assert_eq!(
        s.turn(s.revision, question, Some("A6"), &|| false),
        Err("otherFilter")
    );
    assert!(!s.unsaved());
    let mut s = session("商品\t数量\t单价\n甲\t2\t42\n乙\t4\t21");
    ask(&mut s, "销售额最高的是哪个商品");
    assert_eq!(
        s.turn(s.revision, "第一名卖了几件", None, &|| false),
        Err("pickProduct")
    );
}
