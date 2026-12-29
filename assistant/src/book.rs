//! Open a bounded, user-selected snapshot. Save only after a complete re-read
//! of the exported archive. Input and output paths never reach the planner.
mod fresh;
mod links;
mod ooxml;
mod practice;
mod save;
mod text;
use super::{Result, grid::Grid};
pub use save::{read_file, save_new};
use sha2::{Digest, Sha256};
use snapling::inventory::{self, MAX_BYTES};
use std::path::{Path, PathBuf};
pub use text::{EncodedTable, Input};
const BAD: &str = "workbook";
const BIG: &str = "tooBig";

// Keep new result headers readable in both fresh and existing workbooks.
// Sample only a bounded number of visible rows, never size from hidden data.
fn column_width(grid: &Grid, c: usize) -> u32 {
    let size = |v: &str| {
        v.chars()
            .take(48)
            .map(|ch| if ch.is_ascii() { 1 } else { 2 })
            .sum::<u32>()
    };
    let name = grid.name_at(&grid.draft, c);
    let widest = (grid.header + 1..grid.rows.len())
        .take(300)
        .filter(|&r| !grid.rows[r].hidden)
        .map(|r| size(grid.text(&grid.draft, r, c)))
        .max()
        .unwrap_or(0);
    (size(name).max(widest) + 5).clamp(13, 48)
}

pub struct Book {
    pub sheets: Vec<Grid>,
    pub index: usize,
    pub name: String,
    pub path: Option<PathBuf>,
    source: Option<Vec<u8>>,
    copy_only: bool,
    pub(crate) sample: bool,
    pub digest: Option<[u8; 32]>,
}
impl Book {
    pub fn open(path: &Path) -> Result<Self> {
        match Self::begin(path)? {
            Input::Ready(book) => Ok(book),
            Input::Choose(_) => Err("encoding"),
        }
    }
    pub fn begin(path: &Path) -> Result<Input> {
        let is_xlsx = match path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "xlsx" => true,
            "csv" | "tsv" => false,
            _ => return Err("format"),
        };
        let raw = read_file(path, MAX_BYTES)?;
        let digest = Sha256::digest(&raw).into();
        let mut book = if is_xlsx {
            Self::xlsx(raw)?
        } else {
            match text::unicode(&raw)? {
                Some(decoded) => Self::text(&decoded)?,
                None => {
                    return Ok(Input::Choose(EncodedTable {
                        bytes: raw,
                        path: path.to_path_buf(),
                    }));
                }
            }
        };
        book.identify(path, digest)?;
        Ok(Input::Ready(book))
    }
    fn identify(&mut self, path: &Path, digest: [u8; 32]) -> Result<()> {
        self.name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("format")?
            .to_owned();
        self.path = Some(path.to_owned());
        self.digest = Some(digest);
        Ok(())
    }

    /// Only the built-in exercise may suggest arbitrary demo prices.
    pub fn sample(lang: usize) -> Result<Self> {
        let mut book = Self::text(crate::intent::DEMO.get(lang).ok_or("invalid")?)?;
        book.sample = true;
        Ok(book)
    }

    pub fn text(input: &str) -> Result<Self> {
        let mut sheet = inventory::read_delimited(input).map_err(|_| "format")?;
        sheet.name = "Sheet1".into();
        let mut grid = Grid::new(sheet);
        // Avoid guessing identifiers, e.g. 00013 and long shipping numbers.
        for (i, row) in grid.rows.iter_mut().enumerate() {
            if i <= grid.header {
                continue;
            }
            for c in &mut row.cells {
                c.numeric = super::compute::ordinary_number(&c.text)
            }
        }
        Self::create(vec![grid], None)
    }
    pub fn xlsx(raw: Vec<u8>) -> Result<Self> {
        ooxml::preflight(&raw)?;
        let sheets = inventory::read_sheets(&raw)
            .map_err(|_| BAD)?
            .into_iter()
            .map(Grid::new)
            .collect::<Vec<_>>();
        let mut book = Self::create(sheets, Some(raw))?;
        ooxml::inspect(book.source.as_deref().ok_or(BAD)?, &mut book.sheets)?;
        Ok(book)
    }
    fn create(sheets: Vec<Grid>, source: Option<Vec<u8>>) -> Result<Self> {
        let index = sheets
            .iter()
            .position(|s| s.rows.iter().any(|r| !r.hidden))
            .ok_or("empty")?;
        if sheets
            .iter()
            .map(|s| s.rows.len() * s.draft.width)
            .sum::<usize>()
            > 1_000_000
            || sheets
                .iter()
                .flat_map(|s| &s.rows)
                .any(|r| r.cells.iter().any(|x| x.text.len() > 8192))
        {
            return Err(BIG);
        }
        Ok(Self {
            sheets,
            index,
            name: String::new(),
            path: None,
            source,
            copy_only: false,
            sample: false,
            digest: None,
        })
    }
    pub fn grid(&self) -> &Grid {
        &self.sheets[self.index]
    }
    pub fn grid_mut(&mut self) -> &mut Grid {
        &mut self.sheets[self.index]
    }
    pub fn changed(&self) -> usize {
        self.sheets.iter().map(|g| g.draft.changes.len()).sum()
    }
    pub fn restrict_to_copy(&mut self) {
        self.copy_only = true;
    }
    pub fn is_sample(&self) -> bool {
        self.sample
    }
    pub fn copy_only(&self) -> bool {
        self.copy_only
    }
    pub fn can_replace(&self) -> bool {
        !self.copy_only && self.path.is_some() && self.source.is_some()
    }
    pub fn export(&self) -> Result<Vec<u8>> {
        self.checked_copy(false)
    }
    /// Explicit copy-only action. The in-place writer and ordinary copies
    /// never turn calculated results into new formulas.
    pub fn export_linked(&self) -> Result<Vec<u8>> {
        if self.formula_columns() == 0 {
            return Err("formulaInput");
        }
        self.checked_copy(true)
    }
    fn checked_copy(&self, linked: bool) -> Result<Vec<u8>> {
        let bytes = match self.source.as_ref() {
            Some(source) => ooxml::patch(source, &self.sheets, linked)?,
            None => fresh::create(&self.sheets, linked)?,
        };
        if bytes.len() > MAX_BYTES {
            return Err(BIG);
        }
        let parsed = inventory::read_sheets(&bytes).map_err(|_| "verify")?;
        if parsed.len() != self.sheets.len() {
            return Err("verify");
        }
        for (expected, actual) in self.sheets.iter().zip(parsed) {
            if actual.name != expected.name {
                return Err("verify");
            }
            let (_, lines) = actual.into_records();
            let live: Vec<usize> = if linked {
                expected.draft.live_rules().map(|(c, _)| c).collect()
            } else {
                vec![]
            };
            // Validate all original and edited positions, including skipped rows.
            for (r, row) in expected.rows.iter().enumerate() {
                let current = lines
                    .binary_search_by_key(&row.number, |x| x.number)
                    .ok()
                    .map(|i| &lines[i]);
                for c in 0..expected.draft.width {
                    let cell = current.and_then(|row| row.cells.get(c));
                    let formula = row.cells.get(c).is_some_and(|v| v.formula)
                        || (r > expected.header && !row.hidden && live.contains(&c));
                    if cell.is_some_and(|v| v.formula) != formula {
                        return Err("verify");
                    }
                    let new = cell.map(|v| v.text.as_str()).unwrap_or("");
                    let want = expected.text(&expected.draft, r, c);
                    let equal = new == want
                        || (expected.numeric(&expected.draft, r, c)
                            && super::compute::decimal(new).is_ok()
                            && super::compute::decimal(new) == super::compute::decimal(want));
                    if !equal {
                        return Err("verify");
                    }
                }
            }
        }
        Ok(bytes)
    }
}
