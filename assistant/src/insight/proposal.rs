//! Stage the exact Rust-computed draft, including derived cells. Confirmation
//! consumes that same draft, never a reinterpreted model response or UI values.
use super::*;
use crate::grid::letters;
use std::collections::BTreeMap;

#[derive(Default)]
struct Delta {
    count: usize,
    example: Value,
}
fn summary(g: &Grid, d: &Draft, stop: &impl Fn() -> bool) -> Result<Value> {
    let mut columns: BTreeMap<usize, Delta> = BTreeMap::new();
    let mut count = 0;
    let before = &g.draft;
    let keys = before.changes.keys().chain(
        d.changes
            .keys()
            .filter(|key| !before.changes.contains_key(key)),
    );
    for (i, &(r, c)) in keys.enumerate() {
        if i.is_multiple_of(256) && stop() {
            return Err("cancelled");
        }
        if before.changes.get(&(r, c)) == d.changes.get(&(r, c)) {
            continue;
        }
        count += 1;
        let delta = columns.entry(c).or_default();
        delta.count += 1;
        if delta.example.is_null() || delta.example["header"] == true {
            let short = |s: &str| s.chars().take(160).collect::<String>();
            let a = g.text(before, r, c);
            let b = g.text(d, r, c);
            delta.example = json!({"header":r==g.header,"cell":format!("{}{}",letters(c),g.rows[r].number),
                "before":short(a),"after":short(b),"truncated":a.chars().count()>160||b.chars().count()>160});
        }
    }
    let items = columns
        .into_iter()
        .map(|(c, delta)| {
            json!({
                "name":g.name_at(d,c),"key":letters(c),"count":delta.count,"first":delta.example
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({"type":"proposal","count":count,"steps":d.steps,"items":items}))
}

impl Session {
    pub fn proposal_pending(&self) -> bool {
        self.insight.as_ref().is_some_and(|i| i.proposal.is_some())
    }

    pub(crate) fn preview_plan(
        &mut self,
        revision: u64,
        plan: &Plan,
        stop: &impl Fn() -> bool,
    ) -> Result<()> {
        self.check(revision)?;
        let grid = self.book.as_ref().ok_or("noBook")?.grid();
        let draft = grid.preview(plan, &self.registry, stop, &mut self.location)?;
        let view = summary(grid, &draft, stop)?;
        if stop() {
            return Err("cancelled");
        }
        self.advance();
        self.insight = Some(Insight {
            view,
            query: None,
            proposal: Some(draft),
        });
        Ok(())
    }

    pub fn apply_proposal(&mut self, revision: u64, stop: &impl Fn() -> bool) -> Result<Value> {
        self.check(revision)?;
        if stop() {
            return Err("cancelled");
        }
        let next = self
            .insight
            .as_mut()
            .and_then(|insight| insight.proposal.take())
            .ok_or("stale")?;
        self.commit_draft(next)?;
        Ok(json!({"applied":true}))
    }
}
