"""Exercise the 2026-07-28 metadata binding using deterministic local fixtures.
This is a wire-level test, not a hosted planner or a dependency of Snapling.
"""

import json
import os
import shutil
import subprocess
import sys
import threading
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from tempfile import TemporaryDirectory

VERSION = "2026-07-28"
META = "io.modelcontextprotocol/"


def message(method, ident, params=None, version=VERSION):
    return {
        "jsonrpc": "2.0",
        "id": ident,
        "method": method,
        "params": {
            **(params or {}),
            "_meta": {
                META + "protocolVersion": version,
                META + "clientInfo": {"name": "qa", "version": "1"},
                META + "clientCapabilities": {},
            },
        },
    }


def check_stdio(exe):
    requests = [
        message("server/discover", 1),
        message("tools/list", 2),
        message(
            "tools/call",
            3,
            {
                "name": "snapling_sheet_preview",
                "arguments": {
                    "table": "SKU,Qty\n0001,2\n0002,3",
                    "plan": {
                        "steps": [
                            {
                                "op": "match",
                                "key": "SKU",
                                "equals": "0002",
                                "column": "Qty",
                                "value": "4",
                            }
                        ]
                    },
                },
            },
        ),
        message("tools/list", 4, version="2000-01-01"),
        message(
            "tools/call",
            5,
            {"name": "snapling_sheet_preview", "arguments": {"path": "file.xlsx"}},
        ),
        {"jsonrpc": "2.0", "id": 6, "method": "tools/list", "params": {}},
    ]
    data = "\n".join(map(json.dumps, requests)) + "\n"
    r = subprocess.run(
        [str(exe.resolve()), "--mcp"],
        input=data,
        encoding="utf8",
        capture_output=True,
        env={**os.environ, "PATH": ""},
        timeout=8,
        check=True,
    )
    a, b, c, d, e, f = [json.loads(line) for line in r.stdout.splitlines()]
    assert a["result"]["supportedVersions"] == [VERSION]
    assert b["result"]["resultType"] == "complete" and len(b["result"]["tools"]) == 1
    assert c["result"]["structuredContent"]["changes"] == [
        {"row": 3, "column": "B", "before": "3", "after": "4"}
    ]
    assert d["error"]["code"] == -32022
    assert e["result"]["isError"] and "file.xlsx" not in str(e)
    assert f["error"]["code"] == -32002
    print(
        "PASS metadata per request, discovery, unique row, unsupported version, file denied, no session leakage"
    )


@contextmanager
def endpoint():
    seen = []
    errors = []
    plan = "snapling_sheet_plan"

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def do_POST(self):
            try:
                assert self.path == "/mcp"
                size = int(self.headers["Content-Length"])
                assert 0 <= size <= 16384
                raw = self.rfile.read(size)
                obj = json.loads(raw)
                method = obj["method"]
                seen.append(method)
                assert self.headers["Mcp-Method"] == method
                assert self.headers["MCP-Protocol-Version"] == VERSION
                assert not self.headers.get("Mcp-Session-Id")
                assert not self.headers.get("Authorization")
                assert obj["params"]["_meta"][META + "protocolVersion"] == VERSION
                assert (
                    obj["params"]["_meta"][META + "clientInfo"]["name"]
                    == "snapling-assistant"
                )
                result = {
                    "resultType": "complete",
                    "_meta": {META + "serverInfo": {"name": "demo", "version": "1"}},
                }
                if method == "server/discover":
                    result.update(
                        {"supportedVersions": [VERSION], "capabilities": {"tools": {}}}
                    )
                elif method == "tools/list":
                    props = {
                        k: {"type": t}
                        for k, t in [
                            ("instruction", "string"),
                            ("headers", "array"),
                            ("headerRow", "integer"),
                            ("operators", "array"),
                            ("locale", "string"),
                        ]
                    }
                    result.update(
                        {
                            "tools": [
                                {
                                    "name": plan,
                                    "inputSchema": {
                                        "type": "object",
                                        "properties": props,
                                    },
                                    "outputSchema": {
                                        "type": "object",
                                        "properties": {"steps": {"type": "array"}},
                                    },
                                    "annotations": {
                                        "readOnlyHint": True,
                                        "openWorldHint": False,
                                        "destructiveHint": False,
                                    },
                                }
                            ]
                        }
                    )
                elif method == "tools/call":
                    assert self.headers["Mcp-Name"] == obj["params"]["name"] == plan
                    args = obj["params"]["arguments"]
                    assert (
                        args["instruction"]
                        == "用示例技能处理后，满三件打九折，计算整单优惠"
                    )
                    assert {v["id"] for v in args["operators"]} == {
                        "sample-orders",
                        "bulk-price",
                    }
                    for private in [
                        "SL-401",
                        "风铃茶杯",
                        "tokens.txt",
                        "snapling-actions",
                        "SKILL.md",
                    ]:
                        assert private not in raw.decode()
                    result.update(
                        {
                            "content": [{"type": "text", "text": "synthetic"}],
                            "structuredContent": {
                                "steps": [
                                    {"op": "skill", "id": "sample-orders"},
                                    {
                                        "op": "extension",
                                        "id": "bulk-price",
                                        "inputs": ["单价", "数量"],
                                        "column": "折后价",
                                    },
                                    {
                                        "op": "calculate",
                                        "column": "优惠",
                                        "expression": "([单价]-[折后价])*[数量]",
                                    },
                                ]
                            },
                        }
                    )
                else:
                    raise AssertionError(method)
                body = json.dumps(
                    {"jsonrpc": "2.0", "id": obj["id"], "result": result}
                ).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)
            except (AssertionError, ValueError, TypeError, KeyError, OSError) as error:
                errors.append(error)
                self.send_error(500)

    with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        t = threading.Thread(target=server.serve_forever, daemon=True)
        t.start()
        try:
            yield (server.server_port, seen, errors)
        finally:
            server.shutdown()
            t.join(timeout=5)


def check_ui():
    from windows import choose, close

    from desktop import QA, ROOT, capture, click, enter, native, until, val

    with (
        TemporaryDirectory(dir=QA, prefix="extension-") as temp,
        endpoint() as (port, calls, errors),
        native(["--demo"]) as (page, p),
    ):
        for f in [
            ROOT / "examples/zh-CN/sample-orders/SKILL.md",
            ROOT / "examples/bulk-price.snapling-action",
        ]:
            path = Path(temp) / f.name
            shutil.copyfile(f, path)
            page.locator("#more").click()
            page.locator("#menu button").nth(1).click()
            page.locator("#dlgActions button.primary").click()
            choose(p, path)
            until(page, "dlg.open&&!pending")
            click(page, "#dlgActions button.primary")
        assert page.evaluate("state.plugins.length") == 2
        click(page, "#model")
        page.locator("#menu button").last.click()
        page.fill("dialog input", str(port))
        click(page, "#dlgActions button.primary")
        enter(page, "用示例技能处理后，满三件打九折，计算整单优惠")
        until(page, "dlg.open")
        assert not calls and "sample-orders" in page.inner_text("dialog")
        click(page, "#dlgActions button.primary")
        assert not errors, errors
        assert calls == ["server/discover", "tools/list", "tools/call"], calls
        assert (
            float(val(page, "F2")) == 87.8
            and float(val(page, "H4")) == 11.25
            and float(val(page, "I4")) == 5
        )
        capture(page, "combined")
        click(page, "#undo")
        assert page.evaluate("!doc.unsaved&&view.cols.length===5")
        close(p)
        assert p.wait(timeout=6) == 0
        print(
            "PASS stateless HTTP with metadata and approval, Skill plus Wasm plus arithmetic, one undo"
        )


if __name__ == "__main__":
    root = Path(__file__).resolve().parents[1]
    check_stdio(
        root
        / "target/debug"
        / ("snapling-assistant.exe" if os.name == "nt" else "snapling-assistant")
    )
    if "--windows-ui" in sys.argv:
        check_ui()
