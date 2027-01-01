use snapling::plugins::{Kind, Plugin};
use snapling_assistant::inspect::{Reply, Report, Request, serve};
use std::{
    io::Write,
    process::{Command, Stdio},
};

const MANIFEST: &[u8] = include_bytes!("../../examples/inspections/order-check.snapling");
const SAMPLE: &[u8] = include_bytes!("../../examples/inspections/orders.csv");

fn request(index: usize) -> Request {
    let Kind::Actions(ops) = Plugin::parse(MANIFEST).unwrap().kind else {
        panic!()
    };
    Request::new(41, &ops[index].table().unwrap(), false)
}
fn stream(req: &Request, data: &[u8]) -> Vec<u8> {
    let mut packet = serde_json::to_vec(req).unwrap();
    packet.push(b'\n');
    packet.extend(data);
    packet
}
fn run(index: usize, data: &[u8]) -> Result<Report, &'static str> {
    let req = request(index);
    let mut buf = vec![];
    serve(&stream(&req, data)[..], &mut buf)?;
    req.accept(serde_json::from_slice(&buf).unwrap())
}

#[test]
fn compare_order_and_item_rules_in_actual_worker() {
    for (index, rows) in [(0, vec![2, 3, 5]), (1, vec![2, 5]), (2, vec![6, 7])] {
        let req = request(index);
        let mut worker = Command::new(env!("CARGO_BIN_EXE_snapling-assistant"))
            .arg("--inspect-rows-v1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        worker
            .stdin
            .take()
            .unwrap()
            .write_all(&stream(&req, SAMPLE))
            .unwrap();
        let response = worker.wait_with_output().unwrap();
        assert!(response.status.success());
        let json = String::from_utf8(response.stdout).unwrap();
        assert!(!json.contains("001") && !json.contains("XYZ"));
        let report = req.accept(serde_json::from_str(&json).unwrap()).unwrap();
        assert_eq!(report.rows, rows);
        assert_eq!(report.scanned + report.skipped, 7);
        assert_eq!(report.groups, usize::from(index != 2));
    }
}
#[test]
fn exact_identifiers_and_complete_groups() {
    let report = run(
        0,
        "订单号,数量\n01,1\n1,1\n0,0\n01,2\n0,3\n01,3\n,9\n".as_bytes(),
    )
    .unwrap();
    assert_eq!(report.rows, [2, 4, 5, 6, 7]);
    assert_eq!((report.groups, report.skipped), (2, 1));
    assert_eq!(
        run(2, "订单号\t商品编码\n123\t0\n456\t \n789\n".as_bytes())
            .unwrap()
            .rows,
        [3, 4]
    );
}
#[test]
fn same_rows_from_tsv_and_xlsx() {
    let tsv = "订单号\t商品编码\n01\tA\n1\tA\n01\tA\n01\tB";
    let expected = run(1, tsv.as_bytes()).unwrap();
    assert_eq!(expected.rows, [2, 4]);
    let workbook = snapling_assistant::book::Book::text(tsv)
        .unwrap()
        .export()
        .unwrap();
    let Kind::Actions(ops) = Plugin::parse(MANIFEST).unwrap().kind else {
        panic!()
    };
    let req = Request::new(77, &ops[1].table().unwrap(), true);
    let mut out = vec![];
    serve(&stream(&req, &workbook)[..], &mut out).unwrap();
    let report = req.accept(serde_json::from_slice(&out).unwrap()).unwrap();
    assert_eq!(report.rows, expected.rows);
    assert_eq!(report.groups, 1);
    assert_eq!(report.skipped, 0);
}

#[test]
fn schema_and_protocol_fail_closed() {
    for text in ["其他,数量\n1,2", "订单号,订单号\n1,2"] {
        assert_eq!(run(0, text.as_bytes()).unwrap_err(), "tableColumns");
    }
    assert_eq!(
        run(1, SAMPLE.split(|b| *b == b'\n').next().unwrap())
            .unwrap()
            .scanned,
        0
    );
    let req = request(0);
    let mut buf = vec![];
    serve(&stream(&req, SAMPLE)[..], &mut buf).unwrap();
    let mut value: serde_json::Value = serde_json::from_slice(&buf).unwrap();
    for (field, bad) in [
        ("ticket", serde_json::json!(98)),
        ("action", serde_json::json!("example.order-check/items")),
    ] {
        let mut other = value.clone();
        other[field] = bad;
        assert_eq!(
            req.accept(serde_json::from_value::<Reply>(other).unwrap())
                .unwrap_err(),
            "stale"
        );
    }
    value["result"]["Ok"]["rows"] = serde_json::json!([5, 3, 2]);
    assert!(req.accept(serde_json::from_value(value).unwrap()).is_err());
    assert!(serve(&b"{}\n"[..], vec![]).is_err());
    let many = format!("订单号,数量\n{}", "1,1\n".repeat(2049));
    assert_eq!(run(0, many.as_bytes()).unwrap_err(), "tableLimit");
}

#[test]
fn custom_integer_check_is_reproducible_and_rejects_bad_modules() {
    let Kind::Actions(ops) = Plugin::parse(include_bytes!(
        "../../examples/inspections/stock-check.snapling"
    ))
    .unwrap()
    .kind
    else {
        panic!()
    };
    let data = include_bytes!("../../examples/inspections/stock.csv");
    let mut op = ops[0].table().unwrap();
    let hex = |wat: &str| {
        wat::parse_str(wat)
            .unwrap()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    assert_eq!(
        op.wasm_hex,
        Some(hex(include_str!(
            "../../examples/inspections/low-stock.wat"
        )))
    );
    let execute = |op: &snapling::plugins::actions::Inspection| {
        let req = Request::new(98, op, false);
        let mut buf = vec![];
        serve(&stream(&req, data)[..], &mut buf).unwrap();
        req.accept(serde_json::from_slice(&buf).unwrap())
    };
    let report = execute(&op).unwrap();
    assert_eq!(report.rows, [2, 5]);
    assert_eq!((report.scanned, report.skipped), (4, 2));
    for wat in [
        r#"(module (memory 1)(func (export "calculate")(param i64 i64)(result i64) i64.const 1))"#,
        r#"(module (import "host" "write" (func))(func (export "calculate")(param i64 i64)(result i64) i64.const 1))"#,
        r#"(module (func (export "calculate")(param i64 i64)(result i64) i64.const 9))"#,
        r#"(module (func (export "calculate")(param i64 i64)(result i64) (loop br 0) i64.const 1))"#,
    ] {
        op.body.wasm_hex = Some(hex(wat));
        assert_eq!(execute(&op).unwrap_err(), "tablePredicate");
    }
}
