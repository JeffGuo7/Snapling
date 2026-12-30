"""Minimize only a synthetic, private WebView2; verify IPC and unsaved state."""

import time

import win32con
import win32gui
from windows import close, confirm, owned

from desktop import click, enter, native, until, val, wait


def check():
    with native(["--demo"]) as (page, p):
        window = next(h for h in owned(p) if win32gui.GetWindowText(h) == "轻划助手")

        def restore(pause):
            win32gui.ShowWindow(window, win32con.SW_MINIMIZE)
            assert win32gui.IsIconic(window)
            time.sleep(pause)
            win32gui.ShowWindow(window, win32con.SW_RESTORE)
            assert not win32gui.IsIconic(window)
            until(page, "!!doc&&!pending&&!document.hidden")

        enter(page, "计算实付")
        for delay in [1.2, 0.012, 0.016, 0.07, 0.2]:
            restore(delay)
            assert page.evaluate("state.question?.count===3&&!doc.unsaved")
        enter(page, "八元")
        assert val(page, "F2") == "87.8"
        page.fill("#command", "汇总实付")
        for delay in [1.4, 0.025, 0.05, 0.07]:
            restore(delay)
            assert page.evaluate("doc.unsaved&&cmd.value==='汇总实付'")
        page.press("#command", "Enter")
        wait(page)
        assert page.evaluate("dlg.open")
        restore(0.1)
        assert page.evaluate("dlg.open")
        page.keyboard.press("Escape")
        click(page, "#undo")
        assert page.evaluate("!doc.unsaved")
        click(page, "#redo")
        assert val(page, "F2") == "87.8"
        page.locator('[data-address="C2"]').dblclick()
        page.fill("#grid input", "3")
        restore(0.25)
        if page.locator("#grid input").count():
            page.press("#grid input", "Enter")
        wait(page)
        assert val(page, "F2") == "127.7"
        close(p)
        confirm(p, False)
        assert val(page, "F2") == "127.7"
        start = time.monotonic()
        close(p)
        confirm(p, True)
        # Do not wake the window with mouse, focus or keyboard events.
        # Native discard confirmation should finish the event batch itself.
        deadline = time.monotonic() + 1.5
        while (
            p.poll() is None
            and win32gui.IsWindowVisible(window)
            and time.monotonic() < deadline
        ):
            time.sleep(0.02)
        assert p.poll() is not None or not win32gui.IsWindowVisible(window)
        assert p.wait(timeout=12) == 0
        print(
            "PASS fast and delayed restores, question, draft, modal, editing, cancel close, exit in",
            round(time.monotonic() - start, 2),
        )


if __name__ == "__main__":
    check()
