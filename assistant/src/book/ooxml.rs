//! Surgical XLSX edits. Only the selected cells and worksheet extents are
//! rewritten. Other ZIP members are copied as compressed data. No path from a
//! workbook is interpreted as a host path or fetched over the network.
use super::*;
use crate::grid::{Entry, letters};
use quick_xml::{
    Reader, XmlVersion,
    events::{BytesStart, Event},
};
use std::{
    collections::{BTreeMap, HashSet},
    fmt::Write,
    io::{Cursor, Read, Write as _},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const UNSAFE: &str = "unsafeBook";
const XML_MAX: usize = 64 * 1024 * 1024;
type Archive<'a> = ZipArchive<Cursor<&'a [u8]>>;
fn archive(data: &[u8]) -> Result<Archive<'_>> {
    if data.len() > MAX_BYTES {
        return Err(BIG);
    }
    ZipArchive::new(Cursor::new(data)).map_err(|_| BAD)
}
fn body(z: &mut Archive<'_>, path: &str) -> Result<String> {
    let mut f = z.by_name(path).map_err(|_| BAD)?;
    let mut s = String::new();
    let size = f.size();
    if size > XML_MAX as u64 {
        return Err(BIG);
    }
    (&mut f)
        .take(size + 1)
        .read_to_string(&mut s)
        .map_err(|_| BAD)?;
    if s.len() as u64 != size || s.contains("<!DOCTYPE") {
        return Err(BAD);
    }
    Ok(s)
}
pub(super) fn preflight(data: &[u8]) -> Result<()> {
    let mut z = archive(data)?;
    if z.len() > 2048 {
        return Err(BIG);
    }
    let mut names = HashSet::new();
    let mut total = 0u64;
    for i in 0..z.len() {
        let f = z.by_index(i).map_err(|_| BAD)?;
        total = total.saturating_add(f.size());
        if total > 160 * 1024 * 1024 {
            return Err(BIG);
        }
        let name = f.name().map_err(|_| BAD)?.to_ascii_lowercase();
        if !names.insert(name.clone())
            || f.encrypted()
            || f.is_symlink()
            || name.contains(['\\', ':', '\0'])
            || name.starts_with('/')
            || name.split('/').any(|s| s == "..")
            || name.contains("vbaproject")
            || name.starts_with("_xmlsignatures/")
            || name.starts_with("xl/externallinks/")
            || name.starts_with("xl/embeddings/")
            || name.starts_with("xl/activex/")
            || name.starts_with("xl/querytables/")
            || name.starts_with("xl/macrosheets/")
            || name == "xl/connections.xml"
        {
            return Err(UNSAFE);
        }
    }
    let types = body(&mut z, "[Content_Types].xml")?.to_ascii_lowercase();
    if !types.contains("spreadsheetml.sheet.main+xml")
        || types.contains("macroenabled")
        || types.contains("vbaproject")
    {
        return Err(UNSAFE);
    }
    Ok(())
}
fn attr(e: &BytesStart<'_>, key: &str) -> Result<Option<String>> {
    let a = e.try_get_attribute(key).map_err(|_| BAD)?;
    a.map(|v| {
        v.normalized_value(XmlVersion::Explicit1_0)
            .map(|n| n.into_owned())
            .map_err(|_| BAD)
    })
    .transpose()
}
fn pos(s: &str) -> Result<(usize, u32)> {
    let x = s.trim_start_matches('$');
    let n = x.bytes().take_while(u8::is_ascii_alphabetic).count();
    if !(1..=3).contains(&n) {
        return Err(BAD);
    }
    let c = x[..n].bytes().fold(0usize, |n, c| {
        n * 26 + usize::from(c.to_ascii_uppercase() - b'A') + 1
    });
    let r = x[n..]
        .trim_start_matches('$')
        .parse::<u32>()
        .map_err(|_| BAD)?;
    if c > 16384 || !(1..=1048576).contains(&r) {
        return Err(BAD);
    }
    Ok((c - 1, r))
}
fn rect(range: &str) -> Result<(usize, u32, usize, u32)> {
    let (lo, hi) = range.split_once(':').unwrap_or((range, range));
    let (left, top) = pos(lo)?;
    let (right, bottom) = pos(hi)?;
    if left > right || top > bottom {
        return Err(BAD);
    }
    Ok((left, top, right, bottom))
}
pub(super) fn inspect(data: &[u8], sheets: &mut [Grid]) -> Result<()> {
    let mut z = archive(data)?;
    for g in sheets {
        let source = body(&mut z, g.part.as_deref().ok_or(BAD)?)?;
        let mut reader = Reader::from_str(&source);
        loop {
            match reader.read_event().map_err(|_| BAD)? {
                Event::Eof => break,
                Event::Start(e) | Event::Empty(e) => match e.local_name().as_ref() {
                    "sheetProtection" => g.protected = true,
                    "autoFilter" => g.auto_filter = attr(&e, "ref")?,
                    "col" if matches!(attr(&e, "hidden")?.as_deref(), Some("1" | "true")) => {
                        let number = |key: &str| -> Result<usize> {
                            attr(&e, key)?.ok_or(BAD)?.parse().map_err(|_| BAD)
                        };
                        let lo = number("min")?;
                        let hi = number("max")?;
                        if lo == 0 || lo > hi {
                            return Err(BAD);
                        }
                        for c in lo..=hi.min(g.hidden_cols.len()) {
                            g.hidden_cols[c - 1] = true
                        }
                    }
                    "mergeCell" | "f" if attr(&e, "ref")?.is_some() => {
                        if g.merged.len() >= 512 {
                            g.protected = true;
                            break;
                        }
                        g.merged.push(rect(&attr(&e, "ref")?.ok_or(BAD)?)?)
                    }
                    "c" if attr(&e, "cm")?.is_some() || attr(&e, "vm")?.is_some() => {
                        if g.merged.len() >= 512 {
                            g.protected = true;
                            break;
                        }
                        g.merged.push(rect(&attr(&e, "r")?.ok_or(BAD)?)?)
                    }
                    _ => (),
                },
                _ => (),
            }
        }
    }
    Ok(())
}

pub(super) fn cell(
    out: &mut String,
    p: &str,
    address: &str,
    value: &str,
    number: bool,
    style: Option<u32>,
    formula: Option<super::links::Formula>,
) -> Result<()> {
    let _ = write!(out, "<{p}c r=\"{address}\"");
    if let Some(s) = style {
        let _ = write!(out, " s=\"{s}\"");
    }
    if formula.is_some() && (!number || value.is_empty()) {
        return Err("formulaInput");
    }
    if value.is_empty() {
        out.push_str("/>");
    } else if number {
        if !crate::compute::ordinary_number(value) {
            return Err("number");
        }
        out.push('>');
        if let Some(formula) = formula {
            let text = quick_xml::escape::partial_escape(formula.text());
            let _ = write!(out, "<{p}f>{text}</{p}f>");
        }
        let _ = write!(out, "<{p}v>{value}</{p}v></{p}c>");
    } else {
        if !crate::visible(value, 8192) {
            return Err("invalid");
        }
        let text = quick_xml::escape::partial_escape(value).replace('\r', "&#13;");
        let _ = write!(
            out,
            " t=\"inlineStr\"><{p}is><{p}t xml:space=\"preserve\">{text}</{p}t></{p}is></{p}c>"
        );
    }
    Ok(())
}
fn prefix(e: &BytesStart<'_>) -> Result<String> {
    let name = e.as_ref().split_whitespace().next().ok_or(BAD)?;
    Ok(name
        .split_once(':')
        .map(|(p, _)| format!("{p}:"))
        .unwrap_or_default())
}
fn alter(e: &BytesStart<'_>, props: &[(&str, String)], empty: bool) -> Result<String> {
    let mut tag = String::from("<");
    tag.push_str(e.name().as_ref());
    for item in e.attributes() {
        let a = item.map_err(|_| BAD)?;
        if props.iter().any(|(k, _)| *k == a.key.as_ref()) {
            continue;
        }
        tag.push(' ');
        tag.push_str(a.key.as_ref());
        tag.push_str("=\"");
        let val = &a.value;
        tag.push_str(&val.replace('"', "&quot;"));
        tag.push('"');
    }
    for (key, value) in props {
        let _ = write!(tag, " {key}=\"{value}\"");
    }
    tag.push_str(if empty { "/>" } else { ">" });
    Ok(tag)
}
fn splice(
    out: &mut String,
    s: &str,
    at: &mut usize,
    lo: usize,
    hi: usize,
    edit: &str,
) -> Result<()> {
    out.push_str(s.get(*at..lo).ok_or(BAD)?);
    out.push_str(edit);
    *at = hi;
    if out.len() > XML_MAX {
        return Err(BIG);
    }
    Ok(())
}
// Only extend a worksheet-wide filter when appending data. A partial
// filter, table, named range, print area, and each filter criterion remain
// independent of the new columns.
fn full_filter(g: &Grid) -> Option<(u32, u32)> {
    if g.draft.width <= g.original_width {
        return None;
    }
    let (l, t, r, b) = rect(g.auto_filter.as_deref()?).ok()?;
    (l == 0
        && r + 1 == g.original_width
        && t == g.rows[g.header].number
        && b == g.rows.last()?.number
        && b > t)
        .then_some((t, b))
}

fn filter_name(value: &str, sheets: &[Grid]) -> Option<String> {
    let (raw, range) = value.rsplit_once('!')?;
    let name = raw
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
        .map(|s| s.replace("''", "'"))
        .unwrap_or_else(|| raw.into());
    let g = sheets.iter().find(|g| g.name == name)?;
    let (top, bottom) = full_filter(g)?;
    if rect(range).ok()? != (0, top, g.original_width - 1, bottom) {
        return None;
    }
    Some(format!(
        "{raw}!$A${top}:${}${bottom}",
        letters(g.draft.width - 1)
    ))
}

fn recalc(s: &str, sheets: &[Grid], linked: bool) -> Result<String> {
    let mut reader = Reader::from_str(s);
    let mut out = String::new();
    let mut at = 0;
    loop {
        let lo = reader.buffer_position() as usize;
        let event = reader.read_event().map_err(|_| BAD)?;
        let empty = matches!(event, Event::Empty(_));
        match event {
            Event::Eof => break,
            Event::Start(e)
                if e.local_name().as_ref() == "definedName"
                    && attr(&e, "name")?.as_deref() == Some("_xlnm._FilterDatabase") =>
            {
                let range = reader.read_to_end(e.name()).map_err(|_| BAD)?;
                let (start, end) = (range.start as usize, range.end as usize);
                let raw = s.get(start..end).ok_or(BAD)?;
                if let Ok(text) = quick_xml::escape::unescape(raw)
                    && let Some(new_name) = filter_name(&text, sheets)
                {
                    splice(
                        &mut out,
                        s,
                        &mut at,
                        start,
                        end,
                        &quick_xml::escape::partial_escape(&new_name),
                    )?;
                }
            }
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == "calcPr" => {
                // Respect explicit manual calculation. Only request refresh of
                // cached formula results when an office application opens it.
                if attr(&e, "calcMode")?.as_deref() == Some("manual") {
                    if linked {
                        return Err("manualCalc");
                    }
                    break;
                }
                let tag = alter(
                    &e,
                    &[
                        ("fullCalcOnLoad", "1".into()),
                        ("forceFullCalc", "1".into()),
                    ],
                    empty,
                )?;
                splice(
                    &mut out,
                    s,
                    &mut at,
                    lo,
                    reader.buffer_position() as usize,
                    &tag,
                )?;
                break;
            }
            _ => (),
        }
    }
    out.push_str(s.get(at..).ok_or(BAD)?);
    Ok(out)
}

// Existing <col> definitions can cover empty template columns. Never
// overlap them or move the user's columns or tables.
fn new_columns(g: &Grid, first: usize, prefix: &str) -> String {
    let mut added = String::new();
    for c in first.max(g.original_width)..g.draft.width {
        let i = c + 1;
        let width = super::column_width(g, c);
        let _ = write!(
            added,
            r#"<{prefix}col min="{i}" max="{i}" width="{width}" customWidth="1"/>"#
        );
    }
    added
}

#[derive(Default)]
struct RowStyles {
    header: Option<u32>,
    price: Option<u32>,
    shipping: Option<u32>,
}

impl RowStyles {
    fn appended(&self, grid: &Grid, key: usize, value: &Entry) -> Option<u32> {
        if key < grid.original_width {
            return None;
        }
        if let Some(style) = self.header {
            return Some(style);
        }
        // A neighboring style may be a date, an identifier, or a percentage.
        // For totals, only inherit a format shared by both amount inputs in
        // this row. Do not add, renumber or rewrite any workbook styles.
        let title = grid.name_at(&grid.draft, key);
        (value.numeric
            && grid.draft.derived(key)
            && self.price == self.shipping
            && crate::intent::PAID
                .iter()
                .any(|s| s.eq_ignore_ascii_case(title)))
        .then_some(self.price)
        .flatten()
    }
}
fn worksheet(g: &Grid, s: &str, linked: bool) -> Result<String> {
    let links = super::links::Links::new(g, linked)?;
    let mut rows: BTreeMap<u32, BTreeMap<usize, &Entry>> = BTreeMap::new();
    for (&(r, c), v) in g.draft.changes.iter().chain(&links.same) {
        rows.entry(g.rows[r].number).or_default().insert(c, v);
    }
    let mut out = String::with_capacity(s.len());
    let mut reader = Reader::from_str(s);
    let mut at = 0;
    let mut row_number = 0;
    let mut next = 0;
    let mut in_data = false;
    let mut open = false;
    let mut p = String::new();
    let mut waiting = BTreeMap::<usize, &Entry>::new();
    let new_right = g.draft.width - 1;
    let growing = g.draft.width > g.original_width;
    let filter = full_filter(g);
    let mut have_cols = false;
    let mut last_defined = 0;
    let [price, _, shipping, _] = crate::intent::columns(g);
    let position = |name: Option<String>| name.and_then(|s| g.lookup(&g.draft, &s).ok());
    let (price, shipping) = (position(price), position(shipping));
    let header = g.rows[g.header].number;
    let mut styles = RowStyles::default();
    loop {
        let lo = reader.buffer_position() as usize;
        let event = reader.read_event().map_err(|_| BAD)?;
        let empty = matches!(event, Event::Empty(_));
        let hi = reader.buffer_position() as usize;
        match event {
            Event::Eof => break,
            Event::Start(e) | Event::Empty(e) => match e.local_name().as_ref() {
                "dimension" if !in_data => {
                    let (l, t, r, b) = rect(&attr(&e, "ref")?.ok_or(BAD)?)?;
                    if r < new_right {
                        let tag = alter(
                            &e,
                            &[(
                                "ref",
                                format!("{}{t}:{}{b}", letters(l), letters(new_right)),
                            )],
                            empty,
                        )?;
                        splice(&mut out, s, &mut at, lo, hi, &tag)?;
                    }
                }
                "autoFilter" | "sortState" if filter.is_some() && !in_data => {
                    let sort = e.local_name().as_ref() == "sortState";
                    if let Some((header, last)) = filter
                        && let Some(range) = attr(&e, "ref")?
                        && let Ok((0, top, r, bottom)) = rect(&range)
                        && (top == header || (sort && top == header + 1))
                        && bottom == last
                        && r + 1 == g.original_width
                        && !(sort
                            && matches!(attr(&e, "columnSort")?.as_deref(), Some("true" | "1")))
                    {
                        let tag = alter(
                            &e,
                            &[("ref", format!("A{top}:{}{last}", letters(new_right)))],
                            empty,
                        )?;
                        splice(&mut out, s, &mut at, lo, hi, &tag)?;
                    }
                }
                "cols" if growing && !in_data => have_cols = true,
                "col" if growing && have_cols && !in_data => {
                    let last = attr(&e, "max")?
                        .ok_or(BAD)?
                        .parse::<usize>()
                        .map_err(|_| BAD)?;
                    last_defined = last_defined.max(last);
                }
                "sheetData" if !empty => {
                    if growing && !have_cols {
                        let pre = prefix(&e)?;
                        let cols = new_columns(g, 0, &pre);
                        splice(
                            &mut out,
                            s,
                            &mut at,
                            lo,
                            lo,
                            &format!("<{pre}cols>{cols}</{pre}cols>"),
                        )?;
                    }
                    in_data = true
                }
                "row" if in_data => {
                    if open {
                        return Err(BAD);
                    }
                    row_number = match attr(&e, "r")? {
                        Some(n) => n.parse::<u32>().map_err(|_| BAD)?,
                        None => row_number + 1,
                    };
                    if empty {
                        continue;
                    }
                    open = true;
                    next = 0;
                    styles = RowStyles::default();
                    waiting = rows.remove(&row_number).unwrap_or_default();
                    if !waiting.is_empty() {
                        p = prefix(&e)?;
                        if let Some(spans) = attr(&e, "spans")?
                            && let Some((_, end)) = spans.split_once(':')
                            && end.parse::<usize>().is_ok_and(|n| n < new_right + 1)
                        {
                            let tag =
                                alter(&e, &[("spans", format!("1:{}", new_right + 1))], false)?;
                            splice(&mut out, s, &mut at, lo, hi, &tag)?;
                        }
                    }
                }
                "c" if open && !waiting.is_empty() => {
                    let c = if let Some(ref_id) = attr(&e, "r")? {
                        let (c, r) = pos(&ref_id)?;
                        if r != row_number || c < next {
                            return Err(BAD);
                        }
                        c
                    } else {
                        next
                    };
                    next = c + 1;
                    if growing && c < g.original_width && !g.hidden_cols[c] {
                        let style = || -> Result<Option<u32>> {
                            attr(&e, "s")?
                                .map(|n| n.parse().map_err(|_| BAD))
                                .transpose()
                        };
                        if header == row_number {
                            styles.header = style()?;
                        } else if Some(c) == price || Some(c) == shipping {
                            let row = g
                                .rows
                                .binary_search_by_key(&row_number, |r| r.number)
                                .map_err(|_| BAD)?;
                            let usable = !g.locked(row, c)
                                && (g.source(row, c).is_empty()
                                    || (g.numeric(&g.draft, row, c)
                                        && crate::compute::ordinary_number(g.source(row, c))));
                            if usable && Some(c) == price {
                                styles.price = style()?;
                            }
                            if usable && Some(c) == shipping {
                                styles.shipping = style()?;
                            }
                        }
                    }
                    if waiting.first_key_value().is_none_or(|(k, _)| *k > c) {
                        continue;
                    }
                    let mut added = String::new();
                    let mut end = lo;
                    while waiting.first_key_value().is_some_and(|(k, _)| *k <= c) {
                        let (key, v) = waiting.pop_first().ok_or(BAD)?;
                        let style = if key == c {
                            if !empty {
                                reader.read_to_end(e.name()).map_err(|_| BAD)?;
                                end = reader.buffer_position() as usize;
                            } else {
                                end = hi
                            }
                            attr(&e, "s")?
                                .map(|n| n.parse().map_err(|_| BAD))
                                .transpose()?
                        } else {
                            styles.appended(g, key, v)
                        };
                        cell(
                            &mut added,
                            &p,
                            &format!("{}{row_number}", letters(key)),
                            &v.text,
                            v.numeric,
                            style,
                            links.at(row_number, key),
                        )?;
                    }
                    splice(&mut out, s, &mut at, lo, end, &added)?;
                }
                // Unknown row markup must not be moved behind appended cells.
                "extLst" if open && !waiting.is_empty() => return Err(BAD),
                _ => (),
            },
            Event::End(e) if e.local_name().as_ref() == "cols" && growing && !in_data => {
                let name = e.name();
                let pre = name
                    .as_ref()
                    .split_once(':')
                    .map(|(p, _)| format!("{p}:"))
                    .unwrap_or_default();
                let added = new_columns(g, last_defined, &pre);
                splice(&mut out, s, &mut at, lo, lo, &added)?;
                last_defined = g.draft.width.max(last_defined);
            }
            Event::End(e) if e.local_name().as_ref() == "row" && open => {
                if !waiting.is_empty() {
                    let mut added = String::new();
                    for (key, v) in std::mem::take(&mut waiting) {
                        cell(
                            &mut added,
                            &p,
                            &format!("{}{row_number}", letters(key)),
                            &v.text,
                            v.numeric,
                            styles.appended(g, key, v),
                            links.at(row_number, key),
                        )?;
                    }
                    splice(&mut out, s, &mut at, lo, lo, &added)?;
                }
                open = false;
            }
            Event::End(e) if e.local_name().as_ref() == "sheetData" => in_data = false,
            _ => (),
        }
    }
    if open || !waiting.is_empty() || !rows.is_empty() {
        return Err(BAD);
    }
    out.push_str(s.get(at..).ok_or(BAD)?);
    Ok(out)
}

pub(super) fn patch(input: &[u8], sheets: &[Grid], linked: bool) -> Result<Vec<u8>> {
    let mut z = archive(input)?;
    let mut out = ZipWriter::new(Cursor::new(Vec::with_capacity(input.len())));
    let targets = sheets
        .iter()
        .filter(|s| s.dirty() || (linked && s.draft.live_rules().next().is_some()))
        .map(|s| Ok((s.part.as_deref().ok_or(BAD)?, s)))
        .collect::<Result<BTreeMap<_, _>>>()?;
    for i in 0..z.len() {
        let path = z
            .by_index(i)
            .map_err(|_| BAD)?
            .name()
            .map_err(|_| BAD)?
            .to_string();
        let changed = if let Some(grid) = targets.get(path.as_str()) {
            Some(worksheet(grid, &body(&mut z, &path)?, linked)?)
        } else if path == "xl/workbook.xml" && !targets.is_empty() {
            Some(recalc(&body(&mut z, &path)?, sheets, linked)?)
        } else {
            None
        };
        if let Some(s) = changed {
            out.start_file(path, SimpleFileOptions::default())
                .map_err(|_| BAD)?;
            out.write_all(s.as_bytes()).map_err(|_| BAD)?;
        } else {
            out.raw_copy_file(z.by_index(i).map_err(|_| BAD)?)
                .map_err(|_| BAD)?;
        }
    }
    Ok(out.finish().map_err(|_| BAD)?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{action::Plan, registry::Registry};

    fn example() -> Book {
        let mut book = Book::text("ID\tUnit\nA1\t3\nB2\t4").unwrap();
        let g = book.grid_mut();
        g.name = "Spring's & Tea".into();
        let plan = Plan::parse(
            r#"{"steps":[{"op":"calculate","column":"Value per order","expression":"[Unit]*10"}]}"#,
        )
        .unwrap();
        let d = g
            .preview(&plan, &Registry::default(), &|| false, &mut None)
            .unwrap();
        g.commit(d);
        book
    }
    #[test]
    fn apply_filter_to_new_columns_only_if_it_already_covers_the_entire_table() {
        let mut book = example();
        let xml = r#"<worksheet><sheetData><row r="1"><c r="A1" s="2"/><c r="B1" s="2"/></row><row r="2"><c r="B2" s="12"/></row><row r="3"><c r="B3"/></row></sheetData><autoFilter ref="A1:B3"><filterColumn colId="1"/></autoFilter><sortState ref="A2:B3"><sortCondition ref="B2:B3"/></sortState></worksheet>"#;
        let meta = r#"<workbook><definedNames><definedName name="_xlnm._FilterDatabase">'Spring''s &amp; Tea'!$A$1:$B$3</definedName><definedName name="Other">'Spring''s &amp; Tea'!$A$1:$B$3</definedName></definedNames><calcPr calcMode="manual"/></workbook>"#;
        // No known full range yet. Do not infer a filter from a name alone.
        assert_eq!(recalc(meta, &book.sheets, false).unwrap(), meta);
        book.grid_mut().auto_filter = Some("A1:B3".into());
        let result = worksheet(book.grid(), xml, false).unwrap();
        assert!(result.contains(r#"<autoFilter ref="A1:C3"><filterColumn colId="1"/>"#));
        assert!(result.contains(r#"<sortState ref="A2:C3"><sortCondition ref="B2:B3"/>"#));
        assert!(result.contains(
            r#"<cols><col min="3" max="3" width="20" customWidth="1"/></cols><sheetData>"#
        ));
        assert!(result.contains(r#"<c r="C1" s="2" t="inlineStr">"#));
        assert!(result.contains(r#"<c r="C2"><v>30</v></c>"#));
        assert_eq!(
            recalc(meta, &book.sheets, false).unwrap(),
            meta.replacen("$B$3", "$C$3", 1)
        );
        book.grid_mut().auto_filter = Some("A1:B2".into());
        let partial = worksheet(book.grid(), &xml.replace("A1:B3", "A1:B2"), false).unwrap();
        assert!(partial.contains(r#"<autoFilter ref="A1:B2""#));
        assert!(partial.contains(r#"<sortState ref="A2:B3""#));
        assert_eq!(recalc(meta, &book.sheets, false).unwrap(), meta);
    }

    #[test]
    fn linked_copy_refuses_manual_calculation_instead_of_changing_workbook_policy() {
        let meta = r#"<workbook><calcPr calcMode="manual"/></workbook>"#;
        assert_eq!(recalc(meta, &[], true), Err("manualCalc"));
        assert_eq!(recalc(meta, &[], false).unwrap(), meta);
    }

    #[test]
    fn template_widths_are_not_shadowed() {
        let book = example();
        let xml = r#"<x:worksheet xmlns:x="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><x:cols><x:col min="1" max="5" width="28" customWidth="1"/></x:cols><x:sheetData><x:row r="1"><x:c r="C1" s="5"/></x:row><x:row r="2"><x:c r="B2"/></x:row><x:row r="3"><x:c r="B3"/></x:row></x:sheetData></x:worksheet>"#;
        let output = worksheet(book.grid(), xml, false).unwrap();
        assert_eq!(output.matches("<x:col ").count(), 1);
        assert!(output.contains(r#"<x:c r="C1" s="5" t="inlineStr">"#));
    }
}
