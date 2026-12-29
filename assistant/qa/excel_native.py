"""Opt-in compatibility test for the Windows Excel window bridge.

Never attaches to a user's instance. Only use after closing Excel. Launches
one isolated test instance and targets only generated workbooks, keeping
them out of recent documents. Does not need an add-in or a development
runtime in the Snapling installation.
"""

import os
import time
from contextlib import contextmanager
from pathlib import Path
from tempfile import mkdtemp

import office
import psutil
import pythoncom
import win32com.client
import win32process
from windows import choose, close

from desktop import EXE, QA, click, native, until, val, wait


def pid(wb):
    return win32process.GetWindowThreadProcessId(int(wb.Hwnd))[1]


def running():
    return {
        proc.pid
        for proc in psutil.process_iter(["name"])
        if (proc.info["name"] or "").casefold() == "excel.exe"
    }


@contextmanager
def owned_excel():
    # Quit() may return before a previous disposable instance disappears
    # from the process list. Observe only, never close an existing session.
    end = time.monotonic() + 3
    before = running()
    while before and time.monotonic() < end:
        time.sleep(0.1)
        before = running()
    if before:
        raise RuntimeError(
            "Close Excel before running this isolated compatibility test"
        )
    pythoncom.CoInitialize()
    app = win32com.client.DispatchEx("Excel.Application")
    ident = pid(app)
    if ident in before or app.Workbooks.Count != 0:
        raise RuntimeError("Refusing to touch an existing Excel session")
    try:
        app.AutomationSecurity = 3
        app.EnableEvents = False
        app.DisplayAlerts = False
        os.environ["SNAPLING_QA_EXCEL_PID"] = str(ident)
        yield app
    finally:
        os.environ.pop("SNAPLING_QA_EXCEL_PID", None)
        app.EnableEvents = True
        app.DisplayAlerts = True
        if app.Workbooks.Count == 0:
            app.Quit()
        pythoncom.CoUninitialize()


@contextmanager
def opened(excel, path, readonly=False):
    assert path.resolve().is_relative_to(QA.resolve())
    book = excel.Workbooks.Open(
        str(path),
        UpdateLinks=0,
        ReadOnly=readonly,
        AddToMru=False,
        CorruptLoad=0,  # xlNormalLoad. Do not attempt repair or data recovery.
        IgnoreReadOnlyRecommended=True,
    )
    try:
        yield book
    finally:
        book.Close(SaveChanges=False)


def probe(page, name, expect=1):
    click(page, "#excel")
    until(page, "document.querySelector('dialog').open")
    items = page.locator("button.excelOption")
    assert items.count() == expect, items.count()
    picked = items.filter(has_text=name)
    assert picked.count() == 1
    picked.click()
    wait(page)


def verify_book(excel, path):
    with opened(excel, path, True) as result:
        assert result.Worksheets.Count == 2
        orders = result.Worksheets("订单")
        assert orders.Range("D2").Value2 == 6 and orders.Range("D4").Value2 is None
        assert (
            orders.Range("D2").NumberFormat == orders.Range("D3").NumberFormat
            and "#,##0.00" in orders.Range("D2").NumberFormat
        )
        assert orders.Range("A2").Value2 == "0001"
        assert not orders.Range("E2").HasFormula
        assert orders.Range("E2").Value2 == "=文字"
        assert orders.Range("F2").Formula == "=B2*C2"
        assert abs(orders.Range("G2").Value2 - 45.9) < 1e-6
        assert orders.Range("G3").Value2 == 17
        assert orders.Range("G4").Value2 is None
        assert orders.Range("G5").Value2 == 36
        assert orders.Range("A4").EntireRow.Hidden
        assert orders.Range("C3").Validation.Type == 1
        assert orders.AutoFilterMode
        assert orders.AutoFilter.Range.Columns.Count == 7
        assert orders.Range("G1").Interior.Color == orders.Range("A1").Interior.Color
        assert orders.Range("G2").NumberFormat == orders.Range("D2").NumberFormat
        assert result.Worksheets("说明").ChartObjects().Count == 1
        assert str(result.Worksheets("说明").Range("B2").Formula).endswith("B2*2")
        assert not result.FullName.lower().endswith(".xlsm")
        print(
            "PASS Excel opened, recalculated, validation/formula/chart/text/hidden row retained"
        )


def test():
    folder = Path(mkdtemp(dir=QA, prefix="Excel-"))
    office.create(folder)
    a = folder / "orders.xlsx"
    b = folder / "different.xlsx"
    b.write_bytes(a.read_bytes())
    original = a.read_bytes()
    # Test like a regular app. Some Windows source trees inherit a low
    # integrity label and cannot exchange messages with desktop Office.
    runtime = Path(os.environ["LOCALAPPDATA"]) / "Snapling-Lab" / "QA"
    runtime.mkdir(parents=True, exist_ok=True)
    preview = runtime / "snapling-assistant.exe"
    preview.write_bytes(EXE.read_bytes())
    with owned_excel() as excel:
        with opened(excel, a) as first, opened(excel, b) as second:
            first.Worksheets("说明").Activate()
            second.Worksheets("订单").Activate()
            excel.Visible = True
            time.sleep(0.5)
            with native(exe=preview) as (page, p):
                probe(page, "orders", 2)
                print(
                    "sheet",
                    page.evaluate("doc?.sheet"),
                    page.evaluate("document.getElementById('noticeText').innerText"),
                )
                assert page.evaluate("doc?.sheet===1&&doc?.copyOnly&&!doc?.canReplace")
                assert page.evaluate("doc.name") == "orders.xlsx"
                page.evaluate("request('close')")
                wait(page)
                first.Worksheets("订单").Activate()
                first.Worksheets("订单").Range("D2").Value2 = 321
                assert not first.Saved
                probe(page, "orders", 2)
                assert page.evaluate(
                    "!doc&&document.getElementById('noticeText').innerText===t('excelUnsaved')"
                )
                assert first.Worksheets("订单").Range("D2").Value2 == 321
                print(
                    "PASS scoped multiple Excel windows, active worksheet, pending edit refused"
                )
                close(p)
                assert p.wait(timeout=5) == 0
        assert a.read_bytes() == original
        with opened(excel, a) as first:
            real = first.Worksheets("订单")
            real.Activate()
            real.Range("C2:C3").Select()
            with native(exe=preview) as (page, p):
                probe(page, "orders")
                assert page.evaluate("!active&&doc.copyOnly")
                page.evaluate("request('close')")
                wait(page)
                real.Range("C3").Select()
                probe(page, "orders")
                assert page.evaluate("active?.dataset.address==='C3'"), page.evaluate(
                    "[state.target,active?.dataset.address]"
                )
                from desktop import enter

                enter(page, "把这一格改成五件")
                assert val(page, "C3") == "5" and val(page, "C2") == "2"
                assert real.Range("C3").Value2 == 1 and first.Saved
                enter(page, "撤销")
                page.evaluate("request('close')")
                wait(page)
                assert not page.evaluate(
                    "document.querySelector('#grid').textContent||active"
                )
                print(
                    "PASS single-cell handoff, multiple selection ignored, original Excel values unchanged"
                )
                page.fill("#command", "把当前表格里的空白运费填成6元")
                page.press("#command", "Enter")
                until(page, "document.querySelector('dialog').open")
                page.locator("button.excelOption").click()
                until(page, "!pending&&view?.changed===2")
                assert float(val(page, "D2")) == 6
                from desktop import enter

                enter(page, "计算实付，单价乘以数量加运费")
                assert float(val(page, "G2")) == 45.9
                page.locator("#copy").click()
                choose(p, folder / "result.xlsx")
                wait(page)
                assert first.Worksheets("订单").Range("D2").Value2 is None
                assert first.Saved and not page.evaluate("doc.unsaved")
                close(p)
                assert p.wait(timeout=5) == 0
        assert original == a.read_bytes()
        office.verify(folder)
        verify_book(excel, folder / "result.xlsx")
    print("PASS isolated Excel test", folder)


if __name__ == "__main__":
    test()
