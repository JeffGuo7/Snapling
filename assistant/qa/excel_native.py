"""Opt-in compatibility test for the Windows Excel window bridge.

Never attaches to a user's instance. Only use after closing Excel. Launches
one isolated test instance and targets only generated workbooks, keeping
them out of recent documents. Does not need an add-in or a development
runtime in the Snapling installation.
"""
from contextlib import contextmanager
from tempfile import mkdtemp
from pathlib import Path
import os
import time
import psutil
import pythoncom
import win32com.client
import win32process
import office
from desktop import EXE, QA, native, click, wait, val, until
from windows import choose,close


def pid(wb):
    return win32process.GetWindowThreadProcessId(int(wb.Hwnd))[1]


def running():
    return {proc.pid for proc in psutil.process_iter(['name']) if (proc.info["name"] or "").casefold()=="excel.exe"}


@contextmanager
def owned_excel():
    before=running()
    if before:
        raise RuntimeError("Close Excel before running this isolated compatibility test")
    pythoncom.CoInitialize()
    app=win32com.client.DispatchEx("Excel.Application")
    ident=pid(app)
    if ident in before or app.Workbooks.Count!=0:
        raise RuntimeError("Refusing to touch an existing Excel session")
    try:
        app.AutomationSecurity=3
        app.EnableEvents=False
        app.DisplayAlerts=False
        os.environ["SNAPLING_QA_EXCEL_PID"]=str(ident)
        yield app
    finally:
        os.environ.pop("SNAPLING_QA_EXCEL_PID",None)
        app.EnableEvents=True
        app.DisplayAlerts=True
        if app.Workbooks.Count==0:
            app.Quit()
        pythoncom.CoUninitialize()


@contextmanager
def opened(excel, path, readonly=False):
    assert path.resolve().is_relative_to(QA.resolve())
    book=excel.Workbooks.Open(str(path), UpdateLinks=0,ReadOnly=readonly, AddToMru=False,IgnoreReadOnlyRecommended=True)
    try:
        yield book
    finally:
        book.Close(SaveChanges=False)


def probe(page,name,expect=1):
    click(page,"#excel")
    until(page,"document.querySelector('dialog').open")
    items=page.locator("button.excelOption")
    assert items.count()==expect, items.count()
    picked=items.filter(has_text=name)
    assert picked.count()==1
    picked.click()
    wait(page)


def verify_book(excel, path):
    with opened(excel,path,True) as result:
        assert result.Worksheets.Count==2
        orders=result.Worksheets("订单")
        assert orders.Range("D2").Value2==6 and orders.Range("D4").Value2 is None
        assert orders.Range("D2").NumberFormat=="0.00"
        assert orders.Range("A2").Value2=="0001"
        assert not orders.Range("E2").HasFormula
        assert orders.Range("E2").Value2=="=文字"
        assert orders.Range("F2").Formula=="=B2*C2"
        assert abs(orders.Range("G2").Value2-45.9)<1e-6
        assert orders.Range("G3").Value2==17
        assert orders.Range("G4").Value2 is None
        assert orders.Range("G5").Value2==36
        assert orders.Range("A4").EntireRow.Hidden
        assert orders.Range("C3").Validation.Type==1
        assert orders.AutoFilterMode
        assert result.Worksheets("说明").ChartObjects().Count==1
        assert str(result.Worksheets("说明").Range("B2").Formula).endswith("B2*2")
        assert not result.FullName.lower().endswith(".xlsm")
        print("PASS Excel opened, recalculated, validation/formula/chart/text/hidden row retained")


def test():
    folder=Path(mkdtemp(dir=QA,prefix="Excel-"))
    office.create(folder)
    a=folder/"orders.xlsx"
    b=folder/"different.xlsx"
    b.write_bytes(a.read_bytes())
    original=a.read_bytes()
    # Test like a regular app. Some Windows source trees inherit a low
    # integrity label and cannot exchange messages with desktop Office.
    runtime=Path(os.environ["LOCALAPPDATA"])/"Snapling-Lab"/"QA"
    runtime.mkdir(parents=True,exist_ok=True)
    preview=runtime/"snapling-assistant.exe"
    preview.write_bytes(EXE.read_bytes())
    with owned_excel() as excel:
        with opened(excel,a) as first, opened(excel,b) as second:
            first.Worksheets("说明").Activate()
            second.Worksheets("订单").Activate()
            excel.Visible=True
            time.sleep(.5)
            with native(exe=preview) as (page,p):
                probe(page,"orders",2)
                print("sheet",page.evaluate("doc?.sheet"),page.evaluate("document.getElementById('noticeText').innerText"))
                assert page.evaluate("doc?.sheet===1&&doc?.copyOnly&&!doc?.canReplace")
                assert page.evaluate('doc.name')=='orders.xlsx'
                page.evaluate("request('close')");wait(page)
                first.Worksheets("订单").Activate()
                first.Worksheets("订单").Range("D2").Value2=321
                assert not first.Saved
                probe(page,"orders",2)
                assert page.evaluate("!doc&&document.getElementById('noticeText').innerText===t('excelUnsaved')")
                assert first.Worksheets("订单").Range("D2").Value2==321
                print("PASS scoped multiple Excel windows, active worksheet, pending edit refused")
                close(p);assert p.wait(timeout=5)==0
        assert a.read_bytes()==original
        with opened(excel,a) as first:
            with native(exe=preview) as (page,p):
                page.fill("#command","把当前表格里的空白运费填成6元")
                page.press("#command","Enter")
                until(page,"document.querySelector('dialog').open")
                page.locator("button.excelOption").click()
                until(page,"!pending&&view?.changed===2")
                assert float(val(page,"D2"))==6
                from desktop import enter
                enter(page,"计算实付，单价乘以数量加运费")
                assert float(val(page,"G2"))==45.9
                page.locator("#copy").click()
                choose(p,folder/"result.xlsx");wait(page)
                assert first.Worksheets("订单").Range("D2").Value2 is None
                assert first.Saved and not page.evaluate("doc.unsaved")
                close(p);assert p.wait(timeout=5)==0
        assert original==a.read_bytes()
        office.verify(folder)
        verify_book(excel,folder/"result.xlsx")
    print("PASS isolated Excel test",folder)


if __name__=="__main__":
    test()
