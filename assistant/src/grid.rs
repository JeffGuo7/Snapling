//! Immutable source records and copy-on-write drafts. A candidate must pass
//! every step (including dependency recalculation) before entering history.
mod evaluate;
pub(crate) mod lookup;
use super::{
    Result,
    action::{Plan, Step},
    compute::ordinary_number,
    registry::Registry,
    visible,
};
use serde::Serialize;
use serde_json::{Value, json};
use snapling::inventory::{Row, Sheet};
use std::{collections::BTreeMap, sync::Arc};

pub const MAX_COLS: usize = 128;
const MAX_EDITS: usize = 120_000;
const MAX_HISTORY_BYTES: usize = 32 * 1024 * 1024;
const MAX_EDIT_BYTES: usize = 12 * 1024 * 1024;
const MAX_RULES: usize = 16;

#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub text: String,
    pub numeric: bool,
}
impl Entry {
    fn input(text: &str) -> Result<Self> {
        if !visible(text, 4096) {
            return Err("invalid");
        }
        Ok(Self {
            text: text.to_owned(),
            numeric: ordinary_number(text),
        })
    }
    fn plain(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            numeric: false,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Rule {
    out: usize,
    step: Step,
}
#[derive(Clone, Default, Debug)]
pub struct Draft {
    // Row index (not sheet row number), zero-based column.
    pub changes: BTreeMap<(usize, usize), Entry>,
    rules: Vec<Rule>,
    pub width: usize,
    pub steps: Vec<Step>,
    pub(crate) target_cell: Option<(usize, usize)>,
    bytes: usize,
    // Number of consecutive corrections to the same atomic turn. Its base
    // precedes them in undo history and can be evicted with that history.
    corrections: usize,
}
impl Draft {
    pub(crate) fn live_rules(&self) -> impl Iterator<Item = (usize, &Step)> {
        self.rules.iter().map(|r| (r.out, &r.step))
    }
    pub(crate) fn derived(&self, col: usize) -> bool {
        self.rules.iter().any(|r| r.out == col)
    }
    pub(crate) fn shipping_rule(&self) -> Option<Step> {
        let mut rules = self
            .rules
            .iter()
            .filter(|r| matches!(r.step, Step::Shipping { .. }));
        let first = rules.next()?;
        rules.next().is_none().then(|| first.step.clone())
    }
    pub(crate) fn cost(&self) -> usize {
        self.bytes + self.changes.len() * 80 + 1024
    }
}

pub fn letters(mut slot: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (slot % 26) as u8) as char);
        if slot < 26 {
            return s;
        }
        slot = slot / 26 - 1;
    }
}
pub fn column(s: &str) -> Option<usize> {
    if s.len() > 3 || s.is_empty() || !s.bytes().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let n = s.bytes().fold(0usize, |n, c| {
        n * 26 + usize::from(c.to_ascii_uppercase() - b'A') + 1
    });
    (n <= MAX_COLS).then_some(n - 1)
}

#[derive(Debug)]
pub struct Grid {
    pub name: String,
    pub part: Option<String>,
    pub rows: Vec<Row>,
    pub header: usize,
    pub draft: Arc<Draft>,
    pub(crate) original_width: usize,
    pub(crate) auto_filter: Option<String>,
    cached: bool,
    pub protected: bool,
    pub hidden_cols: [bool; MAX_COLS],
    /// Merged ranges, inclusive (column, row number) endpoints.
    pub merged: Vec<(usize, u32, usize, u32)>,
    past: Vec<Arc<Draft>>,
    future: Vec<Arc<Draft>>,
}

impl Grid {
    pub fn new(sheet: Sheet) -> Self {
        let width = sheet.width;
        let name = sheet.name.clone();
        let (part, rows) = sheet.into_records();
        let cached = rows
            .iter()
            .any(|r| !r.hidden && r.cells.iter().any(|cell| cell.formula));
        // Skip a title if the next row is a genuine multi-column header.
        let header = rows
            .iter()
            .take(8)
            .position(|r| {
                !r.hidden
                    && r.cells.iter().filter(|c| !c.text.trim().is_empty()).count()
                        >= width.clamp(1, 2)
            })
            .or_else(|| rows.iter().position(|r| !r.hidden))
            .unwrap_or_default();
        Self {
            name,
            part,
            rows,
            header,
            original_width: width,
            auto_filter: None,
            cached,
            draft: Arc::new(Draft {
                width,
                ..Default::default()
            }),
            protected: false,
            hidden_cols: [false; MAX_COLS],
            merged: vec![],
            past: vec![],
            future: vec![],
        }
    }
    /// Only the requested picker receives these short local previews. They
    /// are deliberately absent from regular pages and planner payloads.
    pub fn header_choices(&self) -> Vec<Value> {
        self.rows
            .iter()
            .filter(|row| !row.hidden)
            .take(24)
            .map(|row| {
                let fields: Vec<_> = row
                    .cells
                    .iter()
                    .enumerate()
                    .filter(|(c, cell)| {
                        *c < self.original_width
                            && !self.hidden_cols[*c]
                            && !cell.text.trim().is_empty()
                    })
                    .filter_map(|(c, cell)| {
                        let text = cell.text.trim().chars().take(32).collect::<String>();
                        visible(&text, 128).then(|| json!({"key":letters(c),"text":text}))
                    })
                    .take(6)
                    .collect();
                json!({"row":row.number,"fields":fields})
            })
            .collect()
    }
    pub fn set_header(&mut self, row: u32) -> Result<()> {
        if self.dirty() {
            return Err("dirty");
        }
        if self.rows[self.header].number == row && !self.rows[self.header].hidden {
            return Ok(());
        }
        self.header = self
            .rows
            .iter()
            .position(|r| r.number == row && !r.hidden)
            .ok_or("row")?;
        self.future.clear();
        self.past.clear();
        self.draft = Arc::new(Draft {
            width: self.original_width,
            ..Default::default()
        });
        Ok(())
    }
    pub fn dirty(&self) -> bool {
        !self.draft.changes.is_empty()
    }
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }
    pub fn uses(&self, id: &str) -> bool {
        self.past
            .iter()
            .chain(&self.future)
            .chain([&self.draft])
            .any(|d| {
                d.rules
                    .iter()
                    .any(|r| matches!(&r.step,Step::Extension{id:i,..} if i==id))
            })
    }
    pub fn undo(&mut self) -> Result<()> {
        let old = self.past.pop().ok_or("history")?;
        self.future.push(std::mem::replace(&mut self.draft, old));
        Ok(())
    }
    pub fn redo(&mut self) -> Result<()> {
        let next = self.future.pop().ok_or("history")?;
        self.past.push(std::mem::replace(&mut self.draft, next));
        Ok(())
    }
    pub fn cost(&self) -> usize {
        self.past
            .iter()
            .chain(&self.future)
            .chain([&self.draft])
            .map(|d| d.cost())
            .sum()
    }
    pub fn commit(&mut self, next: Draft) {
        self.commit_limited(next, MAX_HISTORY_BYTES)
    }
    pub(crate) fn commit_limited(&mut self, next: Draft, remaining: usize) {
        let limit = remaining.min(MAX_HISTORY_BYTES);
        self.future.clear();
        self.past
            .push(std::mem::replace(&mut self.draft, Arc::new(next)));
        while self.past.len() > 1 && (self.cost() > limit || self.past.len() > 40) {
            self.past.remove(0);
        }
    }
    pub fn source(&self, r: usize, c: usize) -> &str {
        self.rows[r]
            .cells
            .get(c)
            .map(|c| c.text.as_str())
            .unwrap_or_default()
    }
    pub fn text<'a>(&'a self, d: &'a Draft, r: usize, c: usize) -> &'a str {
        d.changes
            .get(&(r, c))
            .map_or_else(|| self.source(r, c), |v| &v.text)
    }
    pub fn numeric(&self, d: &Draft, r: usize, c: usize) -> bool {
        d.changes.get(&(r, c)).map_or_else(
            || self.rows[r].cells.get(c).is_some_and(|v| v.numeric),
            |v| v.numeric,
        )
    }
    pub fn locked(&self, r: usize, c: usize) -> bool {
        let row = &self.rows[r];
        self.protected
            || row.hidden
            || self.hidden_cols[c]
            || row.cells.get(c).is_some_and(|v| v.suspect)
            || self
                .merged
                .iter()
                .any(|&(l, t, right, b)| l <= c && c <= right && t <= row.number && row.number <= b)
    }
    fn write(&self, d: &mut Draft, r: usize, c: usize, val: Entry) -> Result<()> {
        if c >= d.width
            || c >= MAX_COLS
            || r >= self.rows.len()
            || r < self.header
            || !visible(&val.text, 4096)
        {
            return Err("invalid");
        }
        if self.locked(r, c) {
            return Err("locked");
        }
        if let Some(old) = d.changes.remove(&(r, c)) {
            d.bytes -= old.text.len()
        }
        let same = self.source(r, c) == val.text
            && self.rows[r]
                .cells
                .get(c)
                .is_some_and(|v| v.numeric == val.numeric);
        if !same && !(self.source(r, c).is_empty() && val.text.is_empty()) {
            d.bytes += val.text.len();
            if d.bytes > MAX_EDIT_BYTES || d.changes.len() >= MAX_EDITS {
                return Err("tooBig");
            }
            d.changes.insert((r, c), val);
        }
        Ok(())
    }
    pub fn name_at<'a>(&'a self, d: &'a Draft, c: usize) -> &'a str {
        self.text(d, self.header, c).trim()
    }
    pub fn names(&self, d: &Draft) -> Vec<String> {
        (0..d.width)
            .map(|c| {
                if self.hidden_cols[c] || self.rows[self.header].hidden {
                    String::new()
                } else {
                    self.name_at(d, c).into()
                }
            })
            .collect()
    }
    pub fn lookup(&self, d: &Draft, name: &str) -> Result<usize> {
        let s = name.trim();
        if let Some(key) = s.strip_prefix('@') {
            return column(key)
                .filter(|c| *c < d.width && !self.hidden_cols[*c])
                .ok_or("column");
        }
        if s.is_empty() {
            return Err("column");
        }
        let mut options = (0..d.width)
            .filter(|&i| !self.hidden_cols[i] && self.name_at(d, i).eq_ignore_ascii_case(s));
        let c = options.next().ok_or("column")?;
        if options.next().is_some() {
            Err("ambiguous")
        } else {
            Ok(c)
        }
    }
    /// For availability hints, copy only draft headers, never cells from the data area.
    pub(crate) fn headers(&self) -> Draft {
        let mut d = Draft {
            width: self.draft.width,
            ..Draft::default()
        };
        for (&at, v) in self
            .draft
            .changes
            .range((self.header, 0)..=(self.header, MAX_COLS))
        {
            d.bytes += v.text.len();
            d.changes.insert(at, v.clone());
        }
        d
    }
    pub(crate) fn new_column(&self, d: &mut Draft, name: &str) -> Result<usize> {
        if self.lookup(d, name) != Err("column") || name.trim().starts_with('@') {
            return Err("existing");
        }
        self.target(d, name, true)
    }
    fn target(&self, d: &mut Draft, name: &str, create: bool) -> Result<usize> {
        match self.lookup(d, name) {
            Err("column") if create && !name.trim().starts_with('@') => {
                if d.width >= MAX_COLS {
                    return Err("tooBig");
                }
                if (0..d.width).any(|c| self.name_at(d, c).eq_ignore_ascii_case(name.trim())) {
                    return Err("locked");
                }
                let col = d.width;
                d.width += 1;
                self.write(d, self.header, col, Entry::plain(name.trim()))?;
                Ok(col)
            }
            other => other,
        }
    }
    pub fn preview(
        &self,
        plan: &Plan,
        reg: &Registry,
        stop: &impl Fn() -> bool,
        at: &mut Option<String>,
    ) -> Result<Draft> {
        self.preview_turn(plan, reg, false, stop, at)
    }
    pub(crate) fn preview_turn(
        &self,
        plan: &Plan,
        reg: &Registry,
        correct: bool,
        stop: &impl Fn() -> bool,
        at: &mut Option<String>,
    ) -> Result<Draft> {
        plan.validate()?;
        *at = None;
        if self.protected || self.rows[self.header].hidden {
            return Err("locked");
        }
        if self.header + 1 >= self.rows.len() {
            return Err("empty");
        }
        // Re-run a corrected operation from its original input, so a "fill
        // missing" correction never touches values supplied by the user.
        let mut d = if correct {
            let depth = self.draft.corrections + 1;
            let base = self.past.len().checked_sub(depth).ok_or("context")?;
            let mut d = (*self.past[base]).clone();
            d.corrections = depth;
            d
        } else {
            let mut d = (*self.draft).clone();
            d.corrections = 0;
            d
        };
        d.target_cell = None;
        let mut evaluator = evaluate::Evaluator::new(self, reg, stop, at);
        for step in &plan.steps {
            if stop() {
                return Err("cancelled");
            }
            evaluator.step(&mut d, step)?;
        }
        if d.changes == self.draft.changes && d.rules == self.draft.rules {
            return Err("unchanged");
        }
        d.steps = plan.steps.clone();
        Ok(d)
    }
    /// Only materialize the currently requested diff page. Row destinations
    /// count visible data records, not physical Excel rows or hidden rows.
    pub fn review(&self, cursor: usize) -> Value {
        const PER_PAGE: usize = 12;
        let d = &self.draft;
        let count = d.changes.len();
        let start = (cursor.min(count.saturating_sub(1)) / PER_PAGE) * PER_PAGE;
        let mut seen = 0;
        let mut next_row = self.header + 1;
        let mut lines = Vec::with_capacity(PER_PAGE);
        for (&(r, c), value) in d.changes.iter().skip(start).take(PER_PAGE) {
            while next_row < r {
                if !self.rows[next_row].hidden {
                    seen += 1
                }
                next_row += 1;
            }
            let key = letters(c);
            lines.push(json!({
                "address": format!("{}{}",key,self.rows[r].number),
                "index":seen, "header":r==self.header, "column":key,
                "name":self.name_at(d,c), "before":self.source(r,c), "after":value.text
            }));
        }
        let history = self
            .past
            .iter()
            .rev()
            .filter(|p| !p.steps.is_empty())
            .take(5)
            .map(|p| &p.steps)
            .collect::<Vec<_>>();
        json!({"start":start,"pageSize":PER_PAGE,"count":count,"lines":lines,"earlier":history})
    }

    /// Locate one real record within the filtered pager. Row numbers on disk
    /// need not be consecutive, and a workbook can have hidden rows/columns.
    pub(crate) fn locate(&self, r: usize, c: usize, changed: bool) -> Option<(usize, String)> {
        if r <= self.header
            || r >= self.rows.len()
            || c >= self.draft.width
            || self.hidden_cols[c]
            || self.rows[r].hidden
        {
            return None;
        }
        let shown = |i: usize| {
            !self.rows[i].hidden
                && (!changed
                    || self
                        .draft
                        .changes
                        .range((i, 0)..=(i, MAX_COLS))
                        .next()
                        .is_some())
        };
        if !shown(r) {
            return None;
        }
        let index = (self.header + 1..r).filter(|&i| shown(i)).count();
        Some((index, format!("{}{}", letters(c), self.rows[r].number)))
    }
    pub fn snapshot(&self, start: usize, changed: bool) -> Value {
        let d = &self.draft;
        let header = self.rows[self.header].number;
        let columns=(0..d.width).filter(|c|!self.hidden_cols[*c]).map(|c|{
            let title=if self.rows[self.header].hidden{""}else{self.name_at(d,c)};
            json!({"key":letters(c),"name":title,"computed":d.derived(c),"added":c>=self.original_width})
        }).collect::<Vec<_>>();
        let available = self
            .rows
            .iter()
            .enumerate()
            .skip(self.header + 1)
            .filter(|(r, row)| {
                !row.hidden
                    && (!changed || d.changes.range((*r, 0)..=(*r, MAX_COLS)).next().is_some())
            })
            .map(|(r, _)| r)
            .collect::<Vec<_>>();
        let size = (1200 / d.width.max(1)).clamp(8, 50);
        let start = (start / size * size).min(available.len().saturating_sub(1) / size * size);
        let rows=available.iter().skip(start).take(size).map(|&r|{
            let cells=(0..d.width).filter(|c|!self.hidden_cols[*c]).map(|c|{
                let text=self.text(d,r,c);
                let previous=d.changes.get(&(r,c)).map(|_|self.source(r,c));
                let mut result=json!({"text":text,"before":previous,"locked":self.locked(r,c)||d.derived(c),"num":self.numeric(d,r,c)});
                if self.cached && self.rows[r].cells.get(c).is_some_and(|v|v.formula) {
                    result["cached"]=json!(true);
                }
                result
            }).collect::<Vec<_>>();
            json!({"n":self.rows[r].number,"cells":cells})
        }).collect::<Vec<_>>();
        let hidden = self.rows.iter().filter(|r| r.hidden).count()
            + self.hidden_cols.iter().filter(|&&c| c).count();
        json!({"header":header,"cols":columns,"rows":rows,"start":start,"pageSize":size,"total":available.len(),
            "hidden":hidden,"cached":self.cached,"locked":self.protected,"changed":d.changes.len(),"undo":self.can_undo(),"redo":self.can_redo(),
            "correction":d.corrections>0, "steps":d.steps,"rules":d.rules.iter().map(|r|&r.step).collect::<Vec<_>>()})
    }
}
