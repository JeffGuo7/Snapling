"""Exercise only the test process and our own temporary window. No global input."""

import ctypes
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
from typing import ClassVar

import psutil
import win32con as c
import win32gui as g
import win32process
import win32ui
from PIL import Image

root = Path(__file__).resolve().parents[1]
output = root.parent / "target" / "dispatch-qa"
u = ctypes.windll.user32
u.SetProcessDPIAware()


def wait(test, seconds=7):
    until = time.monotonic() + seconds
    while time.monotonic() < until:
        g.PumpWaitingMessages()
        value = test()
        if value:
            return value
        time.sleep(0.025)
    raise AssertionError(test)


def window(pid):
    found = []

    def collect(h, _):
        if (
            win32process.GetWindowThreadProcessId(h)[1] == pid
            and g.IsWindowVisible(h)
            and u.GetDlgItem(h, 101)
        ):
            found.append(h)

    g.EnumWindows(collect, None)
    return next(iter(found), None)


def shot(h, name):
    time.sleep(0.18)
    _, _, w, height = g.GetClientRect(h)
    dc = g.GetDC(h)
    screen = win32ui.CreateDCFromHandle(dc)
    mem = screen.CreateCompatibleDC()
    bmp = win32ui.CreateBitmap()
    bmp.CreateCompatibleBitmap(screen, w, height)
    mem.SelectObject(bmp)
    assert u.PrintWindow(h, mem.GetSafeHdc(), 3)
    image = Image.frombuffer(
        "RGB", (w, height), bmp.GetBitmapBits(True), "raw", "BGRX", 0, 1
    )
    mem.DeleteDC()
    screen.DeleteDC()
    g.ReleaseDC(h, dc)
    g.DeleteObject(bmp.GetHandle())
    output.mkdir(exist_ok=True, parents=True)
    image.save(output / (name + ".png"))


class MCP(BaseHTTPRequestHandler):
    calls: ClassVar[list] = []
    changed = False

    def log_message(self, *args):
        pass

    def do_POST(self):
        assert self.path == "/mcp"
        msg = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        method = msg["method"]
        if method == "server/discover":
            self.send_error(404)
            return
        if method == "initialize":
            result = {"protocolVersion": "2025-11-25", "capabilities": {"tools": {}}}
        elif method == "notifications/initialized":
            self.send_response(202)
            self.end_headers()
            return
        elif method == "tools/list":
            if "cursor" in msg["params"]:
                result = {
                    "tools": [
                        {
                            "name": "echo",
                            "description": "changed" if self.changed else "echo",
                            "inputSchema": {
                                "type": "object",
                                "required": ["message"],
                                "properties": {"message": {"type": "string"}},
                            },
                        }
                    ]
                }
            else:
                result = {
                    "tools": [{"name": "clock", "inputSchema": {"type": "object"}}],
                    "nextCursor": "next",
                }
        else:
            assert method == "tools/call"
            self.calls.append(msg["params"])
            result = {"content": [{"type": "text", "text": "echo passed"}]}
        data = json.dumps(
            {"jsonrpc": "2.0", "id": msg["id"], "result": result}
        ).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def panel(exe, lang, server, folder):
    start = time.monotonic()
    with subprocess.Popen(
        [exe, "--lang", lang, "--return-tool"],
        env=dict(os.environ, SNAPLING_QA_OFFSCREEN="1", LOCALAPPDATA=folder),
        stdout=subprocess.PIPE,
    ) as p:
        try:
            h = wait(lambda: window(p.pid))

            def ctl(i):
                return g.GetDlgItem(h, i)

            def value(i):
                buf = ctypes.create_unicode_buffer(20000)
                u.SendMessageW(ctl(i), c.WM_GETTEXT, len(buf), buf)
                return buf.value

            def click(i):
                assert g.IsWindowEnabled(ctl(i)) and g.IsWindowVisible(ctl(i)), (
                    i,
                    value(114),
                )
                g.PostMessage(ctl(i), c.BM_CLICK, 0, 0)
                time.sleep(0.075)

            def run(s):
                u.SendMessageW(ctl(101), c.WM_SETTEXT, 0, s)
                g.PostMessage(ctl(101), c.WM_KEYDOWN, c.VK_RETURN, 0)

            def result(s):
                wait(lambda: g.IsWindowVisible(ctl(102)) and s in value(102))

            wait(lambda: value(120))
            elapsed = round(1000 * (time.monotonic() - start))
            proc = psutil.Process(p.pid)
            assert not proc.children(recursive=True)
            print(
                lang,
                elapsed,
                "ms",
                round(proc.memory_info().private / 2**20, 2),
                "MiB",
                value(120),
                value(121),
                flush=True,
            )
            shot(h, "native-" + lang)
            if lang == "zh-CN":
                assert value(120).startswith("翻译") and value(121).startswith("截图")
                # Only run via an explicitly opted-in debug build with injected PCM.
                if os.environ.get("SNAPLING_TEST_PCM") and (
                    exe == root / "target/debug/snapling-hub.exe"
                    or Path(exe).name == "hub-debug.exe"
                ):
                    u.SendMessageW(ctl(101), c.WM_SETTEXT, 0, "前中后")
                    g.SendMessage(ctl(101), c.EM_SETSEL, 1, 2)
                    g.PostMessage(ctl(103), c.WM_KEYDOWN, c.VK_SPACE, 0)
                    wait(lambda: "正在听" in value(114))
                    time.sleep(0.55)
                    g.PostMessage(ctl(103), c.WM_KEYDOWN, c.VK_SPACE, 0)
                    wait(lambda: "已转写" in value(114), 20)

                    assert (
                        value(101).startswith("前")
                        and value(101).endswith("后")
                        and len(value(101)) > 4
                    )
                    print("Native dictation replaced selection only")
                click(110)
                assert value(116).startswith("2")
                click(109)
                run("计算 6*7")
                result("42")
                click(113)
                assert "42" in value(101)
                run("整理文件")
                result("system.save")
                click(111)
                port = server.server_port
                run(f"mcp {port}")
                result(str(port))
                click(112)
                tool = f"mcp.{port}.echo"
                result(tool)
                click(111)
                run(tool + " 你好")
                result("message")
                shot(h, "native-review")
                assert not MCP.calls
                click(112)
                result("echo passed")
                assert MCP.calls == [{"name": "echo", "arguments": {"message": "你好"}}]
                click(111)
                run(tool + " again")
                result("message")
                MCP.changed = True
                click(112)
                wait(lambda: "已变更" in value(114))
                assert len(MCP.calls) == 1
                run("disconnect " + str(port))
                result("已断开")
                click(111)
                title = "snapling_test_frame_" + str(p.pid)
                wc = g.WNDCLASS()
                wc.lpszClassName = title
                wc.lpfnWndProc = g.DefWindowProc
                wc.hInstance = 0
                g.RegisterClass(wc)
                dummy = g.CreateWindow(
                    title,
                    title,
                    c.WS_OVERLAPPEDWINDOW | c.WS_VISIBLE,
                    -10000,
                    -10000,
                    210,
                    130,
                    0,
                    0,
                    0,
                    None,
                )
                try:
                    run("最大化 " + title)
                    result(title)
                    g.SetWindowText(dummy, title + "x")
                    click(112)
                    wait(lambda: "已变更" in value(114))
                    assert not u.IsZoomed(dummy)
                    g.SetWindowText(dummy, title)
                    run("左半屏 " + title)
                    result(title)
                    click(112)
                    wait(lambda: g.GetWindowRect(dummy)[0] > -9000)
                    print("test frame", g.GetWindowRect(dummy))
                    wait(lambda: "处理结果" in value(114))
                    result(title)
                finally:
                    g.DestroyWindow(dummy)
                    g.UnregisterClass(title, 0)
                click(111)
                run("截图")
                assert p.wait(4) == 0 and p.stdout.read() == b"capture"
                print(
                    "Skills, MCP pagination/call/revalidation, window targeting and capture handoff passed"
                )
            else:
                g.PostMessage(h, c.WM_CLOSE, 0, 0)
                assert p.wait(4) == 0
        except Exception:
            if p.poll() is None and "h" in locals():
                print("panel", value(114), value(102)[:380], flush=True)
            raise
        finally:
            if p.poll() is None:
                p.kill()


if __name__ == "__main__":
    with (
        tempfile.TemporaryDirectory() as folder,
        HTTPServer(("127.0.0.1", 0), MCP) as server,
    ):
        threading.Thread(target=server.serve_forever, daemon=True).start()
        exe = (
            sys.argv[1] if len(sys.argv) > 1 else root / "target/debug/snapling-hub.exe"
        )
        try:
            for lang in ("zh-CN", "en-US", "ja-JP", "ko-KR"):
                panel(exe, lang, server, folder)
        finally:
            server.shutdown()
