//! Read-only query execution. Both planners send a bounded expression, never
//! a number to display. Only this module can produce an answer from the grid.
use crate::{
    Result,
    action::valid_name,
    compute::{Expression, decimal},
    grid::{Grid, letters},
    visible,
};
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Stat {
    #[default]
    Sum,
    Average,
    Min,
    Max,
    Count,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Order {
    Asc,
    #[default]
    Desc,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Op {
    Eq,
    Ne,
    Gt,
    Ge,
    Lt,
    Le,
    Blank,
    Present,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Filter {
    pub column: String,
    pub op: Op,
    #[serde(default)]
    pub value: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Query {
    #[serde(default)]
    pub expression: String,
    #[serde(default)]
    pub stat: Stat,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_by: Option<String>,
    #[serde(default)]
    pub order: Order,
    #[serde(default = "top")]
    pub limit: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<Filter>,
}
const fn top() -> u8 {
    3
}

#[derive(Debug)]
struct Bucket {
    sum: Decimal,
    min: Decimal,
    max: Decimal,
    rows: usize,
    first: Option<(usize, usize, usize)>,
}
fn pretty(n: Decimal) -> String {
    n.round_dp_with_strategy(6, RoundingStrategy::MidpointAwayFromZero)
        .normalize()
        .to_string()
}
impl Bucket {
    fn new() -> Self {
        Self {
            sum: Decimal::ZERO,
            min: Decimal::MAX,
            max: Decimal::MIN,
            rows: 0,
            first: None,
        }
    }
    fn add(&mut self, n: Decimal) -> Result<()> {
        self.sum = self.sum.checked_add(n).ok_or("number")?;
        self.rows += 1;
        self.min = self.min.min(n);
        self.max = self.max.max(n);
        Ok(())
    }
    fn value(&self, stat: Stat) -> Decimal {
        match stat {
            Stat::Sum => self.sum,
            Stat::Min => self.min,
            Stat::Max => self.max,
            Stat::Average => self.sum / Decimal::from(self.rows.max(1)),
            Stat::Count => Decimal::from(self.rows),
        }
    }
}

// Currency-bearing amounts in different units may not be silently combined.
fn unit(raw: &str, seen: &mut Option<char>) -> Result<()> {
    let raw = raw.trim();
    let code = match raw.chars().next() {
        Some('￥' | '¥') => Some('¥'),
        Some(c @ ('$' | '€' | '£' | '₩')) => Some(c),
        _ if raw.ends_with('元') => Some('¥'),
        _ => None,
    };
    if let Some(code) = code {
        if seen.is_some_and(|s| s != code) {
            return Err("units");
        }
        *seen = Some(code);
    }
    Ok(())
}
fn field(g: &Grid, key: &str) -> Result<usize> {
    if !valid_name(key) {
        return Err("column");
    }
    g.lookup(&g.draft, key)
}
fn usable(g: &Grid, r: usize, c: usize) -> bool {
    !g.locked(r, c) && !g.rows[r].cells.get(c).is_some_and(|v| v.formula)
}
fn at(g: &Grid, index: usize, r: usize, c: usize) -> Value {
    json!({"index":index,"cell":format!("{}{}",letters(c),g.rows[r].number)})
}
impl Filter {
    fn check(&self, g: &Grid) -> Result<usize> {
        if !visible(&self.value, 256)
            || (matches!(self.op, Op::Blank | Op::Present) != self.value.is_empty())
        {
            return Err("invalid");
        }
        if matches!(self.op, Op::Gt | Op::Ge | Op::Lt | Op::Le) {
            decimal(&self.value)?;
        }
        field(g, &self.column)
    }
    fn allows(&self, text: &str, units: &mut Option<char>) -> Result<bool> {
        let v = text.trim();
        let expected = self.value.trim();
        match self.op {
            Op::Blank => Ok(v.is_empty()),
            Op::Present => Ok(!v.is_empty()),
            Op::Eq => Ok(v == expected),
            Op::Ne => Ok(v != expected),
            cmp => {
                unit(v, units)?;
                unit(expected, units)?;
                let (a, b) = (decimal(v)?, decimal(expected)?);
                Ok(match cmp {
                    Op::Gt => a > b,
                    Op::Ge => a >= b,
                    Op::Lt => a < b,
                    Op::Le => a <= b,
                    _ => unreachable!(),
                })
            }
        }
    }
}

impl Query {
    pub fn run(&self, g: &Grid, stop: &impl Fn() -> bool) -> Result<Value> {
        if g.protected || g.rows[g.header].hidden {
            return Err("locked");
        }
        if !(1..=10).contains(&self.limit)
            || !visible(&self.expression, 512)
            || ((self.stat == Stat::Count) != self.expression.is_empty())
        {
            return Err("expression");
        }
        let expr = if self.stat == Stat::Count {
            None
        } else {
            Some(Expression::new(&self.expression, |name| field(g, name))?)
        };
        let group = self
            .group_by
            .as_deref()
            .map(|key| field(g, key))
            .transpose()?;
        let filter = self.filter.as_ref().map(|test| test.check(g)).transpose()?;
        let values = expr.as_ref().map(|formula| &formula.refs);
        let mut groups: BTreeMap<&str, Bucket> = BTreeMap::new();
        let mut total = Bucket::new();
        let mut omitted = 0usize;
        let mut filtered = 0usize;
        let mut first = Value::Null;
        let mut units = None;
        let mut filter_units = None;
        let mut visible_rows = 0;
        let mut omit = |r, i, c| {
            omitted += 1;
            if first.is_null() {
                first = at(g, i, r, c);
            }
        };
        // Group names borrow the grid. No copy of the workbook, no per-cell
        // result list. Only the requested top groups leave this scope.
        for (r, row) in g.rows.iter().enumerate().skip(g.header + 1) {
            if r.is_multiple_of(128) && stop() {
                return Err("cancelled");
            }
            if row.hidden {
                continue;
            }
            let i = visible_rows;
            visible_rows += 1;
            let read = |c| g.text(&g.draft, r, c);
            if let (Some(c), Some(test)) = (filter, &self.filter) {
                if !usable(g, r, c) {
                    omit(r, i, c);
                    continue;
                }
                match test.allows(read(c), &mut filter_units) {
                    Ok(false) => {
                        filtered += 1;
                        continue;
                    }
                    Ok(true) => (),
                    Err("number") => {
                        omit(r, i, c);
                        continue;
                    }
                    Err(e) => return Err(e),
                }
            }
            let key = if let Some(c) = group {
                let text = read(c).trim();
                if !usable(g, r, c) || text.is_empty() || !visible(text, 512) {
                    omit(r, i, c);
                    continue;
                }
                Some((text, c))
            } else {
                None
            };
            let n = if let (Some(formula), Some(cols)) = (&expr, values) {
                let mut trial = units;
                let mut failed = None;
                for &c in cols {
                    if !usable(g, r, c) || decimal(read(c)).is_err() {
                        failed = Some(c);
                        break;
                    }
                    unit(read(c), &mut trial)?;
                }
                if let Some(c) = failed {
                    omit(r, i, c);
                    continue;
                }
                units = trial;
                formula.eval(|c| decimal(read(c)))?
            } else {
                Decimal::ONE
            };
            total.add(n)?;
            if let Some((name, c)) = key {
                let bucket = groups.entry(name).or_insert_with(Bucket::new);
                if bucket.rows == 0 {
                    bucket.first = Some((i, r, c));
                }
                bucket.add(n)?;
            }
        }
        if stop() {
            return Err("cancelled");
        }
        if total.rows == 0 && (omitted > 0 || self.stat != Stat::Count) {
            return Err("noValues");
        }
        let mut ranked: Vec<_> = groups
            .into_iter()
            .map(|(name, b)| (name, b.value(self.stat), b))
            .collect();
        let order = self.order;
        let cap = usize::from(self.limit);
        let count = ranked.len();
        // Keep the first excluded item for tie detection. Only the small
        // visible prefix needs sorting, even with a distinct key per row.
        let compare = |a: &(&str, Decimal, Bucket), b: &(&str, Decimal, Bucket)| {
            let cmp = a.1.cmp(&b.1);
            (if order == Order::Asc {
                cmp
            } else {
                cmp.reverse()
            })
            .then(a.0.cmp(b.0))
        };
        if count > cap + 1 {
            ranked.select_nth_unstable_by(cap, compare);
            ranked.truncate(cap + 1);
        }
        ranked.sort_unstable_by(compare);
        let tied = ranked.len() > cap && ranked[cap - 1].1 == ranked[cap].1;
        let rows=ranked.iter().take(cap).map(|(name,n,b)|json!({"name":name,"value":pretty(*n),"rows":b.rows,"first":b.first.map(|(i,r,c)|at(g,i,r,c))})).collect::<Vec<_>>();
        if stop() {
            return Err("cancelled");
        }
        Ok(
            json!({"type":"query","spec":self,"value":pretty(total.value(self.stat)),
            "rows":total.rows,"omitted":omitted,"first":first,"filtered":filtered,
            "groups":count,"items":rows,"tied":tied,"unit":units}),
        )
    }
}
