"""Cross-sheet reference checks against fictional product information only."""

import sys
from pathlib import Path
from tempfile import mkdtemp

from openpyxl import Workbook, load_workbook
from openpyxl.styles import Alignment, Font, PatternFill
from openpyxl.utils import get_column_letter
from windows import choose, close

from desktop import (
    EXE,
    QA,
    capture,
    click,
    enter,
    native,
    size,
    synth,
    until,
    val,
    wait,
)

COMMAND = "按货号从商品资料补全商品名和单价"
TAGS = ["zh-CN", "en-US", "ja-JP", "ko-KR"]


def build(path, extra=0):
    wb = Workbook()
    sheet = wb.active
    sheet.title = "发货清单"
    lookup = wb.create_sheet("商品资料")
    wb.properties.creator = "Snapling"
    wb.properties.title = "发货清单 · 演示数据"
    sheet.append(["货号", "商品名", "单价", "数量", "订单号"])
    lookup.append(["货号", "商品名", "单价"])
    for i, (code, name, price, n) in enumerate(
        [
            ("001", None, None, 4),
            ("A-02", "手写限定名称", None, 1),
            ("A-03", None, 32, 2),
            ("A-04", None, None, 2),
            ("A-05", None, None, 1),
            ("A-06", None, None, 3),
            ("A-07", "海盐香薰", 68, 2),
            ("A-08", None, None, 1),
        ]
    ):
        sheet.append([code, name, price, n, f"DS-{201 + i}"])
    for row in [
        ("A-02", "木托盘", 128),
        ("A-03", "月白餐碟", 39),
        ("001", "风铃茶杯", 39.9),
        ("A-04", "墨绿杯垫", 12.5),
        ("A-04", "竹编杯垫", 11.25),
        ("A-06", "小叶茶匙", 9.8),
        ("A-07", "海盐香薰", 68),
        ("A-08", "玻璃冷水壶", None),
        (1, "收纳盒", 99),
    ]:
        lookup.append(row)
    for i in range(extra):
        sheet.append([f"E{i}", None, None, 5, f"EXTRA-{i}"])
        lookup.append([f"E{i}", f"备用 {i}", 3.5])
    for page, theme in [(sheet, "086B62"), (lookup, "255964")]:
        page.freeze_panes = "B2"
        page.sheet_view.showGridLines = False
        page.sheet_properties.pageSetUpPr.fitToPage = True
        page.sheet_properties.tabColor = theme
        page.auto_filter.ref = page.dimensions
        page.row_dimensions[1].height = 30
        page.sheet_view.zoomScale = 115
        for index, width in enumerate((18, 28, 17, 14, 20)[: page.max_column], 1):
            page.column_dimensions[get_column_letter(index)].width = width
        for row in page:
            for cell in row:
                header = cell.row == 1
                if not header:
                    page.row_dimensions[cell.row].height = 26
                color = "FFFFFF" if header else "17484B"
                bg = theme if header else "F0F7F5" if cell.row % 2 == 0 else "FFFFFF"
                if (
                    page is sheet
                    and not header
                    and cell.column in (2, 3)
                    and cell.value is None
                ):
                    bg = "FFF4D9"
                cell.font = Font(
                    name="Microsoft YaHei", size=10, bold=header, color=color
                )
                cell.fill = PatternFill(patternType="solid", fgColor=bg)
                cell.alignment = Alignment(
                    vertical="center",
                    horizontal="right" if cell.column in (3, 4) else "left",
                    indent=1,
                )
                if cell.column == 3 and not header:
                    cell.number_format = "#,##0.00"
    wb.save(path)
    wb.close()


def check_result(path):
    wb = load_workbook(path)
    try:
        assert wb.sheetnames == ["发货清单", "商品资料"]
        s = wb.worksheets[0]
        assert s["A2"].value == "001" and s["A2"].data_type == "s"
        assert (
            s["B2"].value == "风铃茶杯"
            and s["C2"].value == 39.9
            and s["C2"].data_type == "n"
        )
        assert s["B3"].value == "手写限定名称" and s["C3"].value == 128
        assert s["C4"].value == 32 and s["B4"].value == "月白餐碟"
        assert all(s[f"{col}{r}"].value is None for col in "BC" for r in (5, 6))
        assert s["C9"].value is None and s["B9"].value == "玻璃冷水壶"
        assert s["C2"].number_format == "#,##0.00" and s.freeze_panes == "B2"
        assert wb["商品资料"]["C3"].value == 39
        assert wb["商品资料"]["A10"].value == 1
    finally:
        wb.close()


def preview(page):
    assert page.evaluate("dlg.open && !doc.unsaved && view.changed===0")
    assert page.locator(".lookupTabs [data-target=found]").inner_text().endswith("7")
    assert page.locator(".lookupTabs [data-target=skipped]").inner_text().endswith("5")
    assert "风铃茶杯" in page.inner_text(".lookupList") and "B4" in page.inner_text(
        ".lookupList"
    )
    assert val(page, "B2") == ""
    click(page, ".lookupTabs [data-target=skipped]")
    assert page.locator(".lookupWhy").count() == 5
    assert page.evaluate("!doc.unsaved")
    assert page.evaluate(
        "document.querySelector('.lookupWhy').textContent===t('lookupDuplicate')"
    )


def cancel(page):
    page.keyboard.press("Escape")
    page.wait_for_timeout(120)
    wait(page)
    assert page.evaluate("!dlg.open && !doc.unsaved && !needsDismiss")


def check_lang(folder, tag, exe, voice):
    src = folder / "发货清单.xlsx"
    dest = folder / f"发货清单-{tag}.xlsx"
    pcm = synth("synthesis-lookup/task-1.wav") if tag == "zh-CN" and voice else None
    with native(["--lang", tag, str(src)], pcm=pcm, exe=exe) as (page, p):
        assert page.evaluate("doc.sheets.length===2 && view.changed===0")
        click(page, ".lookupSuggestion")
        assert page.evaluate(
            "dlg.open && document.querySelectorAll('.lookupFields input:checked').length===2"
        )
        if tag == "zh-CN":
            capture(page, "lookup-form")
        page.locator(".lookupFields input").first.uncheck()
        click(page, "#dlgActions .primary")
        assert (
            page.locator(".lookupTabs [data-target=found]").inner_text().endswith("3")
        )
        cancel(page)
        if tag == "zh-CN":
            enter(page, "帮我把这个表格的这些信息做好")
            click(page, ".lookupLink")
            assert page.locator(".lookupCheck").count() == 2
            cancel(page)
        if pcm:
            page.keyboard.press("Alt+m")
            until(page, "voice==='listening'")
            page.keyboard.press("Alt+m")
            until(page, "!voice&&cmd.value.trim().length>0", 15)
            heard = page.input_value("#command")
            print("Synthetic sample", heard, flush=True)
            page.press("#command", "Enter")
            wait(page)
        else:
            enter(page, COMMAND)
        assert page.locator(".lookupTabs").count(), page.inner_text("#noticeText")
        if tag == "zh-CN":
            capture(page, "lookup-review")
        preview(page)
        if tag == "zh-CN":
            capture(page, "lookup-skipped")
        size(page, 405, 432, 1.25)
        page.emulate_media(color_scheme="dark")
        assert page.evaluate(
            "dlg.scrollWidth<=dlg.clientWidth+1 && $('dlgBody').scrollWidth<=$('dlgBody').clientWidth+1"
        )
        assert page.locator("#dlgActions .primary").is_visible()
        capture(page, "lookup-small-" + tag)
        click(page, ".lookupTabs [data-target=found]")
        size(page, 884, 676)
        page.emulate_media(color_scheme="light")
        click(page, "#dlgActions .primary")
        assert page.evaluate(
            "!dlg.open && doc.unsaved && view.changed===7 && !cmd.value"
        )
        assert (
            val(page, "B2") == "风铃茶杯"
            and val(page, "C2") == "39.9"
            and val(page, "B5") == ""
        )
        assert val(page, "B3") == "手写限定名称" and val(page, "C4") == "32"
        if tag == "zh-CN":
            capture(page, "lookup-result")
        assert "B5" in page.inner_text("#noticeAction")
        click(page, "#noticeAction")
        until(page, "active?.dataset.address === 'B5'")
        click(page, "#undo")
        assert val(page, "B2") == "" and not page.evaluate("doc.unsaved")
        click(page, "#redo")
        assert val(page, "B2") == "风铃茶杯"
        page.keyboard.press("Control+s")
        choose(p, dest)
        wait(page)
        assert page.evaluate("doc.copySaved && !doc.unsaved"), page.inner_text(
            "#noticeText"
        )
        close(p)
        assert p.wait(timeout=10) == 0
    check_result(dest)
    print(
        "PASS",
        tag,
        "local review, skipped items, cancel, approve, undo, save and reload",
        flush=True,
    )


def paged(folder, exe):
    path = folder / "many.xlsx"
    build(path, 17)
    with native([str(path)], exe=exe) as (page, p):
        enter(page, "按货号补全商品名和单价")
        for i in range(5):
            assert page.locator(".lookupLine[role=row]").count() == 9
            click(page, ".lookupNav [data-target=next]")
        assert page.locator(".lookupLine[role=row]").count() == 2
        assert "备用 16" in page.inner_text(".lookupList") or "C26" in page.inner_text(
            ".lookupList"
        )
        click(page, ".lookupNav [data-target=prev]")
        click(page, ".lookupTabs [data-target=skipped]")
        cancel(page)
        close(p)
        assert p.wait(timeout=10) == 0
    print("PASS preview pagination", flush=True)


def builtin(folder, exe, tag):
    dest = folder / f"practice-{tag}.xlsx"
    with native(["--lang", tag], exe=exe) as (page, p):
        size(page, 405, 432, 1.25)
        assert page.evaluate("$('home').scrollWidth<=$('home').clientWidth + 1")
        click(page, "#lookupDemo")
        assert page.evaluate(
            "doc.canMatch && cmd.selectionEnd-cmd.selectionStart===cmd.value.length && document.activeElement===cmd"
        )
        page.keyboard.press("Enter")
        wait(page)
        assert (
            page.locator(".lookupTabs [data-target=found]").inner_text().endswith("7")
        )
        click(page, "#dlgActions .primary")
        assert "B5" in page.inner_text("#noticeAction")
        click(page, "#noticeAction")
        until(page, "active?.dataset.address === 'B5'")
        if tag == "zh-CN":
            enter(page, "把这一格改成手动确认")
            assert val(page, "B5") == "手动确认" and val(page, "C5") == ""
            click(page, "#undo")
            assert val(page, "B5") == ""
        page.keyboard.press("Control+s")
        choose(p, dest)
        wait(page)
        assert page.evaluate("doc.copySaved && !doc.unsaved"), page.inner_text(
            "#noticeText"
        )
        close(p)
        assert p.wait(timeout=10) == 0
    wb = load_workbook(dest)
    try:
        assert len(wb.worksheets) == 2
        a, b = wb.worksheets
        assert a["B2"].value == b["B4"].value
        assert a["C2"].value == 39.9 and a["A2"].value == "001"
        assert a["C4"].value == 32
        assert not a["C5"].value and not a["B6"].value
    finally:
        wb.close()
    print("PASS builtin", tag, "two-sheet export and correction handoff", flush=True)


def ambiguous(folder, exe):
    path = folder / "ambiguous.xlsx"
    build(path)
    wb = load_workbook(path)
    wb.copy_worksheet(wb.worksheets[1]).title = "旧资料"
    wb.save(path)
    wb.close()
    with native([str(path)], exe=exe) as (page, p):
        enter(page, "按货号补全单价")
        assert page.locator(".lookupFields").count()
        assert not page.locator(".lookupFields").is_visible()
        page.locator("#dlgBody select").first.select_option("商品资料")
        assert page.locator(".lookupFields input:checked").count() == 1
        assert page.locator(".lookupFields input:checked").input_value() == "单价"
        click(page, "#dlgActions .primary")
        assert (
            page.locator(".lookupTabs [data-target=found]").inner_text().endswith("3")
        )
        cancel(page)
        close(p)
        assert p.wait(timeout=10) == 0
    print("PASS ambiguous source preserves requested key and fields", flush=True)


def run():
    folder = Path(mkdtemp(dir=QA, prefix="matching-"))
    print("Test workspace", folder, flush=True)
    src = folder / "发货清单.xlsx"
    build(src)
    before = src.read_bytes()
    exe = (
        Path(sys.argv[sys.argv.index("--app") + 1]).resolve()
        if "--app" in sys.argv
        else EXE
    )
    for tag in TAGS[:1] if "--short" in sys.argv else TAGS:
        check_lang(folder, tag, exe, "--speech" in sys.argv)
        builtin(folder, exe, tag)
        assert src.read_bytes() == before
    paged(folder, exe)
    ambiguous(folder, exe)
    if "--excel" in sys.argv:
        from excel_native import opened, owned_excel

        with owned_excel() as excel:
            with (
                opened(excel, folder / "发货清单-zh-CN.xlsx", True) as book,
            ):
                tab = book.Worksheets(1)
                assert (
                    tab.Range("B2").Value2 == "风铃茶杯"
                    and tab.Range("C2").Value2 == 39.9
                )
                assert tab.Range("B5").Value2 is None
                assert book.Worksheets(2).Range("C3").Value2 == 39
            with (
                opened(excel, folder / "practice-zh-CN.xlsx", True) as book,
            ):
                assert book.Worksheets.Count == 2
                assert book.Worksheets(1).Range("B2").Value2 == "风铃茶杯"
                assert book.Worksheets(1).Range("C2").Value2 == 39.9
                assert book.Worksheets(2).Range("B4").Value2 == "风铃茶杯"
        print("PASS normal Excel open", flush=True)
    assert before == src.read_bytes()


if __name__ == "__main__":
    run()
