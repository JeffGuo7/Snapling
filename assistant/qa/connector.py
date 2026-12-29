"""Use only synthetic data on an ephemeral loopback port and the MCP reference SDK."""

import socket
import threading
import time
from contextlib import contextmanager

import uvicorn
from mcp.server.fastmcp import FastMCP
from mcp.types import ToolAnnotations
from pydantic import BaseModel, ConfigDict
from windows import close, confirm

from desktop import click, enter, native, until, val, wait


class Plan(BaseModel):
    model_config = ConfigDict(extra="forbid")
    steps: list[dict]


@contextmanager
def service(use_json=False):
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]
        messages = []
        calls = []
        app = FastMCP(
            "plan-preview",
            host="127.0.0.1",
            port=port,
            log_level="WARNING",
            json_response=use_json,
        )

        @app.tool(
            annotations=ToolAnnotations(
                readOnlyHint=True, destructiveHint=False, openWorldHint=False
            ),
            structured_output=True,
        )
        def snapling_sheet_plan(
            instruction: str,
            headers: list[str],
            headerRow: int,
            operators: list[dict],
            locale: str,
        ) -> Plan:
            """Synthetic local operation, no external services."""
            calls.append((instruction, headers, headerRow, operators, locale))
            if instruction == "find product details":
                return Plan(
                    steps=[
                        {
                            "op": "lookup",
                            "sheet": "商品资料",
                            "key": "货号",
                            "columns": ["商品名", "单价"],
                        }
                    ]
                )
            if instruction == "unsafe":
                return Plan(steps=[{"op": "save", "path": "invalid"}])
            if instruction == "with question":
                return Plan(
                    steps=[
                        {
                            "op": "calculate",
                            "column": "实付",
                            "expression": "[单价]*[数量]+[运费]",
                        }
                    ]
                )
            if instruction == "delayed":
                time.sleep(1.1)
            return Plan(
                steps=[
                    {
                        "op": "calculate",
                        "column": "商品金额",
                        "expression": "[单价]*[数量]",
                    }
                ]
            )

        asgi = app.streamable_http_app()

        async def record(scope, receive, send):
            if scope["type"] == "http":
                messages.append(scope["method"])
            await asgi(scope, receive, send)

        server = uvicorn.Server(
            uvicorn.Config(record, log_level="warning", access_log=False, ws="none")
        )
        worker = threading.Thread(
            target=server.run, kwargs={"sockets": [s]}, daemon=True
        )
        worker.start()
        try:
            end = time.monotonic() + 5
            while not server.started and time.monotonic() < end:
                time.sleep(0.02)
            assert server.started
            yield port, messages, calls
        finally:
            server.should_exit = True
            worker.join(timeout=6)
            assert not worker.is_alive()


def test(use_json):
    with service(use_json) as (port, messages, calls), native(["--demo"]) as (page, p):
        page.locator("#model").click()
        page.locator("#menu button").last.click()
        page.fill("dialog input", str(port))
        page.locator("#dlgActions button.primary").click()
        enter(page, "计算每个商品的金额")
        until(page, "dlg.open")
        assert not messages
        assert page.locator("dialog").inner_text().find("风铃茶杯") == -1
        assert "127.0.0.1:" + str(port) in page.locator("dialog").inner_text()
        page.keyboard.press("Escape")
        assert not messages
        page.press("#command", "Enter")
        until(page, "dlg.open")
        click(page, "#dlgActions button.primary")
        assert calls == [
            (
                "计算每个商品的金额",
                ["商品", "单价", "数量", "运费", "订单号"],
                1,
                [],
                "zh-CN",
            )
        ], (calls, messages, page.locator("#notice").inner_text())
        assert messages == ["POST"] * 5 + ["DELETE"]
        assert float(val(page, "F2")) == 79.8
        enter(page, "with question")
        click(page, "#dlgActions button.primary")
        assert len(calls) == 2 and page.evaluate("state.question?.count===3&&mcpPort>0")
        assert page.evaluate(
            "document.querySelector('#modeName').textContent===t('local')"
        )
        sent = len(messages)
        enter(page, "用8元")
        assert val(page, "G2") == "87.8" and page.evaluate("!state.question")
        assert "MCP" in page.inner_text("#modeName")
        enter(page, "撤销")
        assert page.evaluate("view.cols.length===6&&view.redo")
        enter(page, "查看改动")
        assert page.evaluate("dlg.open&&!!document.querySelector('.changeLine')")
        page.keyboard.press("Escape")
        wait(page)
        assert len(calls) == 2 and len(messages) == sent
        rev = page.evaluate("state.revision")
        enter(page, "unsafe")
        click(page, "#dlgActions button.primary")
        assert page.evaluate("state.revision") == rev and page.evaluate(
            "!document.querySelector('#notice').hidden"
        )
        enter(page, "delayed")
        page.locator("#dlgActions button.primary").click()
        until(page, "pending?.kind==='confirmPlan'")
        page.wait_for_timeout(230)
        page.keyboard.press("Escape")
        wait(page)
        assert page.evaluate("state.revision") == rev
        page.wait_for_timeout(1250)
        assert page.evaluate("state.revision") == rev
        close(p)
        confirm(p, True)
        assert p.wait(timeout=5) == 0
        print(
            "PASS: MCP client",
            "JSON" if use_json else "SSE",
            "approval, minimal fields, local-only reply/undo/review, session teardown, rejection and cancellation",
        )


def preview_only():
    with service(True) as (port, messages, calls), native() as (page, p):
        click(page, "#lookupDemo")
        page.locator("#model").click()
        page.locator("#menu button").last.click()
        page.fill("dialog input", str(port))
        page.locator("#dlgActions button.primary").click()
        enter(page, "按货号从商品资料补全商品名和单价")
        assert page.locator(".lookupTabs").count() and not messages
        page.keyboard.press("Escape")
        page.wait_for_timeout(120)
        wait(page)
        enter(page, "find product details")
        until(page, "dlg.open")
        assert not messages
        assert "商品资料" not in page.inner_text("#dlgBody")
        click(page, "#dlgActions .primary")
        assert calls == [
            (
                "find product details",
                ["货号", "商品名", "单价", "数量", "订单号"],
                1,
                [],
                "zh-CN",
            )
        ]
        assert page.locator(".lookupTabs").count() and not page.evaluate("doc.unsaved")
        sent = len(messages)
        assert val(page, "C2") == "" and val(page, "B2") == ""
        click(page, ".lookupTabs [data-target=skipped]")
        click(page, "#dlgActions .primary")
        assert val(page, "C2") == "39.9" and val(page, "B5") == ""
        click(page, "#undo")
        assert len(messages) == sent and len(calls) == 1
        assert not page.evaluate("doc.unsaved")
        close(p)
        assert p.wait(timeout=10) == 0
        print(
            "PASS planner receives only active headers, authorized lookup stays local through confirmation and undo"
        )


if __name__ == "__main__":
    test(False)
    test(True)
    preview_only()
