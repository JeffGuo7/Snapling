"""End-to-end, with the official Python MCP client as a test-only dependency."""

import asyncio
import json
import os
import sys
from pathlib import Path

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client


async def test(executable):
    server = StdioServerParameters(command=str(executable.resolve()), args=["--mcp"])
    async with (
        stdio_client(server) as (receive, send),
        ClientSession(receive, send) as client,
    ):
        init = await client.initialize()
        assert init.serverInfo.name == "snapling-local"
        tools = (await client.list_tools()).tools
        assert len(tools) == 1 and tools[0].annotations.readOnlyHint
        tool = tools[0].name
        table = "产品\t单价\t数量\n饼干\t19.95\t2"
        for operation in [
            {"command": "小计 = 单价 × 数量"},
            {
                "plan": {
                    "steps": [
                        {
                            "op": "calculate",
                            "column": "小计",
                            "expression": "[单价]*[数量]",
                        }
                    ]
                }
            },
        ]:
            result = await client.call_tool(tool, {"table": table, **operation})
            assert not result.isError and result.structuredContent == json.loads(
                result.content[0].text
            )
            assert result.structuredContent["changes"][-1] == {
                "row": 2,
                "column": "D",
                "before": "",
                "after": "39.9",
            }
        for extra in [
            {"path": "file.xlsx", "command": "清理首尾空格"},
            {"command": "清理首尾空格", "plan": {"steps": []}},
            {"plan": {"steps": [{"op": "save", "path": "file.xlsx"}]}},
            {"plan": {"steps": [{"op": "readFile"}]}},
            {
                "plan": {
                    "steps": [
                        {
                            "op": "calculate",
                            "column": "Total",
                            "expression": "SUM(A2)",
                        }
                    ]
                }
            },
            {"plan": {"steps": [{"op": "execute"}]}},
        ]:
            result = await client.call_tool(tool, {"table": table, **extra})
            assert result.isError and table not in str(result.content)
        print("PASS MCP", init.protocolVersion, tool, "2 positive, 6 negative")


if __name__ == "__main__":
    exe = (
        Path(sys.argv[1])
        if len(sys.argv) > 1
        else Path(__file__).parent.parent
        / "target/debug"
        / ("snapling-assistant.exe" if os.name == "nt" else "snapling-assistant")
    )
    asyncio.run(asyncio.wait_for(test(exe), 12))
