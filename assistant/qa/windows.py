"""Native smoke tests. Window operations are restricted to a child process we just created."""

import time
from pathlib import Path
from tempfile import mkdtemp

import office
import win32con as w
import win32gui as gui
import win32process

from desktop import QA, click, enter, native, synth, until, val, wait


def owned(p, name=None):
    windows = []
    if p.poll() is not None:
        return []

    def inspect(handle, _):
        if (
            win32process.GetWindowThreadProcessId(handle)[1] == p.pid
            and gui.IsWindowVisible(handle)
            and (not name or gui.GetClassName(handle) == name)
        ):
            windows.append(handle)

    gui.EnumWindows(inspect, None)
    return windows


def dialog(p, timeout=5):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        dialogs = owned(p, "#32770")
        if dialogs:
            time.sleep(0.19)
            return dialogs[-1]
        time.sleep(0.06)
    raise RuntimeError("No dialog owned by disposable assistant")


def choose(p, path):
    h = dialog(p)
    fields = []

    def child(c, _):
        if (
            gui.GetClassName(c) == "Edit"
            and gui.IsWindowVisible(c)
            and gui.GetDlgCtrlID(c) in (1001, 1148)
        ):
            fields.append(c)

    end = time.monotonic() + 2
    while not fields and time.monotonic() < end:
        gui.EnumChildWindows(h, child, None)
        if not fields:
            time.sleep(0.05)
    assert len(fields) == 1, fields
    assert path.resolve().is_relative_to(QA.resolve())
    gui.SendMessage(fields[0], w.WM_SETTEXT, 0, str(path))
    time.sleep(0.13)
    button = gui.GetDlgItem(h, w.IDOK)
    assert win32process.GetWindowThreadProcessId(button)[1] == p.pid
    gui.PostMessage(button, w.BM_CLICK, 0, 0)


def confirm(p, accept):
    h = dialog(p)
    key = w.IDOK if accept else w.IDCANCEL
    b = gui.GetDlgItem(h, key)
    assert win32process.GetWindowThreadProcessId(b)[1] == p.pid
    gui.PostMessage(b, w.BM_CLICK, 0, 0)
    until_closed = time.monotonic() + 5
    while gui.IsWindow(h) and time.monotonic() < until_closed:
        time.sleep(0.025)
    assert not gui.IsWindow(h)
    time.sleep(0.12)


def close(p):
    for h in owned(p):
        if gui.GetWindowText(h) in (
            "轻划助手",
            "Snapling Assistant",
            "Snapling アシスタント",
            "Snapling 도우미",
        ):
            gui.PostMessage(h, w.WM_CLOSE, 0, 0)
            return
    raise AssertionError("preview not found")


def save_tests():
    folder = Path(mkdtemp(dir=QA, prefix="读写-"))
    office.create(folder)
    original = folder / "orders.xlsx"
    source = original.read_bytes()
    with native([str(original)]) as (page, p):
        assert page.evaluate("doc.name") == original.name
        enter(page, "把空白运费填成6")
        enter(page, "计算实付，单价乘以数量加运费")
        assert page.evaluate("view.changed") == 6
        assert float(val(page, "G2")) == 45.9
        page.locator("#copy").click()
        choose(p, folder / "result.xlsx")
        wait(page)
        assert original.read_bytes() == source and page.evaluate("!doc.unsaved")
        office.verify(folder)
        print("PASS: native Save As preserved the original", flush=True)
        page.locator("#saveMenu").click()
        page.locator("#menu button").last.click()
        confirm(p, False)
        wait(page)
        assert original.read_bytes() == source and len(list(folder.glob("*.xlsx"))) == 2
        print(
            "PASS: rejecting the write left no backup and no side effects", flush=True
        )
        page.locator("#saveMenu").click()
        page.locator("#menu button").last.click()
        confirm(p, True)
        wait(page)
        backup = list(folder.glob("*backup*.xlsx"))
        assert len(backup) == 1 and backup[0].read_bytes() == source, page.evaluate(
            "document.querySelector('#notice').innerText"
        )
        assert not original.stat().st_file_attributes & 0x100
        import openpyxl

        actual = openpyxl.load_workbook(original)
        assert actual["订单"]["G2"].value == 45.9 and actual["订单"]["D2"].value == 6
        assert not page.evaluate("doc.unsaved") and page.evaluate("view.changed") == 0
        print(
            "PASS: approved overwrite, original backup, non-temporary target",
            flush=True,
        )
        close(p)
        assert p.wait(timeout=8) == 0
        print("PASS: closed natively", flush=True)


def external_change():
    folder = Path(mkdtemp(dir=QA, prefix="并发-"))
    office.create(folder)
    original = folder / "orders.xlsx"
    with native([str(original)]) as (page, p):
        enter(page, "把空白运费填成6")
        assert page.evaluate("doc.unsaved")
        page.locator("#saveMenu").click()
        page.locator("#menu button").last.click()
        dialog(p)
        # Simulate a second editor while the user is reading the confirmation.
        import xlsxwriter

        with xlsxwriter.Workbook(original) as other:
            other.add_worksheet().write_column(0, 0, ["另一位用户", "新值"])
        edited = original.read_bytes()
        confirm(p, True)
        wait(page)
        assert page.evaluate(
            "doc.unsaved && !document.getElementById('notice').hidden && document.getElementById('noticeText').innerText === t('conflict')"
        )
        assert original.read_bytes() == edited and not list(folder.glob("*backup*"))
        close(p)
        confirm(p, False)
        assert p.poll() is None
        close(p)
        confirm(p, True)
        assert p.wait(timeout=6) == 0
        print(
            "PASS: change during approval blocked, draft intact, discard-confirmation cancel/approve"
        )


def voice_tests():
    import psutil

    with native(pcm=synth()) as (page, p):
        click(page, "#demo")
        page.press("#command", "Enter")
        wait(page)
        enter(page, "计算实付，单价乘以数量加运费")
        assert float(val(page, "F2")) == 87.8
        page.locator("#mic").click()
        until(page, "voice==='listening'")
        page.wait_for_timeout(740)
        assert any(
            c.name() == "snapling-listen.exe" for c in psutil.Process(p.pid).children()
        )
        click(page, "#finishVoice")
        assert page.evaluate(
            "cmd.value.includes('运费')&&/(100|一百)元/.test(cmd.value)"
        )
        assert float(val(page, "F2")) == 87.8  # dictation does not auto-send
        page.press("#command", "Enter")
        wait(page)
        assert float(val(page, "F2")) == 85.8
        page.locator('[data-address="C2"]').dblclick()
        page.fill("#grid input", "3")
        page.press("#grid input", "Enter")
        wait(page)
        assert float(val(page, "F2")) == 119.7 and float(val(page, "D2")) == 0
        click(page, "#undo")
        assert float(val(page, "F2")) == 85.8 and float(val(page, "D2")) == 6
        click(page, "#redo")
        assert float(val(page, "F2")) == 119.7
        print(
            "PASS: typed, voice (real ASR on synthetic speech), pointer edit, undo/redo"
        )
        page.fill("#command", "保留这一句")
        page.keyboard.press("Alt+m")
        until(page, "voice==='listening'")
        page.keyboard.press("Escape")
        wait(page)
        assert page.evaluate("cmd.value==='保留这一句'")
        page.fill("#command", "")
        b = page.locator("#mic").bounding_box()
        page.mouse.move(b["x"] + b["width"] / 2, b["y"] + b["height"] / 2)
        page.mouse.down()
        until(page, "voice==='listening'")
        page.wait_for_timeout(700)
        page.mouse.move(70, 70)
        page.mouse.up()
        wait(page)
        assert page.evaluate("cmd.value.includes('运费')")
        assert not any(
            c.name() == "snapling-listen.exe" for c in psutil.Process(p.pid).children()
        )
        print(
            "PASS: keyboard start, Esc cancellation, hold and release away from button, worker reaped"
        )
        close(p)
        confirm(p, True)
        assert p.wait(timeout=6) == 0


def review_tests():
    import openpyxl

    folder = Path(mkdtemp(dir=QA, prefix="连贯-"))
    with native(["--demo"]) as (page, p):
        page.press("#command", "Enter")
        wait(page)
        enter(page, "计算实付单价乘以数量加运费")
        click(page, "#activityAction")
        assert page.locator("dialog .changeLine").count() == 13
        assert page.locator("dialog .changeLine").nth(1).text_content().startswith("F1")
        page.locator("dialog .diffStats button").last.click()
        wait(page)
        page.locator("dialog .changeLine").last.click()
        wait(page)
        assert page.evaluate("document.activeElement.dataset.address") == "F8"
        for i, mouse in [(3, True), (4, False)]:
            page.locator('[data-address="C2"]').dblclick()
            page.fill("#grid input", str(i))
            if mouse:
                page.locator("#copy").click()
            else:
                page.keyboard.press("Control+s")
            dst = folder / f"result-{i}.xlsx"
            choose(p, dst)
            wait(page)
            assert openpyxl.load_workbook(dst).active["C2"].value == i
        close(p)
        assert p.wait(timeout=5) == 0
        print(
            "PASS: diff pagination, jump, pointer save and Ctrl+S during inline editing"
        )


def layout_tests():
    from shutil import copyfile

    from desktop import ROOT, size

    for i, tag in enumerate(["zh-CN", "en-US", "ja-JP", "ko-KR"]):
        folder = Path(mkdtemp(dir=QA, prefix=tag + "-"))
        skill = folder / "SKILL.md"
        bulk = folder / "bulk-price.snapling-action"
        copyfile(ROOT / "examples" / tag / "sample-orders" / skill.name, skill)
        copyfile(ROOT / "examples" / bulk.name, bulk)
        with native(["--lang", tag]) as (page, p):
            assert page.evaluate("lang") == i
            for width, height in [(884, 676), (405, 432), (520, 560)]:
                size(page, width, height, 1.5)
                assert page.evaluate("""['home','app','composer'].every(id=>{
                    const e=document.getElementById(id);return e.scrollWidth<=e.clientWidth+1
                })""")
            click(page, "#demo")
            assert page.evaluate("!!cmd.value")
            for ix, path in enumerate([skill, bulk]):
                page.locator("#more").click()
                page.locator("#menu button").nth(1).click()
                page.locator("#dlgActions button.primary").click()
                choose(p, path)
                until(page, "dlg.open&&!pending")
                assert page.evaluate("state.plugins.length") == ix
                click(page, "#dlgActions button.primary")
                assert page.evaluate("state.plugins.length") == ix + 1
                page.locator("#actions").click()
                page.locator("#menu button").filter(
                    has_text=page.evaluate(
                        "state.plugins.find(p=>p.kind==='"
                        + ("skill" if ix == 0 else "wasm")
                        + "').title"
                    )
                ).click()
                if ix:
                    click(page, "#dlgActions button.primary")
                wait(page)
            assert float(val(page, "F2")) == 87.8 and float(val(page, "H2")) == 39.9
            enter(page, "C2=3")
            assert float(val(page, "H2")) == 35.91
            assert page.evaluate(
                "['bar','work','app','composer'].every(id=>{const e=document.getElementById(id);return e.scrollWidth<=e.clientWidth+2})"
            )
            page.locator("#actions").click()
            page.locator("#menu button").first.click()
            until(page, "dlg.open")
            assert page.evaluate(
                "document.querySelector('dialog').scrollWidth<=document.querySelector('dialog').clientWidth+1"
            )
            page.keyboard.press("Escape")
            close(p)
            confirm(p, True)
            assert p.wait(timeout=5) == 0
            print("PASS: locale, layout, native file chooser, skills and Wasm in", tag)


if __name__ == "__main__":
    save_tests()
    external_change()
    voice_tests()
    review_tests()
    layout_tests()
