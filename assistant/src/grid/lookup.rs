//! Exact, blank-only matching. A proposed sheet remains private to the
//! session until confirmed. Only a short page of evidence reaches the UI.
use super::{Draft, Entry, Grid, Registry, Result, Step, evaluate::Evaluator, letters, visible};
use crate::{book::Book, compute::ordinary_number};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};

const LIMIT: usize = 120_000;
const PAGE: usize = 8;
const UNAVAILABLE: &str = "lookupUnavailable";

struct Item {
    row: usize,
    column: usize,
    source: Option<(usize, usize)>,
    reason: &'static str,
}

pub(crate) struct Preview {
    pub(crate) draft: Draft,
    source: usize,
    key: usize,
    found: Vec<Item>,
    skipped: Vec<Item>,
    kept: usize,
    recalculated: usize,
}

fn checkpoint(stop: &impl Fn() -> bool) -> Result<()> {
    if stop() { Err("cancelled") } else { Ok(()) }
}
fn available(g: &Grid) -> bool {
    !g.protected && !g.rows[g.header].hidden && g.rows.len() > g.header + 1
}
fn safe_header(g: &Grid, name: &str) -> Result<usize> {
    if !crate::action::valid_name(name) || name.trim().starts_with('@') {
        return Err("column");
    }
    let c = g.lookup(&g.draft, name)?;
    if g.locked(g.header, c) || g.draft.derived(c) {
        return Err("locked");
    }
    Ok(c)
}
fn exact(g: &Grid, row: usize, col: usize) -> Option<(&str, bool)> {
    if g.locked(row, col) {
        return None;
    }
    let s = g.text(&g.draft, row, col);
    let numeric = g.numeric(&g.draft, row, col);
    (!s.trim().is_empty() && visible(s, 4096) && (!numeric || ordinary_number(s)))
        .then_some((s, numeric))
}

/// Visible, eligible shared headers only. Counts are computed once for the
/// active sheet on explicit request, not on every render or model turn.
pub(crate) fn choices(book: &Book, stop: &impl Fn() -> bool) -> Result<Value> {
    let g = book.grid();
    if !available(g) {
        return Err(UNAVAILABLE);
    }
    let mut targets = Vec::new();
    for c in 0..g.draft.width {
        let name = g.name_at(&g.draft, c);
        if safe_header(g, name) != Ok(c) {
            continue;
        }
        let mut blanks = 0;
        for row in g.header + 1..g.rows.len() {
            if row.is_multiple_of(256) {
                checkpoint(stop)?
            }
            if !g.rows[row].hidden && g.text(&g.draft, row, c).is_empty() && !g.locked(row, c) {
                blanks += 1;
            }
        }
        targets.push((name, blanks));
    }
    let mut choices = Vec::new();
    for (i, sheet) in book.sheets.iter().enumerate() {
        checkpoint(stop)?;
        if i == book.index || !available(sheet) || !crate::action::valid_name(&sheet.name) {
            continue;
        }
        let fields = targets
            .iter()
            .filter(|(name, _)| safe_header(sheet, name).is_ok())
            .map(|(name, blanks)| json!({"name":name,"blanks":blanks}))
            .collect::<Vec<_>>();
        if fields.len() >= 2 && fields.iter().any(|f| f["blanks"] != 0) {
            choices.push(json!({"name":sheet.name,"fields":fields}));
        }
    }
    if choices.is_empty() {
        return Err(UNAVAILABLE);
    }
    Ok(json!({"lookupSources":choices}))
}

pub(crate) struct Mapping {
    source: usize,
    key: usize,
    foreign: usize,
    pairs: Vec<(usize, usize)>,
}
/// Checking the header contract must not access any data rows.
pub(crate) fn resolve(book: &Book, step: &Step) -> Result<Mapping> {
    step.validate()?;
    let Step::Lookup {
        sheet,
        key,
        columns,
    } = step
    else {
        return Err("invalid");
    };
    let g = book.grid();
    let mut sources = book
        .sheets
        .iter()
        .enumerate()
        .filter(|(_, s)| s.name.eq_ignore_ascii_case(sheet));
    let (source, other) = sources.next().ok_or("unknownSheet")?;
    if sources.next().is_some() || source == book.index || !available(g) || !available(other) {
        return Err(UNAVAILABLE);
    }
    let k = safe_header(g, key)?;
    let foreign = safe_header(other, key)?;
    let mut pairs = columns
        .iter()
        .map(|n| Ok((safe_header(g, n)?, safe_header(other, n)?)))
        .collect::<Result<Vec<_>>>()?;
    pairs.sort_unstable();
    Ok(Mapping {
        source,
        key: k,
        foreign,
        pairs,
    })
}

/// Do not advertise a join merely because two sheets exist.
pub(crate) fn compatible(book: &Book) -> bool {
    if book.sheets.len() < 2 || !available(book.grid()) {
        return false;
    }
    let eligible = |g: &Grid| {
        let mut headers = HashMap::new();
        for c in 0..g.draft.width {
            let name = g.name_at(&g.draft, c);
            if !g.hidden_cols[c] && !name.trim().starts_with('@') && crate::action::valid_name(name)
            {
                let safe = !g.locked(g.header, c) && !g.draft.derived(c);
                headers
                    .entry(name.to_ascii_lowercase())
                    .and_modify(|ok| *ok = false)
                    .or_insert(safe);
            }
        }
        headers
    };
    let headers = eligible(book.grid());
    book.sheets.iter().enumerate().any(|(i, g)| {
        i != book.index
            && available(g)
            && eligible(g)
                .into_iter()
                .filter(|(n, ok)| *ok && headers.get(n) == Some(&true))
                .take(2)
                .count()
                > 1
    })
}

impl Preview {
    pub(crate) fn prepare(
        book: &Book,
        step: &Step,
        reg: &Registry,
        stop: &impl Fn() -> bool,
        at: &mut Option<String>,
    ) -> Result<Self> {
        let Mapping {
            source,
            key: k,
            foreign,
            pairs,
        } = resolve(book, step)?;
        let g = book.grid();
        let other = &book.sheets[source];
        let mut index = HashMap::<(&str, bool), Option<usize>>::new();
        for r in other.header + 1..other.rows.len() {
            if r.is_multiple_of(128) {
                checkpoint(stop)?
            }
            if let Some(value) = exact(other, r, foreign) {
                // Even identical rows with the same key are ambiguous.
                index
                    .entry(value)
                    .and_modify(|v| *v = None)
                    .or_insert(Some(r));
            }
        }

        let mut draft = (*g.draft).clone();
        draft.corrections = 0;
        draft.target_cell = None;
        draft.steps = vec![step.clone()];
        let mut found = Vec::new();
        let mut skipped = Vec::new();
        let mut kept = 0;
        let mut changed = BTreeSet::new();
        for r in g.header + 1..g.rows.len() {
            if r.is_multiple_of(128) {
                checkpoint(stop)?
            }
            if g.rows[r].hidden {
                continue;
            }
            let match_row = exact(g, r, k)
                .ok_or("lookupKey")
                .and_then(|id| index.get(&id).ok_or("lookupMissing"))
                .and_then(|row| row.ok_or("lookupDuplicate"));
            for &(c, from) in &pairs {
                // A space can be intentional. This action only fills
                // truly empty cells, never replacing an existing literal.
                if !g.text(&g.draft, r, c).is_empty() {
                    kept += 1;
                    continue;
                }
                if found.len() + skipped.len() >= LIMIT {
                    return Err("tooBig");
                }
                let accept = if g.locked(r, c) {
                    Err("lookupLocked")
                } else {
                    match_row.and_then(|s| {
                        let (text, numeric) = exact(other, s, from).ok_or("lookupNoValue")?;
                        Ok((
                            s,
                            Entry {
                                text: text.into(),
                                numeric,
                            },
                        ))
                    })
                };
                match accept {
                    Ok((src, value)) => {
                        g.write(&mut draft, r, c, value)?;
                        draft.target_cell.get_or_insert((r, c));
                        changed.insert(c);
                        found.push(Item {
                            row: r,
                            column: c,
                            source: Some((src, from)),
                            reason: "",
                        });
                    }
                    Err(reason) => skipped.push(Item {
                        row: r,
                        column: c,
                        source: None,
                        reason,
                    }),
                }
            }
        }
        checkpoint(stop)?;
        if found.is_empty() && skipped.is_empty() {
            return Err("lookupFull");
        }
        let mut recalculated = 0;
        if !changed.is_empty() && !draft.rules.is_empty() {
            Evaluator::new(g, reg, stop, at).recalculate(&mut draft, changed)?;
            for rule in &draft.rules {
                for r in g.header + 1..g.rows.len() {
                    if r.is_multiple_of(128) {
                        checkpoint(stop)?
                    }
                    if g.text(&draft, r, rule.out) != g.text(&g.draft, r, rule.out) {
                        recalculated += 1;
                    }
                }
            }
        }
        checkpoint(stop)?;
        Ok(Self {
            draft,
            source,
            key: k,
            found,
            skipped,
            kept,
            recalculated,
        })
    }
    pub(crate) fn can_apply(&self) -> bool {
        !self.found.is_empty()
    }
    pub(crate) fn receipt(&self, book: &Book) -> Value {
        let first = self
            .skipped
            .first()
            .and_then(|item| book.grid().locate(item.row, item.column, false))
            .map(|(index, cell)| json!({"index":index,"cell":cell}));
        json!({"filled":self.found.len(),"skipped":self.skipped.len(),"first":first})
    }
    pub(crate) fn display(&self, book: &Book, skipped: bool, start: usize) -> Value {
        let g = book.grid();
        let origin = &book.sheets[self.source];
        let show_skipped = self.found.is_empty() || (skipped && !self.skipped.is_empty());
        let items = if show_skipped {
            &self.skipped
        } else {
            &self.found
        };
        let start = start.min(items.len().saturating_sub(1)) / PAGE * PAGE;
        let lines: Vec<_> = items
            .iter()
            .skip(start)
            .take(PAGE)
            .map(|hit| {
                let (r, c) = (hit.row, hit.column);
                let key = exact(g, r, self.key).map(|(s, _)| s);
                let src = hit
                    .source
                    .map(|(row, col)| format!("{}{}", letters(col), origin.rows[row].number));
                json!({"cell":format!("{}{}",letters(c),g.rows[r].number),
                "field":g.name_at(&g.draft,c),"key":key,"source":src,
                "value":g.text(&self.draft,r,c),"reason":hit.reason})
            })
            .collect();
        json!({
            "sheet":origin.name,"target":g.name,"field":g.name_at(&g.draft,self.key),
            "fill":self.found.len(),"deferred":self.skipped.len(),"kept":self.kept,
            "recalculated":self.recalculated, "lines":lines,"skipped":show_skipped,
            "start":start,"total":items.len(),"size":PAGE
        })
    }
}
