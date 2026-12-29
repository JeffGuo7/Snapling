use super::*;
use crate::compute::{Expression, decimal, fixed, rounded};
use crate::sandbox::Operator;
use rust_decimal::Decimal;
use std::collections::{BTreeSet, HashMap};

pub(super) struct Evaluator<'a, F> {
    grid: &'a Grid,
    registry: &'a Registry,
    stop: &'a F,
    at: &'a mut Option<String>,
    work: usize,
}
enum Compute {
    Math(Expression),
    Shipping(Expression, Decimal, Decimal),
    Duplicates(usize, String),
    Extension(usize, usize, Box<Operator>),
}
impl Compute {
    fn reads(&self, col: usize) -> bool {
        match self {
            Self::Math(e) | Self::Shipping(e, ..) => e.refs.contains(&col),
            Self::Duplicates(c, _) => *c == col,
            Self::Extension(a, b, _) => *a == col || *b == col,
        }
    }
}
impl<'a, F: Fn() -> bool> Evaluator<'a, F> {
    pub(super) fn new(
        grid: &'a Grid,
        registry: &'a Registry,
        stop: &'a F,
        at: &'a mut Option<String>,
    ) -> Self {
        Self {
            grid,
            registry,
            stop,
            at,
            work: 0,
        }
    }
    fn checkpoint(&mut self) -> Result<()> {
        self.work += 1;
        if self.work > 3_000_000 {
            return Err("tooBig");
        }
        if (self.stop)() {
            return Err("cancelled");
        }
        Ok(())
    }
    fn prepare(&self, d: &Draft, step: &Step) -> Result<Compute> {
        let lookup = |name: &str| self.grid.lookup(d, name);
        Ok(match step {
            Step::Calculate { expression, .. } => {
                Compute::Math(Expression::new(expression, lookup)?)
            }
            Step::Shipping {
                expression,
                threshold,
                base,
                ..
            } => {
                let (n, q) = (decimal(threshold)?, decimal(base)?);
                if n <= Decimal::ZERO || q < Decimal::ZERO {
                    return Err("number");
                }
                Compute::Shipping(Expression::new(expression, lookup)?, n, q)
            }
            Step::Duplicates { source, label, .. } => {
                Compute::Duplicates(lookup(source)?, label.clone())
            }
            Step::Extension { inputs, id, .. } => Compute::Extension(
                lookup(&inputs[0])?,
                lookup(&inputs[1])?,
                Box::new(self.registry.operator(id)?),
            ),
            _ => return Err("invalid"),
        })
    }
    pub(super) fn step(&mut self, d: &mut Draft, step: &Step) -> Result<()> {
        *self.at = None;
        if matches!(step, Step::Lookup { .. }) {
            // Joins have a dedicated preview plus consent boundary in Session.
            return Err("lookupReview");
        }
        let g = self.grid;
        let mut changed = BTreeSet::new();
        if step.derived() {
            let output = step.target().ok_or("column")?;
            let calculation = self.prepare(d, step)?;
            let c = g.target(d, output, true)?;
            // A self-adjustment is one change, never a compounding live rule.
            if calculation.reads(c) {
                if d.derived(c) || !matches!(step, Step::Calculate { .. }) {
                    return Err("cycle");
                }
                self.compute(d, c, calculation)?;
                changed.insert(c);
            } else {
                d.rules.retain(|r| r.out != c);
                if d.rules.len() >= MAX_RULES {
                    return Err("steps");
                }
                d.rules.push(Rule {
                    out: c,
                    step: step.clone(),
                });
                changed.insert(c);
            }
        } else {
            let columns: Vec<usize> = match step.target() {
                None => (0..d.width)
                    .filter(|&c| !g.hidden_cols[c] && !d.derived(c))
                    .collect(),
                Some(target) if matches!(step, Step::AddColumn { .. }) => {
                    vec![g.new_column(d, target)?]
                }
                Some(target) => vec![g.lookup(d, target)?],
            };
            for c in columns {
                if d.derived(c) {
                    return Err("computed");
                }
                let all = matches!(step, Step::Trim { column: None });
                if matches!(step, Step::Set { .. } | Step::Match { .. }) {
                    let (r, value) = match step {
                        Step::Set { row, value, .. } => (
                            g.rows
                                .binary_search_by_key(row, |v| v.number)
                                .map_err(|_| "row")?,
                            value,
                        ),
                        Step::Match {
                            key, equals, value, ..
                        } => {
                            let k = g.lookup(d, key)?;
                            let mut found = None;
                            for index in g.header + 1..g.rows.len() {
                                self.checkpoint()?;
                                if g.rows[index].hidden {
                                    continue;
                                }
                                if g.locked(index, k) {
                                    *self.at =
                                        Some(format!("{}{}", letters(k), g.rows[index].number));
                                    return Err("locked");
                                }
                                if g.text(d, index, k).trim() == equals.trim()
                                    && found.replace(index).is_some()
                                {
                                    return Err("multipleMatches");
                                }
                            }
                            (found.ok_or("noMatch")?, value)
                        }
                        _ => return Err("invalid"),
                    };
                    if r <= g.header || g.rows[r].hidden {
                        return Err("row");
                    }
                    self.write(d, r, c, Entry::input(value)?)?;
                    d.target_cell = Some((r, c));
                    changed.insert(c);
                    continue;
                }
                for r in g.header + 1..g.rows.len() {
                    self.checkpoint()?;
                    if g.rows[r].hidden || (all && g.locked(r, c)) {
                        continue;
                    }
                    let s = g.text(d, r, c);
                    let val = match step {
                        Step::Trim { .. } if s != s.trim() => Entry::plain(s.trim()),
                        Step::Replace { from, to, .. } if s.contains(from) => {
                            let result_len = s.len()
                                + s.matches(from).count() * to.len().saturating_sub(from.len());
                            if result_len > 4096 {
                                return Err("tooBig");
                            }
                            Entry::plain(&s.replace(from, to))
                        }
                        Step::Assign { value, .. } | Step::AddColumn { value, .. } => {
                            Entry::input(value)?
                        }
                        Step::Fill { value, .. } if s.trim().is_empty() => Entry::input(value)?,
                        _ => continue,
                    };
                    if val.text != s {
                        self.write(d, r, c, val)?;
                        changed.insert(c);
                    }
                }
            }
        }
        self.recalculate(d, changed)
    }

    pub(super) fn recalculate(
        &mut self,
        d: &mut Draft,
        mut changed: BTreeSet<usize>,
    ) -> Result<()> {
        *self.at = None;
        // Reorder by dependencies on every rule change. A chain is rejected
        // as a whole if it would make an existing result depend on itself.
        let mut pending = d
            .rules
            .iter()
            .map(|r| Ok((r.out, self.prepare(d, &r.step)?)))
            .collect::<Result<Vec<_>>>()?;
        while !pending.is_empty() {
            let index = pending
                .iter()
                .position(|(_, expr)| !pending.iter().any(|(i, _)| expr.reads(*i)))
                .ok_or("cycle")?;
            let (c, expression) = pending.remove(index);
            if changed.contains(&c) || changed.iter().any(|&i| expression.reads(i)) {
                self.compute(d, c, expression)?;
                changed.insert(c);
            }
        }
        *self.at = None;
        Ok(())
    }
    fn write(&mut self, d: &mut Draft, r: usize, c: usize, entry: Entry) -> Result<()> {
        self.grid.write(d, r, c, entry).inspect_err(|_| {
            *self.at = Some(format!("{}{}", letters(c), self.grid.rows[r].number));
        })
    }
    fn compute(&mut self, d: &mut Draft, out: usize, mut expr: Compute) -> Result<()> {
        let g = self.grid;
        let mut counts = HashMap::<String, u32>::new();
        if let Compute::Duplicates(col, _) = expr {
            for r in g.header + 1..g.rows.len() {
                self.checkpoint()?;
                if g.rows[r].hidden {
                    continue;
                }
                if g.locked(r, col) {
                    *self.at = Some(format!("{}{}", letters(col), g.rows[r].number));
                    return Err("locked");
                }
                let value = g.text(d, r, col).trim();
                if !value.is_empty() {
                    *counts.entry(value.to_owned()).or_default() += 1
                }
            }
        }
        for r in g.header + 1..g.rows.len() {
            self.checkpoint()?;
            if g.rows[r].hidden {
                continue;
            }
            let failed = std::cell::Cell::new(out);
            let read = |c: usize| {
                failed.set(c);
                if g.locked(r, c) {
                    return Err("locked");
                }
                let raw = g.text(d, r, c);
                if raw.trim().is_empty() {
                    return Err("missingValue");
                }
                decimal(raw)
            };
            let item = (|| -> Result<Entry> {
                let n = match &mut expr {
                    Compute::Math(e) => e.eval(read)?,
                    Compute::Shipping(e, threshold, base) => {
                        if e.eval(read)? >= *threshold {
                            Decimal::ZERO
                        } else {
                            *base
                        }
                    }
                    Compute::Duplicates(c, tag) => {
                        let repeated = counts
                            .get(g.text(d, r, *c).trim())
                            .copied()
                            .unwrap_or_default()
                            > 1;
                        return Ok(Entry::plain(if repeated { tag } else { "" }));
                    }
                    Compute::Extension(a, b, op) => {
                        Decimal::new(op.apply(fixed(read(*a)?)?, fixed(read(*b)?)?)?, 4)
                    }
                };
                Ok(Entry {
                    text: rounded(n, 2)?,
                    numeric: true,
                })
            })()
            .inspect_err(|_| {
                *self.at = Some(format!("{}{}", letters(failed.get()), g.rows[r].number));
            })?;
            self.write(d, r, out, item)?;
        }
        Ok(())
    }
}
