"""Test WebView teardown and recreation with a real in-memory document."""

import os
import time

import psutil
import win32con
import win32gui
from windows import close, confirm, owned

from desktop import click, enter, native, synth, until, val, wait


def run():
    os.environ["SNAPLING_QA_EARLY_PARK"] = "1"
    with native(
        ["--demo"], pcm=synth("synthesis-answer/task-1.wav"), reconnect=True
    ) as (page, p, connect):
        root = psutil.Process(p.pid)
        handle = next(h for h in owned(p) if win32gui.GetWindowText(h) == "轻划助手")

        def pause():
            assert root.children()
            win32gui.ShowWindow(handle, win32con.SW_MINIMIZE)
            assert win32gui.IsIconic(handle)
            limit = time.monotonic() + 7
            while root.children(recursive=True) and time.monotonic() < limit:
                time.sleep(0.09)
            assert not root.children(recursive=True)
            print(
                "Parked, Rust only",
                round(root.memory_info().private / 2**20, 1),
                "MiB committed",
            )

        def wake():
            start = time.monotonic()
            win32gui.ShowWindow(handle, win32con.SW_RESTORE)
            assert not win32gui.IsIconic(handle)
            page = connect()
            print(
                "Restored in",
                round(time.monotonic() - start, 2),
                "seconds incl. debugger attach",
            )
            return page

        enter(page, "计算实付")
        assert page.evaluate("state.question?.count===3&&!doc.unsaved")
        pause()
        page = wake()
        assert page.evaluate(
            "state.question?.count===3&&!doc.unsaved&&active.dataset.address==='D2'"
        )
        page.keyboard.press("Alt+m")
        until(page, "voice==='listening'")
        page.keyboard.press("Alt+m")
        until(page, "!voice&&cmd.value.includes('8元')")
        page.press("#command", "Enter")
        wait(page)
        assert val(page, "F2") == "87.8"
        click(page, "#pin")
        until(page, "pinned")
        page.fill("#command", "请把这一格改成3件")
        page.evaluate("cmd.setSelectionRange(7,8,'backward')")
        expected = page.evaluate(
            "[state.revision,cmd.value,cmd.selectionStart,cmd.selectionEnd,cmd.selectionDirection,doc.unsaved,view.changed,lang,pinned]"
        )
        pause()
        page = wake()
        assert (
            page.evaluate(
                "[state.revision,cmd.value,cmd.selectionStart,cmd.selectionEnd,cmd.selectionDirection,doc.unsaved,view.changed,lang,pinned]"
            )
            == expected
        )
        click(page, "#pin")
        page.click('[data-address="C2"]')
        page.fill("#command", "把这一格改成3件")
        pause()
        page = wake()
        assert page.evaluate("active.dataset.address==='C2'")
        page.press("#command", "Enter")
        wait(page)
        assert val(page, "F2") == "127.7"
        click(page, "#undo")
        assert val(page, "F2") == "87.8"
        click(page, "#activityAction")
        until(page, "dlg.open")
        win32gui.ShowWindow(handle, win32con.SW_MINIMIZE)
        time.sleep(1.6)
        assert root.children(), "Modal must keep the page alive"
        win32gui.ShowWindow(handle, win32con.SW_RESTORE)
        assert page.evaluate("dlg.open")
        page.keyboard.press("Escape")
        wait(page)
        pause()
        # Even with no page, the native host must remember a dirty draft.
        close(p)
        confirm(p, False)
        assert p.poll() is None
        page = wake()
        assert page.evaluate("view.redo&&doc.unsaved")
        click(page, "#redo")
        assert val(page, "F2") == "127.7"
        close(p)
        confirm(p, True)
        assert p.wait(timeout=12) == 0
        print(
            "PASS lossless sleep, editable speech, dirty guard, modal, pin, selected cell, history"
        )


if __name__ == "__main__":
    run()
