"""Drive only a disposable Windows preview and synthetic input, never the resident launcher."""

import json
import os
import socket
import struct
import subprocess
import time
import urllib.request
import wave
from contextlib import contextmanager
from pathlib import Path

import psutil
from playwright.sync_api import Error as PlaywrightError
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
QA = ROOT.parent / "target" / "studio-qa"
QA.mkdir(parents=True, exist_ok=True)
EXE = ROOT / "target" / "debug" / "snapling-assistant.exe"


def until(page, check, timeout=8):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        try:
            if page.evaluate(check):
                return
        except PlaywrightError as exc:
            if "Execution context was destroyed" not in str(exc):
                raise
        page.wait_for_timeout(35)
    raise AssertionError("timeout " + check)


def synth(file="task-2.wav"):
    with wave.open(str(QA / file), "rb") as w:
        assert w.getsampwidth() == 2 and w.getnchannels() == 1
        path = QA / "command.pcm"
        path.write_bytes(
            struct.pack("<I", w.getframerate()) + w.readframes(w.getnframes())
        )
        return path


@contextmanager
def native(
    args=(),
    exe=EXE,
    pcm=None,
    *,
    reconnect=False,
    ready="!!window.receive && !pending && state.voice !== undefined",
):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    conn = "http://127.0.0.1:" + str(port)
    env = {
        **os.environ,
        "SNAPLING_QA_OFFSCREEN": "1",
        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS": f"--remote-debugging-port={port} --remote-debugging-address=127.0.0.1 --disable-background-networking --disable-renderer-backgrounding --disable-background-timer-throttling --disable-features=CalculateNativeWinOcclusion",
    }
    if pcm:
        env["SNAPLING_TEST_PCM"] = str(pcm)
    started = time.monotonic()
    errors = []
    with sync_playwright() as pw, open(QA / "qa-desktop.log", "ab") as log:
        p = subprocess.Popen(
            [str(exe), *args],
            cwd=exe.parent,
            env=env,
            stdin=subprocess.DEVNULL,
            stdout=log,
            stderr=log,
        )
        try:

            def connect():
                opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
                for j in range(200):
                    assert p.poll() is None, ("unexpected exit", p.returncode)
                    try:
                        pages = json.load(opener.open(conn + "/json/list", timeout=0.2))
                        if any(t.get("type") == "page" for t in pages):
                            break
                    except OSError:
                        pass
                    time.sleep(0.05)
                else:
                    raise RuntimeError("WebView2 debug endpoint not available")
                browser = pw.chromium.connect_over_cdp(conn, timeout=7000)
                page = browser.contexts[0].pages[0]
                page.on("pageerror", lambda e: errors.append(str(e)))
                page.set_default_timeout(5800)
                try:
                    until(
                        page,
                        ready,
                    )
                except Exception:
                    print(
                        "INIT",
                        page.url[:65],
                        page.locator("body").inner_text()[:140],
                        page.evaluate("typeof window.receive"),
                        errors,
                    )
                    raise
                print(
                    "connected",
                    round(time.monotonic() - started, 2),
                    page.evaluate("[innerWidth,innerHeight,devicePixelRatio]"),
                )
                return page

            page = connect()
            yield (page, p, connect) if reconnect else (page, p)
            assert not errors, errors
        finally:
            if p.poll() is None:
                # Close the disposable assistant normally so the native host
                # can release the WebView2 profile. Never confirm OS dialogs
                # that predate the fixture's own close request.
                import win32con
                import win32gui
                import win32process

                handles = []

                def add(handle, _):
                    if win32process.GetWindowThreadProcessId(handle)[
                        1
                    ] == p.pid and win32gui.IsWindowVisible(handle):
                        handles.append((handle, win32gui.GetClassName(handle)))

                win32gui.EnumWindows(add, None)
                titles = {
                    "轻划助手",
                    "Snapling Assistant",
                    "Snapling アシスタント",
                    "Snapling 도우미",
                }
                if (
                    len(handles) == 1
                    and win32gui.GetWindowText(handles[0][0]) in titles
                ):
                    win32gui.PostMessage(handles[0][0], win32con.WM_CLOSE, 0, 0)
                    end = time.monotonic() + 3
                    while p.poll() is None and time.monotonic() < end:
                        handles.clear()
                        win32gui.EnumWindows(add, None)
                        for h, cls in handles:
                            if cls == "#32770" and win32gui.GetWindowText(h) in titles:
                                try:
                                    button = win32gui.GetDlgItem(h, win32con.IDOK)
                                    if (
                                        win32process.GetWindowThreadProcessId(button)[1]
                                        == p.pid
                                    ):
                                        win32gui.PostMessage(
                                            button, win32con.BM_CLICK, 0, 0
                                        )
                                except win32gui.error:
                                    pass
                        time.sleep(0.08)
            if p.poll() is None:
                p.terminate()
                p.wait(timeout=6)


def capture(page, name):
    page.wait_for_timeout(230)
    page.screenshot(path=QA / (name + ".png"), animations="disabled", scale="css")


def size(page, width, height, scale=1.0):
    dev = page.context.new_cdp_session(page)
    dev.send(
        "Emulation.setDeviceMetricsOverride",
        {"width": width, "height": height, "deviceScaleFactor": scale, "mobile": False},
    )
    page.wait_for_timeout(100)


def wait(page):
    until(page, "!pending && !voice")
    page.wait_for_timeout(35)


def click(page, q):
    page.locator(q).click()
    wait(page)


def enter(page, text):
    page.fill("#command", text)
    page.press("#command", "Enter")
    wait(page)


def val(page, addr):
    return page.locator('[data-address="' + addr + '"]').inner_text()


def visuals():
    with native() as (page, p):
        print("voice", page.evaluate("state.voice"))
        capture(page, "home")
        click(page, "#demo")
        capture(page, "demo")
        page.press("#command", "Enter")
        wait(page)
        enter(page, "计算实付，单价乘以数量加运费")
        print("value", val(page, "F2"), page.evaluate("view.changed"))
        capture(page, "applied")
        click(page, "#diff")
        capture(page, "review")
        size(page, 432, 536, 1.5)
        capture(page, "narrow")
        click(page, "#actions")
        capture(page, "actions")
        page.keyboard.press("Escape")
        for i, key in enumerate(["en", "ja", "ko"], 1):
            page.evaluate("(lang)=>request('language',{lang})", i)
            wait(page)
            capture(page, "narrow-" + key)
        print(
            "qa private MB",
            round(psutil.Process(p.pid).memory_info().private / 2**20, 2),
        )


if __name__ == "__main__":
    visuals()
