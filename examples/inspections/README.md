# 让菜单和助手调用同一个表格插件

适用于轻划 0.19.0 及以上版本。两个插件均可在内置插件商店按需安装，也可以导入下方文件。0.18.0 不认识 schema 2。试用时使用独立配置，或先备份 plugins.json，回退旧版前先在新版中移除 schema 2 插件。

## 体验订单检查

1. 通过插件管理导入 [order-check.snapling](order-check.snapling)。保留同目录的 [orders.csv](orders.csv) 作为测试文件。
2. 中键搜索 `ordercheck`，点击「订单检查」，选择「订单商品查重」。也可在中键面板输入 `/ 订单商品查重`。操作名支持中文、英文、日文和韩文，列名按源文件填写。
3. 检查提示中的操作和列名，再选 CSV。订单号 001 出现三次，其中两行商品编码相同。对比下表即可判断查重口径是否正确。
4. 要另存报告，在助手中导入 [SKILL.md](SKILL.md)，输入 `skill.check-order-items`。确认步骤、选择表格，核对结果后再另存新 TXT。取消另存不会改变源表。

| 操作 | 检查列 | 示例命中行（含表头计数） |
| --- | --- | --- |
| 订单查重 | 订单号 | 2、3、5 |
| 订单商品查重 | 订单号 + 商品编码 | 2、5 |
| 检查缺失字段 | 订单号或商品编码为空 | 6、7 |
| 查找缺货商品 | [stock.csv](stock.csv) 的两列整数 | 2、5 |

最后一个操作由 [stock-check.snapling](stock-check.snapling) 独立提供。它携带一个由 [low-stock.wat](low-stock.wat) 编译的小型 Wasm 规则。主程序和助手均按清单发现操作，没有为示例 ID 编写分支。

## 开发与离线验证

在仓库根目录执行以下命令。需要 Rust 和 Cargo，已缓存依赖时可以附加 `--offline`。校验和运行样例不会安装插件或调用在线模型。

```sh
cargo run --locked --example check_plugins -- examples/inspections/order-check.snapling examples/inspections/stock-check.snapling
cargo run --locked --manifest-path assistant/Cargo.toml --example inspect_sdk -- examples/inspections/order-check.snapling examples/inspections/orders.csv
cargo run --locked --manifest-path assistant/Cargo.toml --example inspect_sdk -- examples/inspections/stock-check.snapling examples/inspections/stock.csv
cargo run --locked --manifest-path assistant/Cargo.toml --example inspect_sdk -- compile examples/inspections/low-stock.wat
cargo test --locked --manifest-path assistant/Cargo.toml --test inspections
```

最后一条运行协议和结果回归测试。完整桌面体验需要配套的助手和表格组件，构建时按 [companions.py](../../installer/companions.py) 固定组件摘要。仅编译主程序无法验证桌面调用。

### 制作新规则

复制一份样例，换成自己的唯一 ID、名称、版本、别名和说明。保留内置图标名和四语文案。每份 UTF-8 JSON 清单最多 32 KiB。顶层 `schema` 为 2，`actions` 放 1 至 4 个操作。操作示例为

```json
{
  "id": "missing-address",
  "name": "检查缺失地址",
  "rule": "missing",
  "columns": ["收件人", "收货地址"],
  "locales": {
    "en-US": "Check missing addresses",
    "ja-JP": "住所の空欄を確認",
    "ko-KR": "주소 누락 확인"
  }
}
```

- 操作 ID 由小写英文字母、数字和内部连字符组成，最多 32 个字符。助手和 Skill 引用 `插件ID/操作ID`，如 `example.order-check/items`。改显示名称不影响引用。更新时保持 ID 和原有语义一致。
- `columns` 包含 1 至 8 个互不相同的列名。按表头去除两端空白后精确匹配。缺列、同名列或表头为公式时停止，避免检查错列。
- `duplicates` 只比较指定列都非空的行，返回重复组的全部行。保留文本前导零，区分文本与数值。`missing` 在任意指定列为空时命中。两者都不能携带 `wasmHex`。
- `predicate` 只能选两列。把编译命令输出的十六进制写入 `wasmHex`，模块最多 8 KiB。只导出 `calculate(i64, i64) -> i64`，按列顺序传入整数。返回 1 表示命中，0 表示不命中，其它值使整个任务失败。禁止导入、线性内存和浮点运算。执行预算每行 4,000、每次合计 4,000,000 个解释器燃料单位。脚本、命令、文件路径与网络接口均不在协议中。

## 数据范围与授权

- 只读检查最多 16 MiB 的 UTF-8 CSV、TSV 或单个非空工作表的 XLSX。首个可见非空行作为表头。隐藏行和空行不计数。指定列含公式或不可靠数值时跳过该行。数值规则还会跳过不能解析为有符号 64 位整数的值。
- 助手选文件后读取一次快照，向单次运行的内置表格进程发送规则与文件字节。插件作者的 Wasm 只能收到两个整数。工作进程只返回统计和递增行号，命中超过 2,048 行或处理超过 30 秒时停止，不截断冒充完整结果。
- 直接按操作名或从菜单调用无需模型。自然语言在线规划需要确认，可能发送用户输入和工具说明（含清单声明的列名）。不要在指令中粘贴敏感数据。模型不能提供文件路径，检查结果只能在当前流程中接到 `system.save`，另存前需单独确认。
- 本地检查按所选文件快照生成。源文件之后若有改动，请重新检查。结果没有改写、删除、同步源表的权限。更新或卸载插件后，待确认的旧操作会失效。

开发者还可以参考[制作 Skill](../../skills/snapling-inspection/SKILL.md)、[清单校验器](../../src/plugins/actions.rs)、[工作进程](../../assistant/src/inspect.rs)和[助手调用入口](../../assistant/src/hub/inspections.rs)。
