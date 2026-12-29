//! Local stock reconciliation. No path or code is supplied by a plugin.
//! Both inputs are user-selected snapshots. Never join by row position or
//! silently collapse duplicate keys, blank identifiers or invalid counts.
mod xlsx;
use crate::locale::t;
use std::{collections::HashMap, io::Read, path::Path};
pub use xlsx::{export, read_sheets};

pub const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_ROWS: usize = 100_000;
const MAX_COLS: usize = 128;
const MAX_CELLS: usize = 1_000_000;
const MAX_TEXT: usize = 32 * 1024 * 1024;
const SIZE: &str = "表格过大，请拆分后重试。";
const FORMAT: &str = "无法读取表格，请选 XLSX、UTF-8 CSV 或 TSV。";
const EMPTY: &str = "找不到数据，请至少提供货号和数量两列。";
const READ: &str = "无法打开文件，请检查权限或关闭占用文件的程序。";
pub type Result<T> = std::result::Result<T, &'static str>;

#[derive(Default, Debug)]
pub struct Cell {
    pub text: String,
    /// A formula, error, boolean, date or a nontrivial number format.
    pub suspect: bool,
    /// Cached workbook value only. Snapling does not run Excel formulas.
    pub formula: bool,
    pub numeric: bool,
}
#[derive(Debug)]
pub struct Row {
    pub number: u32,
    pub cells: Vec<Cell>,
    pub hidden: bool,
}

#[derive(Default)]
struct Budget {
    rows: usize,
    cells: usize,
    bytes: usize,
}
impl Budget {
    fn charge(&mut self, cells: &[Cell]) -> Result<()> {
        self.rows += 1;
        self.cells += cells.len();
        self.bytes += cells.iter().map(|x| x.text.len()).sum::<usize>();
        if self.cells > MAX_CELLS
            || self.rows > MAX_ROWS
            || self.bytes > MAX_TEXT
            || cells.len() > MAX_COLS
            || cells.iter().any(|x| x.text.len() > 32767)
        {
            return Err(SIZE);
        }
        Ok(())
    }
}
#[derive(Debug)]
pub struct Sheet {
    pub name: String,
    rows: Vec<Row>,
    part: Option<String>,
    pub width: usize,
}

impl Sheet {
    fn new(name: String) -> Self {
        Self {
            name,
            rows: Vec::new(),
            part: None,
            width: 0,
        }
    }
    fn push(&mut self, budget: &mut Budget, number: u32, mut cells: Vec<Cell>) -> Result<()> {
        while cells
            .last()
            .is_some_and(|c| !c.suspect && c.text.trim().is_empty())
        {
            cells.pop();
        }
        if !cells.is_empty() {
            budget.charge(&cells)?;
            self.width = self.width.max(cells.len());
            self.rows.push(Row {
                number,
                cells,
                hidden: false,
            });
        }
        Ok(())
    }
    /// Source part is a validated path inside the workbook, never a filesystem path.
    pub fn into_records(self) -> (Option<String>, Vec<Row>) {
        (self.part, self.rows)
    }
    pub fn count(&self) -> usize {
        self.rows.len()
    }
    pub fn preview(&self, index: usize) -> String {
        let r = &self.rows[index];
        format!(
            "#{}   {}",
            r.number,
            r.cells
                .iter()
                .filter(|c| !c.text.is_empty())
                .take(4)
                .map(|c| short(&c.text, 24))
                .collect::<Vec<_>>()
                .join("   ·   ")
        )
    }
    pub fn guess(&self) -> Mapping {
        let mut partial = None;
        for (i, row) in self.rows.iter().take(10).enumerate() {
            let names = row.cells.iter().map(|c| key(&c.text)).collect::<Vec<_>>();
            let find = |labels: &[&str]| {
                let mut matches = names
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| labels.contains(&n.as_str()));
                let first = matches.next()?.0;
                matches.next().is_none().then_some(first)
            };
            let sku = find(&[
                "sku",
                "skuid",
                "itemid",
                "itemcode",
                "itemno",
                "itemnumber",
                "part",
                "partnumber",
                "partno",
                "productid",
                "productcode",
                "productsku",
                "stockcode",
                "货号",
                "商品编号",
                "商品编码",
                "存货编码",
                "库存编码",
                "物料编码",
                "产品编码",
                "商家编码",
                "商品コード",
                "品番",
                "商品番号",
                "상품코드",
                "품번",
            ]);
            let qty = find(&[
                "qty",
                "quantity",
                "count",
                "stock",
                "stockqty",
                "stockquantity",
                "inventory",
                "available",
                "onhand",
                "quantityonhand",
                "qoh",
                "库存",
                "数量",
                "库存数",
                "库存数量",
                "可用数量",
                "可用库存",
                "现存量",
                "盘点数",
                "盘点数量",
                "账面数量",
                "实盘数",
                "在庫",
                "在庫数",
                "数量合計",
                "재고",
                "수량",
                "재고수량",
            ]);
            if sku.is_some() && qty.is_some() {
                return Mapping {
                    header: Some(i),
                    sku,
                    qty,
                };
            }
            if i == 0 && (sku.is_some() || qty.is_some()) {
                partial = Some(Mapping {
                    header: Some(0),
                    sku,
                    qty,
                });
            }
        }
        if let Some(map) = partial {
            return map;
        }
        // Only infer a headerless layout for an unambiguous two-column list.
        let pair = self.width == 2
            && self.rows.first().is_some_and(|r| {
                r.cells
                    .get(1)
                    .is_some_and(|c| quantity(c.text.trim()).is_some())
            });
        Mapping {
            header: None,
            sku: pair.then_some(0),
            qty: pair.then_some(1),
        }
    }
}

fn key(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '-' | '_' | '#' | '.' | '：' | ':'))
        .collect()
}
pub fn short(s: &str, n: usize) -> String {
    let mut it = s.chars().map(|c| if c.is_control() { ' ' } else { c });
    let mut text = it.by_ref().take(n).collect::<String>();
    if it.next().is_some() {
        text.push('…')
    }
    text
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mapping {
    pub header: Option<usize>,
    pub sku: Option<usize>,
    pub qty: Option<usize>,
}
#[derive(Debug)]
pub struct Book {
    pub sheets: Vec<Sheet>,
    pub active: usize,
    pub map: Mapping,
}
impl Book {
    fn new(sheets: Vec<Sheet>) -> Result<Self> {
        let active = sheets.iter().position(|s| s.width >= 2).ok_or(EMPTY)?;
        let map = sheets[active].guess();
        Ok(Self {
            sheets,
            active,
            map,
        })
    }
    pub fn select(&mut self, i: usize) {
        self.active = i;
        self.map = self.sheets[i].guess();
    }
    pub fn sheet(&self) -> &Sheet {
        &self.sheets[self.active]
    }
    pub fn start(&self) -> usize {
        self.map.header.map_or(0, |i| i + 1)
    }
    pub fn count(&self) -> usize {
        self.sheet().count().saturating_sub(self.start())
    }
    pub fn column(&self, index: usize) -> String {
        let title = self
            .map
            .header
            .and_then(|i| self.sheet().rows.get(i))
            .and_then(|r| r.cells.get(index))
            .map(|x| x.text.as_str())
            .unwrap_or("");
        let sample = self
            .sheet()
            .rows
            .get(self.start())
            .and_then(|r| r.cells.get(index))
            .map(|x| x.text.as_str())
            .unwrap_or("");
        format!(
            "{}  {}",
            letters(index),
            short(if title.is_empty() { sample } else { title }, 36)
        )
    }
    pub fn ready(&self) -> bool {
        matches!((self.map.sku,self.map.qty),(Some(a),Some(b)) if a!=b && a<self.sheet().width && b<self.sheet().width)
            && self.count() != 0
    }
}
fn letters(i: usize) -> String {
    let mut n = i + 1;
    let mut out = String::new();
    while n != 0 {
        n -= 1;
        out.insert(0, (b'A' + (n % 26) as u8) as char);
        n /= 26;
    }
    out
}

pub fn file(path: &Path) -> Result<Book> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(ext.as_str(), "xlsx" | "csv" | "tsv") {
        return Err(FORMAT);
    }
    let handle = std::fs::File::open(path).map_err(|_| READ)?;
    let meta = handle.metadata().map_err(|_| READ)?;
    if !meta.is_file() {
        return Err(READ);
    }
    if meta.len() > MAX_BYTES as u64 {
        return Err(SIZE);
    }
    let mut data = Vec::new();
    handle
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|_| READ)?;
    if data.len() > MAX_BYTES {
        return Err(SIZE);
    }
    if ext == "xlsx" {
        xlsx::read(&data)
    } else {
        text(std::str::from_utf8(&data).map_err(|_| FORMAT)?)
    }
}
// Prefer a separator present on many rows. Ignore punctuation inside quoted
// fields, including tabs in descriptions copied from a spreadsheet.
fn delimiter(input: &str) -> u8 {
    let candidates = *b"\t;,";
    let mut counts = [0; 3];
    let mut quoted = false;
    for line in input.lines().take(16) {
        let mut seen = [false; 3];
        let mut start = true;
        for b in line.bytes() {
            if b == b'"' && (quoted || start) {
                quoted = !quoted;
                start = !quoted;
            } else if !quoted {
                start = false;
                if let Some(i) = candidates.iter().position(|&s| s == b) {
                    seen[i] = true;
                    start = true;
                }
            }
        }
        for i in 0..3 {
            counts[i] += usize::from(seen[i]);
        }
    }
    let best = counts.iter().max().unwrap();
    candidates[counts.iter().position(|n| n == best).unwrap()]
}

// The CSV reader accepts unclosed quotes and reports the byte position
// before skipped blank lines. Reject broken records before they can swallow
// adjacent SKUs. Track spreadsheet row numbers (CRLF = one record break,
// a quoted multiline cell = one field), including empty source rows.
fn row_numbers(data: &[u8], delimiter: u8) -> Result<Vec<u32>> {
    let mut rows = Vec::new();
    let mut number = 1;
    let mut i = 0;
    while i < data.len() {
        if !matches!(data[i], b'\n' | b'\r') {
            if rows.len() >= MAX_ROWS {
                return Err(SIZE);
            }
            rows.push(number);
            let mut cols = 0;
            loop {
                cols += 1;
                if cols > MAX_COLS {
                    return Err(SIZE);
                }
                if data.get(i) == Some(&b'"') {
                    i += 1;
                    loop {
                        let next = *data.get(i).ok_or(FORMAT)?;
                        i += 1;
                        if next == b'"' {
                            if data.get(i) != Some(&b'"') {
                                break;
                            }
                            i += 1;
                        }
                    }
                } else {
                    while i < data.len()
                        && data[i] != delimiter
                        && !matches!(data[i], b'\n' | b'\r')
                    {
                        i += 1;
                    }
                }
                if data.get(i) != Some(&delimiter) {
                    break;
                }
                i += 1;
            }
        }
        match data.get(i) {
            Some(b'\r') if data.get(i + 1) == Some(&b'\n') => i += 2,
            Some(b'\r' | b'\n') => i += 1,
            None => break,
            _ => return Err(FORMAT),
        }
        number += 1;
    }
    Ok(rows)
}

pub fn text(input: &str) -> Result<Book> {
    Book::new(vec![read_delimited(input)?])
}

/// Raw sheets share the stock checker's import limits, without requiring two columns.
pub fn read_delimited(input: &str) -> Result<Sheet> {
    if input.len() > MAX_BYTES {
        return Err(SIZE);
    }
    if input.contains('\0') {
        return Err(FORMAT);
    }
    let input = input.trim_start_matches('\u{feff}');
    let delim = delimiter(input);
    let mut numbers = row_numbers(input.as_bytes(), delim)?.into_iter();
    let mut sheet = Sheet::new(String::new());
    let mut budget = Budget::default();
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .has_headers(false)
        .delimiter(delim)
        .from_reader(input.as_bytes());
    for item in reader.records() {
        let row = item.map_err(|_| FORMAT)?;
        if row.len() > MAX_COLS {
            return Err(SIZE);
        }
        let number = numbers.next().ok_or(FORMAT)?;
        let cells = row
            .iter()
            .map(|s| Cell {
                text: s.to_owned(),
                suspect: false,
                formula: false,
                numeric: false,
            })
            .collect();
        sheet.push(&mut budget, number, cells)?;
    }
    if numbers.next().is_some() {
        return Err(FORMAT);
    }
    Ok(sheet)
}

const SCALE: i128 = 1_000_000;
fn quantity(value: &str) -> Option<i128> {
    let raw = value.strip_prefix(['-', '+']).unwrap_or(value);
    let (a, b) = raw.split_once('.').unwrap_or((raw, ""));
    if a.is_empty()
        || a.len() > 15
        || b.len() > 6
        || !a.bytes().chain(b.bytes()).all(|v| v.is_ascii_digit())
    {
        return None;
    }
    let mut n = a.parse::<i128>().ok()? * SCALE;
    if !b.is_empty() {
        n += b.parse::<i128>().ok()? * 10_i128.pow(6 - b.len() as u32)
    }
    Some(if value.starts_with('-') { -n } else { n })
}
fn decimal(n: i128) -> String {
    let sign = if n < 0 { "-" } else { "" };
    let abs = n.abs();
    let s = format!("{sign}{}.{:06}", abs / SCALE, abs % SCALE);
    s.trim_end_matches('0').trim_end_matches('.').into()
}

#[derive(PartialEq, Eq, Debug, Clone, Copy)]
#[repr(usize)]
pub enum Status {
    Changed,
    Left,
    Right,
    Review,
    Same,
}
impl Status {
    pub const ALL: [Status; 5] = [
        Self::Changed,
        Self::Left,
        Self::Right,
        Self::Review,
        Self::Same,
    ];
    pub fn label(self) -> &'static str {
        t(match self {
            Self::Changed => "数量变化",
            Self::Left => "仅原表",
            Self::Right => "仅新表",
            Self::Review => "待复核",
            Self::Same => "一致",
        })
    }
}
#[derive(Debug)]
struct Entry {
    row: u32,
    raw: String,
    n: Option<i128>,
    suspect: bool,
}
#[derive(Debug)]
pub struct Item {
    pub sku: String,
    entries: [Vec<Entry>; 2],
    pub status: Status,
    pub delta: String,
}
impl Item {
    fn new(sku: String) -> Self {
        Self {
            sku,
            entries: Default::default(),
            status: Status::Review,
            delta: String::new(),
        }
    }
    fn finish(&mut self) {
        let [a, b] = &self.entries;
        if self.sku.is_empty()
            || a.len() > 1
            || b.len() > 1
            || a.iter()
                .chain(b)
                .any(|e| e.suspect || e.n.is_none_or(|n| n < 0))
        {
            return;
        }
        self.status = match (a.first(), b.first()) {
            (Some(l), Some(r)) => {
                let diff = r.n.unwrap() - l.n.unwrap();
                self.delta = decimal(diff);
                if diff == 0 {
                    Status::Same
                } else {
                    Status::Changed
                }
            }
            (Some(_), None) => Status::Left,
            (None, Some(_)) => Status::Right,
            _ => Status::Review,
        }
    }
    pub fn value(&self, side: usize) -> String {
        match &self.entries[side][..] {
            [] => "—".into(),
            [e] => {
                if e.raw.is_empty() {
                    "—".into()
                } else {
                    short(&e.raw, 32)
                }
            }
            many => crate::locale::render("{} 行", &[&many.len().to_string()]),
        }
    }
    pub fn rows(&self, side: usize) -> String {
        let entries = &self.entries[side];
        match &entries[..] {
            [] => "—".into(),
            [e] => e.row.to_string(),
            [first, second] => format!("{}, {}", first.row, second.row),
            _ => format!("{}, {}…", entries[0].row, entries[1].row),
        }
    }
    pub fn reason(&self) -> String {
        if self.status != Status::Review {
            return self.status.label().to_owned();
        }
        let mut reasons = vec![];
        if self.sku.is_empty() {
            reasons.push(t("缺少货号"))
        }
        if self.entries.iter().any(|x| x.len() > 1) {
            reasons.push(t("重复货号"))
        }
        for (condition, label) in [
            (
                self.entries.iter().flatten().any(|x| x.suspect),
                "公式或特殊单元格",
            ),
            (
                self.entries.iter().flatten().any(|x| x.n.is_none()),
                "数量缺失或格式错误",
            ),
            (
                self.entries
                    .iter()
                    .flatten()
                    .any(|x| x.n.is_some_and(|n| n < 0)),
                "负库存",
            ),
        ] {
            if condition {
                reasons.push(t(label))
            }
        }
        reasons.join(" · ")
    }
    pub fn details(&self) -> String {
        let mut lines = vec![
            format!("SKU   {}", short(&self.sku, 96)),
            self.reason(),
            String::new(),
        ];
        for (idx, tag) in ["A", "B"].iter().enumerate() {
            for e in self.entries[idx].iter().take(10) {
                lines.push(format!("{}  #{}     {}", tag, e.row, short(&e.raw, 60)));
            }
            if self.entries[idx].len() > 10 {
                lines.push(t("更多行请导出查看").to_owned())
            }
        }
        if !self.delta.is_empty() {
            lines.push(format!("\nB − A     {}", self.delta))
        }
        lines.join("\n")
    }
}
#[derive(Default, Debug)]
pub struct Report {
    pub items: Vec<Item>,
    pub counts: [usize; 5],
}
impl Report {
    pub fn select(&self, filter: Option<Status>, query: &str) -> Vec<usize> {
        let q = query.trim().to_lowercase();
        self.items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                filter.map_or(item.status != Status::Same, |s| item.status == s)
                    && (q.is_empty() || item.sku.to_lowercase().contains(&q))
            })
            .map(|(i, _)| i)
            .collect()
    }
}
pub fn compare(a: &Book, b: &Book) -> Result<Report> {
    let mut index = HashMap::new();
    let mut report = Report::default();
    for (side, book) in [a, b].into_iter().enumerate() {
        if !book.ready() {
            return Err("请为两张表分别选择货号列和数量列。");
        }
        let sku = book.map.sku.unwrap();
        let qty = book.map.qty.unwrap();
        for row in &book.sheet().rows[book.start()..] {
            let id = row.cells.get(sku);
            let amount = row.cells.get(qty);
            let key = id.map_or("", |v| v.text.trim());
            let raw = amount.map_or("", |v| v.text.trim());
            let suspect = id.is_some_and(|v| v.suspect) || amount.is_some_and(|v| v.suspect);
            let i = if key.is_empty() {
                report.items.len()
            } else {
                *index.entry(key).or_insert(report.items.len())
            };
            if i == report.items.len() {
                report.items.push(Item::new(key.to_owned()))
            }
            report.items[i].entries[side].push(Entry {
                row: row.number,
                raw: raw.to_owned(),
                n: quantity(raw),
                suspect,
            });
        }
    }
    for item in &mut report.items {
        item.finish();
        report.counts[item.status as usize] += 1;
    }
    Ok(report)
}

type Line = [String; 7];
fn headers() -> Line {
    [
        "SKU",
        t("原表数量"),
        t("新表数量"),
        "B − A",
        t("核对结果"),
        t("原表行号"),
        t("新表行号"),
    ]
    .map(str::to_owned)
}
fn records(
    report: &Report,
    selected: &[usize],
    mut write: impl FnMut(Line) -> Result<()>,
) -> Result<()> {
    for &i in selected {
        let item = report.items.get(i).ok_or(FORMAT)?;
        let [a, b] = &item.entries;
        let reason = item.reason();
        let row = |l: Option<&Entry>, r: Option<&Entry>| {
            [
                item.sku.clone(),
                l.map(|e| e.raw.clone()).unwrap_or_default(),
                r.map(|e| e.raw.clone()).unwrap_or_default(),
                item.delta.clone(),
                reason.clone(),
                l.map(|e| e.row.to_string()).unwrap_or_default(),
                r.map(|e| e.row.to_string()).unwrap_or_default(),
            ]
        };
        if a.len() > 1 || b.len() > 1 {
            // Never suggest pairs across ambiguous duplicates.
            for l in a {
                write(row(Some(l), None))?
            }
            for r in b {
                write(row(None, Some(r)))?
            }
        } else {
            write(row(a.first(), b.first()))?
        }
    }
    Ok(())
}

// Clipboard targets commonly evaluate leading operators as formulas.
// Preserve leading zeroes in the typed Excel export, and neutralize active
// prefixes and embedded field separators on the plain-text clipboard.
pub fn copy(report: &Report, selected: &[usize]) -> Result<String> {
    let mut data = headers().join("\t");
    records(report, selected, |row| {
        data.push_str("\r\n");
        for (i, v) in row.iter().enumerate() {
            if i > 0 {
                data.push('\t')
            }
            let value = v.replace(['\r', '\n', '\t'], " ");
            if value
                .trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
                .starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠'])
                && !(matches!(i, 1..=3) && quantity(&value).is_some())
            {
                data.push('\'')
            }
            data.push_str(&value);
        }
        if data.len() > MAX_TEXT {
            return Err(SIZE);
        }
        Ok(())
    })?;
    Ok(data)
}
#[cfg(test)]
mod tests;
