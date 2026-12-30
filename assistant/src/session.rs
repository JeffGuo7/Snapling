//! One document across typing, dictation and manual edits. Only a successful
//! plan advances the revision. A late response cannot address the next book.
use crate::{Result, action::Plan, book::Book, grid::Draft, intent, registry::Registry};
use serde_json::{Value, json};
use std::sync::Arc;

#[derive(Default)]
pub struct Session {
    pub book: Option<Book>,
    pub registry: Registry,
    pub language: usize,
    pub revision: u64,
    pub location: Option<String>,
    target: Option<String>,
    pub(crate) insight: Option<crate::insight::Insight>,
    pub(crate) question: Option<crate::clarification::Question>,
    pub(crate) lookup: Option<crate::grid::lookup::Preview>,
    pub page: usize,
    pub changes_only: bool,
    saved: Vec<Arc<Draft>>,
    copied: bool,
}
impl Session {
    pub fn load(&mut self, book: Book) {
        self.saved = book.sheets.iter().map(|s| s.draft.clone()).collect();
        self.copied = false;
        self.book = Some(book);
        self.changes_only = false;
        self.page = 0;
        self.advance();
    }
    pub fn close(&mut self) {
        self.book = None;
        self.saved.clear();
        self.copied = false;
        self.advance();
    }
    pub fn document(&self) -> Result<&Book> {
        self.book.as_ref().ok_or("noBook")
    }
    pub fn unsaved(&self) -> bool {
        self.book.as_ref().is_some_and(|b| {
            b.sheets
                .iter()
                .zip(&self.saved)
                .any(|(g, s)| !Arc::ptr_eq(&g.draft, s) && g.draft.changes != s.changes)
        })
    }
    pub fn copied(&mut self) {
        if let Some(b) = &self.book {
            self.saved = b.sheets.iter().map(|s| s.draft.clone()).collect();
            self.copied = true;
        }
    }
    pub fn advance(&mut self) {
        self.revision += 1;
        self.location = None;
        self.target = None;
        self.insight = None;
        self.question = None;
        self.lookup = None;
    }
    pub fn check(&self, revision: u64) -> Result<()> {
        if revision == self.revision {
            Ok(())
        } else {
            Err("stale")
        }
    }
    /// Only used for a one-cell selection supplied by the user-picked Excel
    /// window. A missing/hidden address deliberately leaves no fallback cell.
    pub fn cursor(&mut self, row: u32, column: u32) -> Option<String> {
        let col = column.checked_sub(1)? as usize;
        let grid = self.book.as_ref()?.grid();
        let r = grid.rows.binary_search_by_key(&row, |x| x.number).ok()?;
        let (index, address) = grid.locate(r, col, self.changes_only)?;
        self.page = index;
        self.target = Some(address.clone());
        Some(address)
    }
    pub fn select(&mut self, index: usize) -> Result<()> {
        let b = self.book.as_mut().ok_or("noBook")?;
        if index >= b.sheets.len() {
            return Err("invalid");
        }
        b.index = index;
        self.page = 0;
        self.changes_only = false;
        self.advance();
        Ok(())
    }
    pub fn header(&mut self, row: u32) -> Result<()> {
        self.book
            .as_mut()
            .ok_or("noBook")?
            .grid_mut()
            .set_header(row)?;
        self.page = 0;
        self.advance();
        Ok(())
    }
    pub fn history(&mut self, undo: bool) -> Result<()> {
        let g = self.book.as_mut().ok_or("noBook")?.grid_mut();
        if undo {
            g.undo()?
        } else {
            g.redo()?
        }
        if !g.dirty() {
            self.changes_only = false;
        }
        self.advance();
        Ok(())
    }
    pub fn plan(&self, command: &str) -> Result<Plan> {
        intent::parse(
            command,
            self.document()?.grid(),
            &self.registry,
            self.language,
        )
    }
    pub fn perform(
        &mut self,
        revision: u64,
        plan: &Plan,
        cancel: &impl Fn() -> bool,
    ) -> Result<()> {
        self.perform_turn(revision, plan, false, cancel)
    }
    pub(crate) fn perform_turn(
        &mut self,
        revision: u64,
        plan: &Plan,
        correct: bool,
        cancel: &impl Fn() -> bool,
    ) -> Result<()> {
        self.check(revision)?;
        let book = self.book.as_mut().ok_or("noBook")?;
        let draft =
            book.grid()
                .preview_turn(plan, &self.registry, correct, cancel, &mut self.location)?;
        if cancel() {
            return Err("cancelled");
        }
        self.commit_draft(draft)
    }
    pub(crate) fn commit_draft(&mut self, draft: Draft) -> Result<()> {
        let book = self.book.as_mut().ok_or("noBook")?;
        let rest: usize = book
            .sheets
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != book.index)
            .map(|(_, s)| s.cost())
            .sum();
        // Charge the resulting history, not the current (evictable) undo
        // stack. Keep at least one undo for every successful transaction.
        let remaining = (64usize * 1024 * 1024).saturating_sub(rest);
        if book.grid().draft.cost() + draft.cost() > remaining {
            return Err("tooBig");
        }
        book.grid_mut().commit_limited(draft, remaining);
        if !book.grid().dirty() {
            self.changes_only = false
        }
        let target = book
            .grid()
            .draft
            .target_cell
            .and_then(|(r, c)| book.grid().locate(r, c, self.changes_only));
        self.advance();
        if let Some((index, cell)) = target {
            self.page = index;
            self.target = Some(cell);
        }
        Ok(())
    }
    pub fn remove(&mut self, id: &str) -> Result<()> {
        if self
            .book
            .as_ref()
            .is_some_and(|b| b.sheets.iter().any(|s| s.uses(id)))
        {
            return Err("pluginUsed");
        }
        if !self.registry.remove(id) {
            return Err("pluginMissing");
        }
        self.advance();
        Ok(())
    }
    pub fn snapshot(&self) -> Value {
        let doc=self.book.as_ref().map(|b|{
            let g=b.grid();
            let info=g.snapshot(self.page,self.changes_only);
            json!({"name":b.name,"sample":b.is_sample(),"sheet":b.index,"changed":b.changed(),"unsaved":self.unsaved(),
                "copySaved":self.copied && !self.unsaved(),"canReplace":b.can_replace(),"formulaColumns":b.formula_columns(),"copyOnly":b.copy_only(),
                "changesOnly":self.changes_only,
                "canMatch":crate::grid::lookup::compatible(b),
                "sheets":b.sheets.iter().map(|s|json!({"name":s.name,"changed":s.draft.changes.len()})).collect::<Vec<_>>(),
                "view":info,"suggestions":intent::suggestions(g,self.language,b.sample)})
        });
        json!({"insight":self.insight.as_ref().map(|a|a.display()), "question":self.question.as_ref().map(|q|q.display()),"target":self.target,"revision":self.revision,"lang":self.language,"doc":doc,"plugins":self.registry.contextual(self.language,self.book.as_ref())})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_changes_invalidate_late_turns_and_undo_marks_dirty() {
        let mut session = Session::default();
        session.load(Book::text(intent::DEMO[0]).unwrap());
        let p = session.plan("去掉空格").unwrap();
        let old = session.revision;
        session.load(Book::text(intent::DEMO[1]).unwrap());
        assert_eq!(session.perform(old, &p, &|| false), Err("stale"));
        assert!(!session.unsaved());
        session.perform(session.revision, &p, &|| false).unwrap();
        assert!(session.unsaved());
        session.copied();
        assert!(!session.unsaved());
        session.history(true).unwrap();
        assert!(session.unsaved());
        session.history(false).unwrap();
        assert!(!session.unsaved());
    }
}
