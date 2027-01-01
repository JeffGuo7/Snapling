# 从中键使用组合操作

适用于轻划 0.19.0 及以上版本。五款插件按需安装，可以在内置插件商店或[插件库](https://plugins.snapling.net/)搜索名称，也可以导入下方清单。0.18.0 不能加载这些清单，试用时应使用独立的配置目录。已有 schema 1 插件可以继续与新插件一起使用。

## 第一次使用

从插件管理导入 [编号整理](codes.snapling)。中键搜索 `codetidy`，选「规范货号」，在输入栏补上 `ab-01`，回车得到 `AB01`。选「整理货号文件」则会先列出 4 个步骤。确认后选 [sample.txt](sample.txt)，预览两行结果 `AB01` 和 `CD02`，确认另存。请只在横线和大小写没有业务含义时使用这份示例规则。

| 目标 | 需要导入 | 中键操作 |
| --- | --- | --- |
| 把小写货号变成大写并去掉横线 | [编号整理](codes.snapling) | 输入 `/ 规范货号 ab-01` |
| 先规范编号再整理文本 | 同上 | 输入 `/ 规范货号 → 整理文本：ab-01` |
| 转换图片或音频 | [媒体处理](media-lab.snapling) | 搜索 `medialab` 选择「制作灰度图」或「导出单声道」 |
| 把媒体信息另存为 TXT | [媒体处理](media-lab.snapling) 和 [本机报告](reports.snapling) | 输入 `/ 导出音频报告`，选择 WAV |
| 把表格重复行另存为 TXT | [订单检查](../inspections/order-check.snapling) 和 [本机报告](reports.snapling) | 输入 `/ 导出查重报告`，选择 [orders.csv](../inspections/orders.csv)，应命中第 2、5 行 |
| 复用上次文本 | 任意有可复用结果的操作 | 点击「接着用」或按 Ctrl / ⌘ + J，再编辑并提交 |

操作名和界面支持四种语言。可用中文听写输入后再改字，听写本身不会授权操作。冒号之前用箭头、` -> ` 或自然语言连接已登记的完整名称。冒号后全部当作输入，结果里的指令不会被再次解析。使用 ID 可以跨界面语言复用同一条命令。

| 界面 | 离线组合示例 |
| --- | --- |
| 简体中文 | `规范货号然后整理文本：ab-01` |
| English | `Normalize SKU then Clean text: ab-01` |
| 日本語 | `商品コード整形、次にテキスト整理：ab-01` |
| 한국어 | `상품 코드 정규화 다음 텍스트 정리: ab-01` |
| 通用 ID | `example.codes/normalize → system.clean: ab-01` |

## 编写可组合的插件

复制现有示例作为模板。一个 `.snapling` 是不超过 32 KiB 的 UTF-8 JSON 清单。顶层填写 `schema` 2、独立的点分 ID、三段数字版本、名称、说明、别名、内置图标、可选的四语文案和 1 至 4 个 `actions`。每项有稳定的短 ID、名称、可选的本地化名称，并且只选以下一种执行方式。

| 字段 | 输入与输出 | 可组合范围 |
| --- | --- | --- |
| `steps` | 文本 → 文本 | 复用 schema 1 的 1 至 16 个[内置处理步骤](../../src/plugins/pipeline.rs)。单次输入最多 4096 个字符 |
| `workflow` 和 `input` | `text` 或 `none` → 最后一步的结果 | 引用 1 至 4 项已安装工具。禁止嵌套工作流、Skill 或直接绑定 MCP 端点 |
| `rule` 和 `columns` | 所选表格 → 统计与行号 | 参见[表格与受限 Wasm](../inspections/README.md)。只可单独使用或接 `system.save` |
| `media` | 所选 PNG 或 WAV → 同格式文件或信息文本 | 支持 `png-gray`、`png-info`、`wav-mono`、`wav-info`。同格式操作可接力，文件输出走单独的另存确认 |

例如，以下操作可加入自定义清单，调用另一款插件并复用内置文本整理和保存工具。

```json
{
  "id": "export-clean",
  "name": "导出整理后的编号",
  "input": "text",
  "workflow": ["example.codes/normalize", "system.clean", "system.save"]
}
```

跨插件用 `插件ID/操作ID` 引用 schema 2 操作，旧文本插件直接写插件 ID。工具 ID 与显示名称分离。依赖需要预先安装。缺失、类型不兼容、旧确认失效时停止，请刷新后重新提交。工作流先确认计划，访问文件、调用在线模型、保存等仍分别确认。直接使用固定流程无需在线模型，开放式请求可以在确认后由已配置模型提出计划。

文件由系统选择器授权。二进制仅在按需启动的助手内存里流转，不作为模型参数。媒体上限 16 MiB。PNG 限静态图片、每边不超过 16384 像素、总计不超过 8388608 像素，灰度副本为 8 位并保留透明度。WAV 限单声道或双声道 16 位整数 PCM，转单声道时取两声道均值。副本不保留原始附加元数据。选择新文件名，现有文件不会被覆盖。转换后的文件若超出上限会被拒绝。

## 开发验证

在仓库根目录运行。清单检查不会安装插件。桌面助手协议测试使用临时配置，无需真实模型或麦克风。

```sh
cargo run --locked --example check_plugins -- examples/actions/codes.snapling examples/actions/media-lab.snapling examples/actions/reports.snapling
cargo test --locked --manifest-path assistant/Cargo.toml --bin snapling-hub
cargo build --locked --manifest-path assistant/Cargo.toml --bin snapling-hub
python -I -X utf8 assistant/qa/inline.py
python -I -X utf8 scripts/desktop-ui-test.py
```

最后一项需要安装 Playwright 及 Chromium。客户端已识别目录模式 `actions`，对应条目应声明最低版本 0.19.0 或更高。正式收录还需要插件库发布流程和审查。

相关实现见[清单](../../src/plugins/actions.rs)、[注册表](../../assistant/src/hub/registry.rs)、[任务调度](../../assistant/src/hub/agent.rs)与[媒体处理](../../assistant/src/hub/media.rs)。
