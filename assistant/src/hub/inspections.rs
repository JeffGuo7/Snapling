//! Approved, one-shot access to a user-selected spreadsheet.
use super::{
    registry::{BUNDLED, bundled_path},
    tr,
};
use snapling::plugins::actions::{Inspection, Rule};
use snapling_assistant::{
    Result,
    inspect::{BAD, Report, Request},
};
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

pub fn preview(op: &Inspection) -> String {
    let key = match op.rule {
        Rule::Duplicate => "tableDuplicate",
        Rule::Missing => "tableBlank",
        Rule::Predicate => "tableWasm",
    };
    format!(
        "{}\n{} · {}\n{}",
        op.title(),
        tr(key),
        op.columns.join(" + "),
        tr("tableRead")
    )
}
pub fn render(report: &Report, op: &Inspection) -> String {
    let mut lines = vec![
        op.title().to_string(),
        format!(
            "{} {}   ·   {} {}   ·   {} {}",
            tr("tableScanned"),
            report.scanned,
            tr("tableHits"),
            report.rows.len(),
            tr("tableSkipped"),
            report.skipped
        ),
    ];
    if op.rule == Rule::Duplicate {
        lines.push(format!("{} {}", tr("tableGroups"), report.groups))
    }
    if !report.rows.is_empty() {
        lines.push(format!(
            "{}  {}",
            tr("tableRows"),
            report
                .rows
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    lines.join("\n")
}
pub fn pick(op: &Inspection, ticket: u64, stop: &impl Fn() -> bool) -> Result<Report> {
    let exe = bundled_path()?;
    let _hold =
        snapling::companion::verify(&exe, BUNDLED.ok_or("component")?).map_err(|_| "component")?;
    let p = rfd::FileDialog::new()
        .set_title(op.title())
        .add_filter("XLSX, CSV, TSV", &["xlsx", "csv", "tsv"])
        .pick_file()
        .ok_or("cancelled")?;
    if stop() {
        return Err("cancelled");
    }
    let ext = p
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(ext.as_str(), "xlsx" | "csv" | "tsv") {
        return Err(BAD);
    }
    let data =
        snapling_assistant::book::read_file(&p, snapling::inventory::MAX_BYTES).map_err(|_| BAD)?;
    let req = Request::new(ticket, op, ext == "xlsx");
    exchange(&exe, &req, data, stop)
}
fn exchange(
    exe: &std::path::Path,
    req: &Request,
    data: Vec<u8>,
    stop: &impl Fn() -> bool,
) -> Result<Report> {
    if stop() {
        return Err("cancelled");
    }
    let header = serde_json::to_string(req).map_err(|_| BAD)?;
    let mut child = Command::new(exe)
        .arg("--inspect-rows-v1")
        .current_dir(exe.parent().ok_or("component")?)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "component")?;
    let mut pipe = child.stdin.take().unwrap();
    let reader = child.stdout.take().unwrap();
    let io = std::thread::Builder::new().spawn(move || -> Result<Vec<u8>> {
        writeln!(pipe, "{header}")
            .and_then(|_| pipe.write_all(&data))
            .map_err(|_| BAD)?;
        drop(pipe);
        let mut buf = vec![];
        reader.take(32769).read_to_end(&mut buf).map_err(|_| BAD)?;
        if buf.len() > 32768 {
            return Err(BAD);
        }
        Ok(buf)
    });
    let start = Instant::now();
    let result = (|| {
        let io = io.map_err(|_| "component")?;
        loop {
            if stop() {
                return Err("cancelled");
            }
            if start.elapsed() > Duration::from_secs(30) {
                return Err("tableTimeout");
            }
            if let Some(status) = child.try_wait().map_err(|_| BAD)? {
                if !status.success() {
                    return Err(BAD);
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let bytes = io.join().map_err(|_| BAD)??;
        req.accept(serde_json::from_slice(&bytes).map_err(|_| BAD)?)
    })();
    if result.is_err() {
        let _ = child.kill();
    }
    let _ = child.wait();
    result
}
