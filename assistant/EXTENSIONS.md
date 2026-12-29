# 给表格助手增加一个动作

这里说明的是桌面助手的开发预览接口。已经发布的 `.snapling` 包仍按[原插件规范](../skills/snapling-plugin/SKILL.md)制作。以下两个例子不需要重编主程序，用户在“操作 → 本地扩展”中选择文件或直接拖入，核对步骤后再载入。

| 目标 | 入口 | 宿主能收到什么 |
| --- | --- | --- |
| 让人或助手按名称使用一组已有步骤 | `SKILL.md` | 最多 8 个类型明确的表格动作 |
| 为两列数字提供自己的算法 | `.snapling-action` | 一个返回单个数字的纯 Wasm 函数 |
| 让本机受信服务解读自然语言 | MCP 客户端 | 一份仍需本机校验的计划 |
| 让其他客户端预览一小张表的结果 | `--mcp` 标准输入输出 | 调用方自己提供的数据与操作，不共享当前窗口 |

## 用 Skill 组合步骤

创建 UTF-8 的 `normalize-orders/SKILL.md`。本实现只认明确的动作块。普通描述、工具许可文字、附加脚本不构成授权。名称作为 ID，用 2 到 64 个小写字母、数字和连字符，首字符用字母，不以连字符结尾或使用连续连字符。`description` 是给人和模型看的单行名称，切勿写进个人信息。

````markdown
---
name: normalize-orders
description: 清理商品名并计算小计
---

只在列名对应时使用。运费和原价不改动。

```snapling-actions
{
  "steps": [
    {"op":"trim", "column":"商品"},
    {"op":"calculate", "column":"小计", "expression":"[单价]*[数量]"}
  ]
}
```
````

载入后，可点对应工具或输入“运行清理商品名并计算小计”。在示例订单中第一行应得到 79.8。修改数量会重新计算，单次运行可整体撤销。这个声明式子集借鉴 [Agent Skills 的目录形式](https://agentskills.io/specification)，不解释任意自然语言指令。现成例子有[中文](examples/zh-CN/sample-orders/SKILL.md)、[English](examples/en-US/sample-orders/SKILL.md)、[日本語](examples/ja-JP/sample-orders/SKILL.md)和[한국어](examples/ko-KR/sample-orders/SKILL.md)。它们使用同一个 ID，选择与工作表匹配的版本。

- 支持 `trim`、`fill`、`assign`、`replace`、`addColumn`、`set`、`match`、`lookup`、`calculate`、`shipping`、`duplicates` 和 `extension`。准确参数见[动作定义](src/action.rs)与[计划契约](src/planner.rs)。`match` 需要唯一匹配。`@B` 表示可见的 B 列。`set` 的 `row` 是文件中的行号。
- `op: skill` 只用于外部计划引用已经批准的步骤。Skill 不能嵌套 Skill 或创建新权限。展开后的完整动作数也不得超过 8。任一步骤失败都不提交本轮草稿。
- 同一窗口最多载入 24 个扩展。每份文件不超过 32 KiB。推荐工具只根据表头推断，数据格式仍需真正执行时检查。内置指令优先，有重名时请显式用 ID。当前草稿或撤销记录仍依赖的计算插件不能移除。
- “试用扩展”只在示例表中按需列出相邻 `examples/*.snapling-action` 和 `examples/<语言>/<目录>/SKILL.md`。不自动批准，不扫描系统技能库。

## 让 Skill 提议跨表补全

新建 `product-match/SKILL.md`。下面的示例能在“试用跨表补全”中定位资料表，换成你自己的表名和字段名即可复用。

````markdown
---
name: product-match
description: 匹配商品信息
---

按货号检查发货单需要补入的商品名和单价。让用户先检查资料来源。

```snapling-actions
{"steps":[{"op":"lookup","sheet":"商品资料","key":"货号","columns":["商品名","单价"]}]}
```
````

`lookup` 只能单独提议。它只访问同一工作簿中另一张可见表，`key` 是双方共有的列名，`columns` 含 1 到 8 个不同的待补列名。列名需要明确，不能用列号、匹配列本身、重复表头或其他文件路径代替。与 `match` 的指定值修改不同，补入值必须有唯一的来源。编号按已读取的内容和数据类型精确匹配。确认时才把可用值一次写入草稿。

无论入口是点击、打字、语音、已载入的 Skill 还是经同意的模型或 MCP 计划，预览都由本机生成，每页 8 项。计划不能自己确认，不能包含路径、脚本和写盘请求。关掉预览、切换工作表或产生新预览都会让旧确认失效。跨表数据不会作为工具结果回传给规划服务，标准输入输出模式的单表工具也不提供这个动作。

## 自定义两列计算

从[满三件打九折](examples/bulk-price.snapling-action)开始，对照[可读源文件](examples/bulk-price.wat)。v1 清单要求 `version`、`id`、`names`、`inputs`、`output` 和 `wasm`。界面文案、建议输入对和建议输出按 zh-CN、en-US、ja-JP、ko-KR 顺序。用菜单运行时能重映射两列。核对结果列名，避免覆盖原数据。

在本目录把 WAT 编成 Base64，用输出替换清单中的 `wasm` 字段，修改 ID 和名称，然后独立验证。

```sh
cargo run --locked --no-default-features --example compile -- examples/bulk-price.wat
cargo test --locked --test extensions
```

唯一出口 `calculate(i64, i64) -> i64`，输入输出均放大 10,000 倍。39.90 对应 399000，数量 3 对应 30000。输出按两位小数取整。作者要检查自己的整数运算范围和溢出，先用零、负数、阈值两边及较大输入测试。宿主检查输入转换、模块结构、调用预算与输出格式，无法替作者保证业务规则正确。

[执行器](src/sandbox.rs)将 Wasmi 限制为无导入的整数模块。没有 WASI、线性内存、共享全局、文件、网络、计时、启动函数和系统命令。模块最多 16 KiB，调用深度 32，单次燃料上限 4,000，一轮计算上限 4,000,000。超限和异常丢弃本轮草稿。该边界只适用于这个数值扩展入口。通用进程隔离和发布者认证仍需单独设计。

## MCP 双向接入

### 轻划调用你的本地规划服务

在输入框下选择 MCP，填入本机端口 1024 至 65535。客户端只连接 `http://127.0.0.1:<port>/mcp`。不走代理、不跟随重定向、不自动启动服务。每次都需用户查看并确认发送。连接到本机不保证对方服务离线，请仅使用信任的实现。

唯一支持的工具是 `snapling_sheet_plan`。`inputSchema` 是对象，需声明下面五个属性。`outputSchema` 必须声明 `steps` 数组。设置 `readOnlyHint: true`、`openWorldHint: false`、`destructiveHint: false`。这些注解用于匹配接口，不能证明服务可靠。

```json
{
  "instruction": "计算小计",
  "headers": ["商品", "单价", "数量"],
  "headerRow": 1,
  "operators": [],
  "locale": "zh-CN"
}
```

将计划放在 MCP 结果的 `structuredContent` 内，例如以下对象。解析器拒绝多余字段、文件路径动作、程序执行、未授权的扩展和超出范围的计划。

```json
{"steps":[{"op":"calculate","column":"小计","expression":"[单价]*[数量]"}]}
```

可以通过 `{"op":"skill","id":"sample-orders"}` 引用本地已批准 Skill，或 `{"op":"extension","id":"bulk-price","inputs":["单价","数量"],"column":"折后单价"}` 引用算法。模型不能在返回值中替换扩展字节或请求写盘。需要补值时，后续答案只在本机使用。

实现参考 [Streamable HTTP](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http)、[服务发现](https://modelcontextprotocol.io/specification/2026-07-28/server/discover)与[旧版传输规范](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports)。支持约定工具的一次调用、JSON 和有限的 SSE 响应。不开放通用远程工具、OAuth、采样、双向请求或长期会话。参见[本机协议测试](qa/stateless.py)与[Python SDK 互操作测试](qa/connector.py)。

### 你的客户端调用轻划

将可执行文件的绝对路径设为 stdio 服务命令，参数为 `["--mcp"]`。工具名 `snapling_sheet_preview`。`table` 传 CSV 或 TSV 正文，最多 65,536 字节、200 条记录、32 列。`command` 和 `plan` 二选一，`locale` 可选。下例是 `tools/call` 的 `arguments`。

```json
{
  "table": "单价,数量\n39.9,2",
  "locale": "zh-CN",
  "command": "小计 = 单价 * 数量"
}
```

返回 `count` 与 `changes`，每项包含工作表行号、列字母、原值和新值，包括新列表头。新会话没有任何桌面草稿、文件句柄、插件或用户凭证。每次预览独立执行。参见[服务实现](src/mcp.rs)与[互操作测试](qa/interop.py)。
