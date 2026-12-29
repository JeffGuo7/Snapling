//! Bounded OOXML import and plain-value export. Only read named workbook parts
//! in memory. No paths are extracted, no relationships followed outside the
//! archive, no macros, formula execution or recalculation.
use super::*;
use quick_xml::{
    Reader, XmlVersion,
    events::{BytesStart, Event},
};
use std::{
    collections::HashSet,
    io::{Cursor, Write},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const XML_LIMIT: u64 = 64 * 1024 * 1024;
const BAD: &str = "无法解析此工作簿，请另存为普通 XLSX 或粘贴表格。";
const SAVE: &str = "无法导出结果，请检查文件和磁盘空间。";
type Archive<'a> = ZipArchive<Cursor<&'a [u8]>>;

fn xml(archive: &mut Archive<'_>, name: &str, remaining: &mut u64) -> Result<String> {
    let file = archive.by_name(name).map_err(|_| BAD)?;
    let size = file.size();
    if size > *remaining {
        return Err(SIZE);
    }
    let mut out = String::new();
    file.take(size + 1)
        .read_to_string(&mut out)
        .map_err(|_| BAD)?;
    if out.len() as u64 != size {
        return Err(BAD);
    }
    *remaining -= size;
    Ok(out)
}
fn attr(e: &BytesStart<'_>, name: &str) -> Result<Option<String>> {
    for a in e.attributes() {
        let a = a.map_err(|_| BAD)?;
        if a.key.local_name().into_inner() == name {
            return a
                .normalized_value(XmlVersion::Explicit1_0)
                .map(|s| Some(s.into_owned()))
                .map_err(|_| BAD);
        }
    }
    Ok(None)
}
fn walk(source: &str, mut accept: impl FnMut(Event<'_>) -> Result<()>) -> Result<()> {
    let mut r = Reader::from_str(source.trim_start_matches('\u{feff}'));
    r.config_mut().expand_empty_elements = true;
    let mut depth = 0usize;
    loop {
        let e = r.read_event().map_err(|_| BAD)?;
        match e {
            Event::Eof => break,
            Event::DocType(_) => return Err(BAD),
            Event::Start(_) => {
                depth += 1;
                if depth > 80 {
                    return Err(SIZE);
                }
            }
            Event::End(_) => {
                depth = depth.checked_sub(1).ok_or(BAD)?;
            }
            _ => {}
        }
        accept(e)?;
    }
    if depth != 0 {
        return Err(BAD);
    }
    Ok(())
}
fn append(out: &mut String, e: Event<'_>) -> Result<()> {
    match e {
        Event::Text(x) => out.push_str(&x.xml10_content()),
        Event::CData(x) => out.push_str(&x.xml10_content()),
        Event::GeneralRef(x) => {
            if let Some(c) = x.resolve_char_ref().map_err(|_| BAD)? {
                out.push(c)
            } else {
                out.push_str(quick_xml::escape::resolve_predefined_entity(&x).ok_or(BAD)?)
            }
        }
        _ => (),
    }
    if out.len() > 32767 {
        return Err(SIZE);
    }
    Ok(())
}
fn sheets(book: &str, rels: &str) -> Result<Vec<(String, String)>> {
    let mut paths = HashMap::new();
    walk(rels, |event| {
        if let Event::Start(e) = event
            && e.local_name().into_inner() == "Relationship"
            && attr(&e, "Type")?.is_some_and(|s| s.ends_with("/worksheet"))
            && attr(&e, "TargetMode")?.is_none_or(|v| v == "Internal")
        {
            let target = attr(&e, "Target")?.ok_or(BAD)?;
            let relative = target.strip_prefix("/xl/").unwrap_or(&target);
            if !relative.starts_with("worksheets/")
                || relative.contains("..")
                || relative.contains(['\\', ':'])
                || !relative.ends_with(".xml")
            {
                return Err(BAD);
            }
            if paths.len() >= 512 {
                return Err(SIZE);
            }
            paths.insert(attr(&e, "Id")?.ok_or(BAD)?, format!("xl/{relative}"));
        }
        Ok(())
    })?;
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    walk(book, |event| {
        if let Event::Start(e) = event
            && e.local_name().into_inner() == "sheet"
            && attr(&e, "state")?.is_none_or(|s| s == "visible")
            && let Some(path) = paths.get(&attr(&e, "id")?.ok_or(BAD)?)
        {
            let name = attr(&e, "name")?.ok_or(BAD)?;
            if result.len() >= 32 || name.len() > 256 {
                return Err(SIZE);
            }
            if !seen.insert(path.clone()) {
                return Err(BAD);
            }
            result.push((name, path.clone()));
        }
        Ok(())
    })?;
    Ok(result)
}
fn strings(source: &str) -> Result<Vec<String>> {
    let mut store = Vec::new();
    let mut value = String::new();
    let (mut reading, mut phonetic) = (false, false);
    walk(source, |event| {
        match event {
            Event::Start(e) => match e.local_name().into_inner() {
                "si" => value.clear(),
                "rPh" => phonetic = true,
                "t" => reading = !phonetic,
                _ => (),
            },
            Event::End(e) => match e.local_name().into_inner() {
                "si" => {
                    if store.len() >= MAX_CELLS {
                        return Err(SIZE);
                    }
                    store.push(std::mem::take(&mut value));
                }
                "rPh" => phonetic = false,
                "t" => reading = false,
                _ => (),
            },
            e if reading => append(&mut value, e)?,
            _ => (),
        }
        Ok(())
    })?;
    Ok(store)
}

#[derive(Clone, Copy, Default)]
enum Style {
    #[default]
    Standard,
    Pad(usize),
    Review,
}
// Keep inventory reconciliation conservative. In the spreadsheet editor
// we can use the underlying amount when the display merely adds a currency
// symbol. Scaling commas, percentages, conditions, dates and fractions
// continue to require inspection.
fn currency_format(mask: &str) -> bool {
    if mask.len() > 192 || !mask.chars().any(|c| "$¥￥₩£€元円원".contains(c)) {
        return false;
    }
    let mut display = String::new();
    let mut iter = mask.chars();
    while let Some(c) = iter.next() {
        match c {
            '[' => {
                let mut attr = String::new();
                loop {
                    match iter.next() {
                        Some(']') => break,
                        Some(c) => attr.push(c),
                        None => return false,
                    }
                }
                if attr.eq_ignore_ascii_case("red") || attr.eq_ignore_ascii_case("black") {
                    continue;
                }
                let Some(symbol) = attr.strip_prefix('$') else {
                    return false;
                };
                let symbol = if let Some((currency, locale)) = symbol.split_once('-') {
                    if locale.is_empty() || !locale.bytes().all(|b| b.is_ascii_hexdigit()) {
                        return false;
                    }
                    currency
                } else {
                    symbol
                };
                if !matches!(
                    symbol,
                    "$" | "¥" | "￥" | "₩" | "£" | "€" | "元" | "円" | "원"
                ) {
                    return false;
                }
            }
            '#' | '0' | '.' | ',' | ';' => display.push(c),
            ' ' | '"' | '\\' | '(' | ')' | '_' | '-' | '$' | '¥' | '￥' | '₩' | '£' | '€'
            | '元' | '円' | '원' => (),
            _ => return false,
        }
    }
    display.split(';').all(|section| {
        let (base, frac) = section.split_once('.').unwrap_or((section, ""));
        matches!(base, "#,##0" | "0")
            && frac.len() <= 6
            && frac.bytes().all(|c| matches!(c, b'0' | b'#'))
    })
}
fn styles(source: &str, editor: bool) -> Result<Vec<Style>> {
    let mut custom = HashMap::new();
    let mut result = Vec::new();
    let mut formats = false;
    walk(source, |event| {
        match event {
            Event::Start(e) => match e.local_name().into_inner() {
                "cellXfs" => formats = true,
                "numFmt" => {
                    let mask = attr(&e, "formatCode")?.unwrap_or_default();
                    let key = attr(&e, "numFmtId")?.ok_or(BAD)?;
                    if custom.len() > 65536 {
                        return Err(SIZE);
                    }
                    let style = if (2..=64).contains(&mask.len()) && mask.bytes().all(|c| c == b'0')
                    {
                        Style::Pad(mask.len())
                    } else if mask.bytes().all(|c| b"#0,. ".contains(&c))
                        || (editor && currency_format(&mask))
                    {
                        Style::Standard
                    } else {
                        Style::Review
                    };
                    custom.insert(key, style);
                }
                "xf" if formats => {
                    if result.len() >= 65536 {
                        return Err(SIZE);
                    }
                    let id = attr(&e, "numFmtId")?.unwrap_or_else(|| "0".into());
                    result.push(match id.as_str() {
                        "0" | "1" | "2" | "3" | "4" | "49" => Style::Standard,
                        "37" | "38" | "39" | "40" if editor => Style::Standard,
                        _ => custom.get(&id).copied().unwrap_or(Style::Review),
                    });
                }
                _ => (),
            },
            Event::End(e) if e.local_name().into_inner() == "cellXfs" => formats = false,
            _ => (),
        }
        Ok(())
    })?;
    Ok(result)
}

fn column(reference: &str) -> Result<usize> {
    let mut n = 0usize;
    for b in reference.bytes().take_while(u8::is_ascii_alphabetic) {
        n = n * 26 + (b.to_ascii_uppercase() - b'A' + 1) as usize;
        if n > 16384 {
            return Err(BAD);
        }
    }
    n.checked_sub(1).ok_or(BAD)
}

// Some exporters write an f64 price such as 9.8 using 16 or 17 digits.
// Only shorten an exact serialization of the *same* binary number. Long IDs,
// exponent notation and genuinely precise decimals stay flagged for review.
// This changes the editor's view only. The original XML is left intact.
fn short_decimal(raw: &str) -> Option<String> {
    if !(17..=26).contains(&raw.len()) {
        return None;
    }
    let (before, after) = raw.strip_prefix('-').unwrap_or(raw).split_once('.')?;
    if before.len() > 12
        || before.is_empty()
        || (before.starts_with('0') && before.len() > 1)
        || !before
            .bytes()
            .chain(after.bytes())
            .all(|c| c.is_ascii_digit())
        || !(16..=17).contains(
            &(before.trim_start_matches('0').len()
                + if before == "0" {
                    after.trim_start_matches('0').len()
                } else {
                    after.len()
                }),
        )
    {
        return None;
    }
    let n = raw.parse::<f64>().ok()?;
    let compact = n.to_string();
    if compact.len() >= raw.len()
        || compact.split_once('.')?.1.len() > 10
        || compact.bytes().filter(u8::is_ascii_digit).count() > 15
        || format!("{:.*}", after.len(), n) != raw
    {
        return None;
    }
    Some(compact)
}

fn worksheet(
    name: String,
    source: &str,
    strings: &[String],
    styles: &[Style],
    budget: &mut Budget,
    editor: bool,
) -> Result<Sheet> {
    let mut sheet = Sheet::new(name);
    let mut number = 0u32;
    let mut cells = Vec::new();
    let mut row = false;
    let mut hidden = false;
    let mut col = None;
    let mut kind = String::new();
    let mut value = String::new();
    let (mut formula, mut reading, mut phonetic) = (false, false, false);
    let mut style = Style::Standard;
    let mut next = 0;
    let mut row_bytes = 0;
    walk(source, |event| {
        match event {
            Event::Start(e) => match e.local_name().into_inner() {
                "row" => {
                    if row {
                        return Err(BAD);
                    }
                    row = true;
                    hidden = matches!(attr(&e, "hidden")?.as_deref(), Some("1" | "true"));
                    let n = if let Some(v) = attr(&e, "r")? {
                        v.parse().map_err(|_| BAD)?
                    } else {
                        number + 1
                    };
                    if n <= number || n > 1048576 {
                        return Err(BAD);
                    }
                    number = n;
                    next = 0;
                    row_bytes = 0;
                }
                "c" if row => {
                    if col.is_some() {
                        return Err(BAD);
                    }
                    let i = if let Some(pos) = attr(&e, "r")? {
                        column(&pos)?
                    } else {
                        next
                    };
                    if i < next {
                        return Err(BAD);
                    }
                    col = Some(i);
                    next = i + 1;
                    kind = attr(&e, "t")?.unwrap_or_default();
                    value.clear();
                    formula = false;
                    style = attr(&e, "s")?
                        .and_then(|s| s.parse::<usize>().ok())
                        .and_then(|i| styles.get(i).copied())
                        .unwrap_or_default();
                }
                "f" if col.is_some() => formula = true,
                "rPh" => phonetic = true,
                "v" | "t" if col.is_some() => reading = !phonetic,
                _ => (),
            },
            Event::End(e) => match e.local_name().into_inner() {
                "rPh" => phonetic = false,
                "v" | "t" => reading = false,
                "c" if row => {
                    let i = col.take().ok_or(BAD)?;
                    let mut suspect = formula;
                    let text = match kind.as_str() {
                        "s" => strings
                            .get(value.trim().parse::<usize>().map_err(|_| BAD)?)
                            .ok_or(BAD)?
                            .clone(),
                        "inlineStr" | "str" => std::mem::take(&mut value),
                        "n" | "" => {
                            let mut number = std::mem::take(&mut value);
                            if let Some(integer) = number.strip_suffix(".0") {
                                number = integer.to_owned()
                            }
                            if !number.is_empty() {
                                match style {
                                    Style::Pad(n) if number.bytes().all(|c| c.is_ascii_digit()) => {
                                        number = format!("{number:0>n$}")
                                    }
                                    Style::Standard if editor && !formula => {
                                        if let Some(compact) = short_decimal(&number) {
                                            number = compact;
                                        }
                                    }
                                    Style::Standard => (),
                                    _ => suspect = true,
                                }
                            }
                            if number.contains(['e', 'E'])
                                || number.bytes().filter(u8::is_ascii_digit).count() > 15
                            {
                                suspect = true
                            }
                            number
                        }
                        _ => {
                            suspect = true;
                            std::mem::take(&mut value)
                        }
                    };
                    row_bytes += text.len();
                    if budget.bytes + row_bytes > MAX_TEXT {
                        return Err(SIZE);
                    }
                    if !text.is_empty() || suspect {
                        if i >= MAX_COLS {
                            return Err(SIZE);
                        }
                        cells.resize_with(i, Cell::default);
                        cells.push(Cell {
                            numeric: matches!(kind.as_str(), "" | "n") && !text.is_empty(),
                            text,
                            suspect,
                            formula,
                        });
                    }
                }
                "row" => {
                    if !row || col.is_some() {
                        return Err(BAD);
                    }
                    sheet.push(budget, number, std::mem::take(&mut cells))?;
                    if let Some(r) = sheet.rows.last_mut().filter(|r| r.number == number) {
                        r.hidden = hidden;
                    }
                    row = false;
                }
                _ => (),
            },
            e if reading => append(&mut value, e)?,
            _ => (),
        }
        Ok(())
    })?;
    Ok(sheet)
}

pub(super) fn read(data: &[u8]) -> Result<Book> {
    Book::new(decode_sheets(data, false)?)
}

/// For editing, expose unscaled currency values while keeping formulas marked.
pub fn read_sheets(data: &[u8]) -> Result<Vec<Sheet>> {
    decode_sheets(data, true)
}

fn decode_sheets(data: &[u8], editor: bool) -> Result<Vec<Sheet>> {
    if data.len() > MAX_BYTES {
        return Err(SIZE);
    }
    let mut archive = ZipArchive::new(Cursor::new(data)).map_err(|_| BAD)?;
    if archive.len() > 2048 {
        return Err(SIZE);
    }
    let mut remaining = XML_LIMIT;
    let names = sheets(
        &xml(&mut archive, "xl/workbook.xml", &mut remaining)?,
        &xml(&mut archive, "xl/_rels/workbook.xml.rels", &mut remaining)?,
    )?;
    let strings = if archive.index_for_name("xl/sharedStrings.xml").is_some() {
        strings(&xml(&mut archive, "xl/sharedStrings.xml", &mut remaining)?)?
    } else {
        Vec::new()
    };
    let styles = if archive.index_for_name("xl/styles.xml").is_some() {
        styles(&xml(&mut archive, "xl/styles.xml", &mut remaining)?, editor)?
    } else {
        Vec::new()
    };
    let mut budget = Budget::default();
    let mut result = Vec::new();
    for (name, path) in names {
        let source = xml(&mut archive, &path, &mut remaining)?;
        let mut s = worksheet(name, &source, &strings, &styles, &mut budget, editor)?;
        s.part = Some(path);
        if !s.rows.is_empty() {
            result.push(s)
        }
    }
    Ok(result)
}

const PARTS: [(&str, &str); 5] = [
    (
        "[Content_Types].xml",
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/></Types>"#,
    ),
    (
        "_rels/.rels",
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
    ),
    (
        "xl/workbook.xml",
        r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Snapling" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
    ),
    (
        "xl/_rels/workbook.xml.rels",
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#,
    ),
    (
        "xl/styles.xml",
        r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><color rgb="FFFFFFFF"/><name val="Calibri"/></font></fonts><fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FF087C71"/><bgColor indexed="64"/></patternFill></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="2" borderId="0" xfId="0" applyFont="1" applyFill="1"/></cellXfs><cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>"#,
    ),
];
const START: &str = r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews><cols><col min="1" max="1" width="28" customWidth="1"/><col min="2" max="4" width="17" customWidth="1"/><col min="5" max="5" width="38" customWidth="1"/><col min="6" max="7" width="16" customWidth="1"/></cols><sheetData>"#;

fn write_line(out: &mut String, n: usize, line: Line) -> Result<()> {
    use std::fmt::Write;
    let _ = write!(out, r#"<row r="{n}">"#);
    for (i, cell) in line.iter().enumerate() {
        if cell.is_empty() {
            continue;
        }
        if cell.chars().any(
            |c| matches!(c,'\u{fffe}'|'\u{ffff}'|'\0'..='\u{8}'|'\u{b}'|'\u{c}'|'\u{e}'..='\u{1f}'),
        ) {
            return Err(FORMAT);
        }
        let col = (b'A' + i as u8) as char;
        let style = usize::from(n == 1);
        // Never encode an identifier as a number or user text as a formula.
        if n > 1
            && matches!(i, 1..=3 | 5 | 6)
            && cell.bytes().filter(u8::is_ascii_digit).count() <= 15
            && let Some(v) = quantity(cell)
        {
            let _ = write!(out, r#"<c r="{col}{n}"><v>{}</v></c>"#, decimal(v));
        } else {
            let _ = write!(
                out,
                r#"<c r="{col}{n}" s="{style}" t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#,
                quick_xml::escape::partial_escape(cell.as_str())
            );
        }
    }
    out.push_str("</row>");
    if out.len() > XML_LIMIT as usize {
        return Err(SIZE);
    }
    Ok(())
}
pub fn export(report: &Report, selected: &[usize]) -> Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(3));
    for (name, bytes) in PARTS {
        zip.start_file(name, options).map_err(|_| SAVE)?;
        zip.write_all(bytes.as_bytes()).map_err(|_| SAVE)?;
    }
    zip.start_file("xl/worksheets/sheet1.xml", options)
        .map_err(|_| SAVE)?;
    zip.write_all(START.as_bytes()).map_err(|_| SAVE)?;
    let mut n = 1;
    let mut buf = String::new();
    let mut bytes = 0;
    write_line(&mut buf, 1, headers())?;
    records(report, selected, |line| {
        n += 1;
        write_line(&mut buf, n, line)?;
        if buf.len() > 65536 {
            zip.write_all(buf.as_bytes()).map_err(|_| SAVE)?;
            bytes += buf.len();
            buf.clear();
            if bytes > 128 * 1024 * 1024 {
                return Err(SIZE);
            }
        }
        Ok(())
    })?;
    zip.write_all(buf.as_bytes()).map_err(|_| SAVE)?;
    write!(
        zip,
        r#"</sheetData><autoFilter ref="A1:G{n}"/></worksheet>"#
    )
    .map_err(|_| SAVE)?;
    zip.finish().map(|c| c.into_inner()).map_err(|_| SAVE)
}

#[cfg(test)]
mod editor_styles {
    use super::*;

    #[test]
    fn decimal_noise_only_in_editable_binary_prices() {
        assert_eq!(short_decimal("9.800000000000001").as_deref(), Some("9.8"));
        assert_eq!(
            short_decimal("-9.8000000000000007").as_deref(),
            Some("-9.8")
        );
        for raw in [
            "12345678901234567",
            "007.800000000000001",
            "9.800000000000002",
            "0.12345678901234567",
            "9.8e-16",
            "9111111111111111.0",
        ] {
            assert_eq!(short_decimal(raw), None, "{raw}");
        }
        let xml = r#"<worksheet><sheetData><row r="1"><c r="A1"><v>9.800000000000001</v></c><c r="B1"><f>49/5</f><v>9.800000000000001</v></c><c r="C1" t="inlineStr"><is><t>9.800000000000001</t></is></c></row></sheetData></worksheet>"#;
        for editor in [false, true] {
            let sheet = worksheet(
                "orders".into(),
                xml,
                &[],
                &[],
                &mut Budget::default(),
                editor,
            )
            .unwrap();
            let cells = &sheet.rows[0].cells;
            assert_eq!(cells[0].suspect, !editor);
            assert_eq!(
                cells[0].text,
                if editor { "9.8" } else { "9.800000000000001" }
            );
            assert!(cells[1].suspect && cells[1].formula);
            assert!(!cells[0].formula);
            assert_eq!(cells[1].text, "9.800000000000001");
            assert_eq!(cells[2].text, "9.800000000000001");
        }
    }

    #[test]
    fn currency_display_never_unlocks_formulas_or_changes_inventory_import() {
        for mask in [
            r###""￥"#,##0.00"###,
            r#"[$¥-804]#,##0.00;[Red]([$¥-804]#,##0.00)"#,
            "$0.00",
            "₩#,##0",
        ] {
            assert!(currency_format(mask), "{mask}");
        }
        for mask in [
            "$0.00%",
            "$#,##0,,",
            "yyyy年m月d日",
            "₩0E00",
            "[<=5]$0",
            "$0.00/0",
            "[$-409]mm:ss",
        ] {
            assert!(!currency_format(mask), "{mask}");
        }
        let sample = r#"<styleSheet><numFmts><numFmt numFmtId="164" formatCode="¥0.00"/></numFmts><cellXfs><xf numFmtId="164"/></cellXfs></styleSheet>"#;
        assert!(matches!(styles(sample, false).unwrap()[0], Style::Review));
        assert!(matches!(styles(sample, true).unwrap()[0], Style::Standard));
    }
}
