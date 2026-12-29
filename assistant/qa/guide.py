"""Cautious assistance on an unknown sheet and user-initiated save by voice."""

from pathlib import Path
from tempfile import TemporaryDirectory

import openpyxl
import win32con
import win32gui
from sample import create
from windows import choose, close, dialog

from desktop import QA, capture, click, enter, native, size, synth, until, val, wait


def run(folder):
    source = folder / "春季订单.xlsx"
    out = folder / "核对结果.xlsx"
    create(source)
    before = source.read_bytes()
    with native([source], pcm=synth("synthesis-copy/task-1.wav")) as (page, p):
        enter(page, "帮我把这个表格的这些信息做好")
        until(page, "dlg.open")
        assert not page.evaluate("doc.unsaved")
        assert "A2" in page.inner_text("dialog") and "D2" in page.inner_text("dialog")
        assert "100" not in page.inner_text("#suggestions")
        capture(page, "quick-fix")
        size(page, 405, 432, 1.5)
        page.locator("dialog .fixes button").last.click()
        assert page.input_value("dialog select") == "@D"
        assert page.evaluate(
            "document.activeElement===document.querySelector('dialog input')"
        )
        page.fill("dialog input", "8")
        click(page, "#dlgActions .primary")
        assert val(page, "D2") == "8" and page.evaluate("view.changed===3")
        click(page, "#undo")
        page.locator("#actions").click()
        page.locator("#menu button").filter(
            has_text=page.evaluate("t('calculate')")
        ).click()
        page.locator("dialog input").first.fill("实付")
        page.locator("dialog input").last.fill("[单价]*[数量]+[运费]")
        click(page, "#dlgActions .primary")
        assert page.evaluate("state.question.count===3")
        enter(page, "8元")
        assert val(page, "F2") == "87.8"
        page.keyboard.press("Alt+m")
        until(page, "voice==='listening'")
        page.keyboard.press("Alt+m")
        until(page, "!voice&&cmd.value.includes('保存副本')")
        assert list(folder.glob("*.xlsx")) == [source]
        assert page.evaluate("!pending&&doc.unsaved")
        page.press("#command", "Enter")
        picker = dialog(p)
        win32gui.PostMessage(
            win32gui.GetDlgItem(picker, win32con.IDCANCEL), win32con.BM_CLICK, 0, 0
        )
        wait(page)
        assert page.evaluate("doc.unsaved&&cmd.value.includes('保存副本')")
        assert list(folder.glob("*.xlsx")) == [source]
        synth("synthesis-copy/task-2.wav")
        page.fill("#command", "")
        page.keyboard.press("Alt+m")
        until(page, "voice==='listening'")
        page.keyboard.press("Alt+m")
        until(page, "!voice&&cmd.value.includes('另存一份')")
        page.press("#command", "Enter")
        choose(p, out)
        wait(page)
        assert out.is_file() and not page.input_value("#command")
        assert page.evaluate("!doc.unsaved")
        assert source.read_bytes() == before
        book = openpyxl.load_workbook(out)
        sheet = book.active
        assert sheet["F2"].value == 87.8 and sheet["F8"].value == 57
        assert sheet["F2"].number_format == sheet["B2"].number_format
        close(p)
        assert p.wait(timeout=12) == 0
        print(
            "PASS inspection, manual formula, local question, voice save, cancel and reopen, source untouched"
        )


if __name__ == "__main__":
    with TemporaryDirectory(dir=QA, prefix="guide-") as tmp:
        run(Path(tmp))
