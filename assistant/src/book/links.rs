//! Explicit formula copies. The only writers use a typed arithmetic tree,
//! numeric literals and same-row cell references. Text stays text, including
//! plugin output, headers, labels and strings that look like Excel formulas.
use super::{BIG, Book, Grid, Result};
use crate::{
    action::Step,
    compute::{Expression, decimal, ordinary_number},
    grid::{Entry, letters},
};
use std::collections::{BTreeMap, BTreeSet};

const INVALID: &str = "formulaInput";
impl Book {
    /// A mixed linked/frozen graph would silently go stale after an Excel
    /// edit. Only offer this mode if every live rule has an Excel equivalent.
    pub fn formula_columns(&self) -> usize {
        let mut count = 0;
        for g in &self.sheets {
            for (_, step) in g.draft.live_rules() {
                if !matches!(step, Step::Calculate { .. } | Step::Shipping { .. }) {
                    return 0;
                }
                count += 1;
            }
        }
        count
    }
}

pub(super) struct Formula(String);
impl Formula {
    pub(super) fn text(&self) -> &str {
        &self.0
    }
}

#[derive(Default)]
pub(super) struct Links {
    header: u32,
    templates: BTreeMap<usize, String>,
    // Even a cell that already held the right number needs an <f> node.
    pub(super) same: BTreeMap<(usize, usize), Entry>,
}

impl Links {
    pub(super) fn new(g: &Grid, enabled: bool) -> Result<Self> {
        let mut links = Self::default();
        if !enabled {
            return Ok(links);
        }
        let d = &g.draft;
        links.header = g.rows[g.header].number;
        let mut columns = BTreeSet::new();
        let mut limit = 0usize;
        for (target, step) in d.live_rules() {
            let raw = match step {
                Step::Calculate { expression, .. } | Step::Shipping { expression, .. } => {
                    expression
                }
                _ => return Err(INVALID),
            };
            let expr = Expression::new(raw, |name| g.lookup(d, name))?;
            if expr.refs.contains(&target) {
                return Err(INVALID);
            }
            let mut body = expr.row_template()?;
            if let Step::Shipping {
                threshold, base, ..
            } = step
            {
                let threshold = decimal(threshold)?.normalize();
                let base = decimal(base)?.normalize();
                body = format!("IF({body}>={threshold},0,{base})");
            }
            let inputs = expr
                .refs
                .iter()
                .map(|&c| format!("{}#", letters(c)))
                .collect::<Vec<_>>()
                .join(",");
            // Stay blank if a future edit clears an input instead of silently
            // changing the meaning of a missing amount to zero.
            let code = format!(
                r#"IF(COUNT({inputs})={},ROUND({body},2),"")"#,
                expr.refs.len()
            );
            let max_len = code.len() + code.matches('#').count() * 6;
            if max_len > 4096 {
                return Err(INVALID);
            }
            limit += max_len;
            links.templates.insert(target, code);
            columns.extend(expr.refs);
            columns.insert(target);
        }
        if links.templates.is_empty() {
            return Ok(links);
        }
        let mut remaining = 12 * 1024 * 1024usize;
        let mut slots = 120_000usize;
        for r in g.header + 1..g.rows.len() {
            let row = &g.rows[r];
            if row.hidden {
                continue;
            }
            remaining = remaining.checked_sub(limit).ok_or(BIG)?;
            slots = slots.checked_sub(links.templates.len()).ok_or(BIG)?;
            for &c in &columns {
                if g.locked(r, c) || !g.numeric(d, r, c) || !ordinary_number(g.text(d, r, c)) {
                    return Err(INVALID);
                }
            }
            for &c in links.templates.keys() {
                if !d.changes.contains_key(&(r, c)) {
                    links.same.insert(
                        (r, c),
                        Entry {
                            text: g.text(d, r, c).to_owned(),
                            numeric: true,
                        },
                    );
                }
            }
        }
        Ok(links)
    }

    pub(super) fn at(&self, row: u32, column: usize) -> Option<Formula> {
        if row <= self.header {
            return None;
        }
        self.templates
            .get(&column)
            .map(|t| Formula(t.replace('#', &row.to_string())))
    }
}
