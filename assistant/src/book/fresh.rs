//! New XLSX for clipboard or delimited input. Never emit a formula or a
//! hyperlink from a text field, even if the user pastes spreadsheet syntax.
use super::*;
use crate::grid::letters;
use std::{
    fmt::Write,
    io::{Cursor, Write as _},
};
use zip::{ZipWriter, write::SimpleFileOptions};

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
        r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets><calcPr calcId="0" fullCalcOnLoad="1"/></workbook>"#,
    ),
    (
        "xl/_rels/workbook.xml.rels",
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#,
    ),
    (
        "xl/styles.xml",
        r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<fonts count="2"><font><sz val="11"/><color rgb="FF102F34"/><name val="Calibri"/></font><font><b/><sz val="11"/><color rgb="FFFFFFFF"/><name val="Calibri"/></font></fonts>
<fills count="4"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FF006E60"/><bgColor indexed="64"/></patternFill></fill><fill><patternFill patternType="solid"><fgColor rgb="FFF0F8F5"/><bgColor indexed="64"/></patternFill></fill></fills>
<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>
<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
<cellXfs count="3"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="2" borderId="0" xfId="0" applyFill="1" applyFont="1" applyAlignment="1"><alignment vertical="center"/></xf><xf numFmtId="0" fontId="0" fillId="3" borderId="0" xfId="0" applyFill="1"/></cellXfs>
<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>"#,
    ),
];

pub(super) fn create(grid: &Grid) -> Result<Vec<u8>> {
    let d = &grid.draft;
    let end = letters(d.width - 1);
    let last = grid.rows.last().ok_or("empty")?.number;
    let header = grid.rows[grid.header].number;
    let mut xml = format!(
        r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><dimension ref="A1:{end}{last}"/><sheetViews><sheetView workbookViewId="0"><pane ySplit="{header}" topLeftCell="A{}" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews><sheetFormatPr defaultRowHeight="18"/><cols>"#,
        header + 1
    );
    for c in 0..d.width {
        let width = (0..grid.rows.len().min(300))
            .map(|r| {
                grid.text(d, r, c)
                    .chars()
                    .map(|x| if x.is_ascii() { 1 } else { 2 })
                    .sum::<u32>()
            })
            .max()
            .unwrap_or(0);
        let i = c + 1;
        let _ = write!(
            xml,
            r#"<col min="{i}" max="{i}" width="{}" customWidth="1"/>"#,
            (width + 5).clamp(13, 48)
        );
    }
    xml.push_str("</cols><sheetData>");
    for (r, row) in grid.rows.iter().enumerate() {
        let n = row.number;
        let (height, style) = if n == header {
            (25, Some(1))
        } else if n % 2 == 0 {
            (19, Some(2))
        } else {
            (19, None)
        };
        let _ = write!(xml, r#"<row r="{n}" ht="{height}" customHeight="1">"#);
        for c in 0..d.width {
            let val = grid.text(d, r, c);
            if !val.is_empty() || style.is_some() {
                ooxml::cell(
                    &mut xml,
                    "",
                    &format!("{}{n}", letters(c)),
                    val,
                    grid.numeric(d, r, c),
                    style,
                )?;
            }
        }
        xml.push_str("</row>");
        if xml.len() > 48 * 1024 * 1024 {
            return Err(BIG);
        }
    }
    let _ = write!(
        xml,
        r#"</sheetData><autoFilter ref="A{header}:{end}{last}"/></worksheet>"#
    );
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    for (path, v) in PARTS
        .into_iter()
        .chain([("xl/worksheets/sheet1.xml", xml.as_str())])
    {
        z.start_file(path, SimpleFileOptions::default())
            .map_err(|_| BAD)?;
        z.write_all(v.as_bytes()).map_err(|_| BAD)?;
    }
    Ok(z.finish().map_err(|_| BAD)?.into_inner())
}
