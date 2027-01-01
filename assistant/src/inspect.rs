//! One request per pipe. The worker receives a bounded snapshot, never a path.
use crate::Result;
use serde::{Deserialize, Serialize};
use snapling::{
    inventory::{self, Sheet},
    plugins::actions::{Inspection, Rule},
};
use std::{
    collections::HashMap,
    io::{BufRead, Read, Write},
};
pub const BAD: &str = "tableInvalid";
pub const LIMIT: usize = 2048;
/// Validate the module using the same interpreter as the worker.
pub fn validate_predicate(bytes: &[u8]) -> Result<()> {
    if bytes.len() > 8192 {
        return Err("tablePredicate");
    }
    crate::sandbox::Operator::load(bytes)
        .map(|_| ())
        .map_err(|_| "tablePredicate")
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub ticket: u64,
    pub action: String,
    columns: Vec<String>,
    duplicates: bool,
    wasm_hex: Option<String>,
    xlsx: bool,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub scanned: usize,
    pub skipped: usize,
    pub groups: usize,
    pub rows: Vec<u32>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reply {
    ticket: u64,
    action: String,
    result: std::result::Result<Report, String>,
}
impl Request {
    pub fn new(ticket: u64, op: &Inspection, xlsx: bool) -> Self {
        Self {
            ticket,
            action: op.id.clone(),
            columns: op.columns.clone(),
            duplicates: op.rule == Rule::Duplicate,
            wasm_hex: op.wasm_hex.clone(),
            xlsx,
        }
    }
    pub fn accept(&self, reply: Reply) -> Result<Report> {
        if self.ticket != reply.ticket || self.action != reply.action {
            return Err("stale");
        }
        let report = reply.result.map_err(|e| match e.as_str() {
            "tableColumns" => "tableColumns",
            "tableMany" => "tableMany",
            "tableLimit" => "tableLimit",
            "tablePredicate" => "tablePredicate",
            _ => BAD,
        })?;
        if report.rows.len() > LIMIT
            || report.scanned > 100_000
            || report.rows.len() > report.scanned
            || report.skipped > 100_000
            || report.rows.contains(&0)
            || report.rows.windows(2).any(|w| w[0] >= w[1])
            || report.groups > report.rows.len() / 2
            || (!self.duplicates && report.groups != 0)
            || (self.duplicates && (report.groups == 0) != report.rows.is_empty())
        {
            return Err(BAD);
        }
        Ok(report)
    }
    fn scan(&self, data: &[u8]) -> Result<Report> {
        if !(1..=8).contains(&self.columns.len()) || data.len() > inventory::MAX_BYTES {
            return Err(BAD);
        }
        let sheet = if self.xlsx {
            let mut sheets = inventory::read_sheets(data).map_err(|_| BAD)?;
            if sheets.len() != 1 {
                return Err("tableMany");
            }
            sheets.pop().ok_or(BAD)?
        } else {
            inventory::read_delimited(std::str::from_utf8(data).map_err(|_| BAD)?)
                .map_err(|_| BAD)?
        };
        self.check(sheet)
    }
    fn check(&self, sheet: Sheet) -> Result<Report> {
        let mut predicate = if let Some(hex) = &self.wasm_hex {
            if self.duplicates || self.columns.len() != 2 {
                return Err(BAD);
            }
            let wasm = snapling::plugins::actions::decode_wasm(hex).ok_or("tablePredicate")?;
            Some(crate::sandbox::Operator::load(&wasm).map_err(|_| "tablePredicate")?)
        } else {
            None
        };
        let (_, records) = sheet.into_records();
        let mut rows = records.iter().filter(|r| !r.hidden);
        let header = rows.next().ok_or("tableColumns")?;
        let mut indexes = vec![];
        for key in &self.columns {
            let mut matches = header
                .cells
                .iter()
                .enumerate()
                .filter(|(_, c)| c.text.trim() == key);
            let (pos, c) = matches.next().ok_or("tableColumns")?;
            if matches.next().is_some() || indexes.contains(&pos) || c.suspect || c.formula {
                return Err("tableColumns");
            }
            indexes.push(pos);
        }
        let mut result = Report {
            scanned: 0,
            skipped: 0,
            groups: 0,
            rows: vec![],
        };
        let mut seen = HashMap::new();
        for row in rows {
            let mut key = Vec::with_capacity(indexes.len());
            let mut blank = false;
            let mut unsafe_value = false;
            for &i in &indexes {
                if let Some(c) = row.cells.get(i) {
                    unsafe_value |= c.suspect || c.formula;
                    blank |= c.text.trim().is_empty();
                    key.push((c.numeric, c.text.as_str()));
                } else {
                    blank = true
                }
            }
            if unsafe_value || ((self.duplicates || predicate.is_some()) && blank) {
                result.skipped += 1;
                continue;
            }
            if let Some(operator) = &mut predicate {
                let (Ok(a), Ok(b)) = (
                    key[0].1.trim().parse::<i64>(),
                    key[1].1.trim().parse::<i64>(),
                ) else {
                    result.skipped += 1;
                    continue;
                };
                match operator.apply(a, b).map_err(|_| "tablePredicate")? {
                    0 => (),
                    1 => result.rows.push(row.number),
                    _ => return Err("tablePredicate"),
                }
            } else if self.duplicates {
                use std::collections::hash_map::Entry;
                match seen.entry(key) {
                    Entry::Vacant(v) => {
                        v.insert(Some(row.number));
                    }
                    Entry::Occupied(mut v) => {
                        if let Some(first) = v.get_mut().take() {
                            result.rows.push(first);
                            result.groups += 1
                        }
                        result.rows.push(row.number);
                    }
                }
            } else if blank {
                result.rows.push(row.number);
            }
            result.scanned += 1;
            if result.rows.len() > LIMIT {
                return Err("tableLimit");
            }
        }
        result.rows.sort_unstable();
        Ok(result)
    }
}
pub fn serve(mut input: impl BufRead, mut output: impl Write) -> Result<()> {
    let mut header = String::new();
    (&mut input)
        .take(24576)
        .read_line(&mut header)
        .map_err(|_| BAD)?;
    if !header.ends_with('\n') {
        return Err(BAD);
    }
    let request: Request = serde_json::from_str(&header).map_err(|_| BAD)?;
    let mut data = vec![];
    input
        .take(inventory::MAX_BYTES as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|_| BAD)?;
    let result = request.scan(&data).map_err(str::to_owned);
    serde_json::to_writer(
        &mut output,
        &Reply {
            ticket: request.ticket,
            action: request.action,
            result,
        },
    )
    .map_err(|_| BAD)?;
    output.flush().map_err(|_| BAD)
}
