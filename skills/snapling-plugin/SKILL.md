---
name: snapling-plugin
description: 为轻划 Snapling 创建、修改、校验可导入的 .snapling 插件。适用于接到自然语言需求后交付本地文本处理、在线模型指令、库存核对或局域网传文件插件，以及排查插件格式和导入冲突。轻划主程序开发、其他软件的插件不适用。
---

# 制作轻划插件

把需求整理成「用户输入什么、输出什么、给一个例子」。信息足够时直接生成可导入的成品，附实际测试结果。工作目录放成品，技能目录内的模板保持不变。

## 选择实现

- 能用本机字符串变换完成的优先用 `steps`。参考[标题转短链名](assets/slug.snapling)、[JSON 美化](assets/json.snapling)、[新品商品名](assets/new-product-title.snapling)。输入框按单行处理，粘贴多行时会合并。输出可多行。
- 摘要、润色等语义任务用 `prompt`。参考[中文润色](assets/polish.snapling)。说明目标、保留事项和输出格式。用户输入由宿主单独附上，不使用占位符。Windows 上每次执行前由用户确认，可能计费。插件不携带凭证、供应商或 URL，也不能替用户批准发出请求。不要自动进行真实在线测试。
- 局域网互传文件用 `"capability":"lan-transfer"`。参考[局域网传文件](assets/lan-transfer.snapling)。需要 Windows 版轻划 0.9.0+。清单只声明入口，不设地址、端口、目录或命令。宿主负责选网卡、开启共享、展示二维码和收发文件。
- 对比两份库存表使用 `"capability":"inventory-check"`，参考[库存核对](assets/inventory.snapling)。需要 Windows 轻划 0.10.0+，宿主提供原表、新表、货号列、数量列和结果导出。用户主动选择、拖入或粘贴表格，全程本机处理。清单不能指定输入路径、输出路径、公式或命令。
- Windows 版 0.11.0 新增五个本机窗口。设 `capability` 和 `icon` 为下表相同的标识，其他字段参考对应示例。只能打开指定窗口，输入、输出和所有文件选择均由用户控制。没有任何参数，禁止传入文件、路径、指令或网址。

| 入口 | 用途与验证 |
| --- | --- |
| [pdf-tools](assets/pdf-tools.snapling) | 合并 PDF，或按指定页码提取、重排页面并另存。用两个测试 PDF 试 2,1，检查页序。 |
| [batch-images](assets/batch-images.snapling) | 批量缩小 PNG 和 JPEG，转换格式，原图保留。最长边 0 保持大小，输出在原目录，不覆盖同名文件。 |
| [batch-rename](assets/batch-rename.snapling) | 按原名和序号预览新文件名，确认后改名，可在窗口内撤销。先用临时副本测试 {n}-{name}，确认后可撤销最近一批，关闭窗口后失效。 |
| [qr-code](assets/qr-code.snapling) | 将文字或链接生成二维码，预览并保存为 PNG。轻划 0.14+ 支持从所选 PNG/JPEG 离线读取二维码，仅读取文字，不自动打开链接。 |
| [text-diff](assets/text-diff.snapling) | 粘贴两段文字，逐行查看新增和删除内容。粘贴两段多行文本，检查增删和行号。 |

- 需要读磁盘、监听按键、执行任意代码、自绘窗口、调用指定网络接口、操作剪贴板或截图的需求，说明 v1 能力边界。若需要新能力，先讨论宿主扩展。不得把脚本塞进字段，或把本地任务擅自改成上传内容的任务。

## 0.14.0 三平台本机工具

Windows、macOS 和 Linux 使用同一清单。选择下列入口时将 capability 和 icon 设为同名值，不能附加路径、监控规则、脚本或参数。没有对应版本的客户端应提示升级。插件需要用户确认后安装，不自动固定。

- [文件搜索](assets/file-search.snapling) 通过系统文件夹选择器确定范围，空格分词，最多 100 条。用两个不同目录的同名文件验证范围和路径复制。
- [截图回看](assets/recent-shots.snapling) 在用户选择的目录按修改时间查找已保存的 PNG 和 JPEG。用一个 .png 和一个 .txt 检查过滤。不会后台截图。
- [剪贴板暂存](assets/clip-shelf.snapling) 用户主动暂存最多 20 条文字。用两条重复文字验证去重，关闭工具后列表应为空。禁止请求后台监听或读取别的应用。

## 单文件协议 v1

文件是一个 UTF-8 JSON 对象，最大 32 KiB。只用下表字段，拒绝重复键、注释、不可见方向控制字符、未知字段。名称、别名和描述单行，首尾无空白。

| 字段 | 工作约定 |
| --- | --- |
| `schema` | 整数 `1` |
| `id` | 3–64 位，小写字母、数字、连字符，点分至少两段。每段首尾不能是连字符。保留 `system.`、`snapling.`，如为新用户创建使用独立前缀。更新保留 ID，避免覆盖无关插件 |
| `version` | 三段十进制版本号，如 `1.0.0`。更新时递增 |
| `name`、`description` | 必填，分别 1–24、1–72 字。名称清晰，描述给出操作或示例 |
| `aliases` | 必填数组，0–12 项，每项 1–32 字。与名称、系统指令和现有插件大小写不敏感去重。优先中文短词、拼音、英文名称 |
| `icon` | 选一个内置图标。通用为 `calculator units notes ocr picker package text code spark link`，0.9.0+ 还支持 `transfer counter encode decode minify summary proof`，0.10.0+ 支持 `inventory`，0.11.0+ 支持上表五种图标。无合适项用 `package` |
| `locales` | 0.9.0+ 可选。仅支持 `zh-CN en-US ja-JP ko-KR`。每项只含 `name` 1–32 字与 `description` 1–96 字，缺失语言回退到顶层文案 |
| `steps`、`prompt` 或 `capability` | 三选一。`steps` 含 1–16 步。`prompt` 为 1–2048 字指令。`capability` 仅接受字符串 `lan-transfer`、`inventory-check` 或上表中的一种本机窗口标识 |
| `example` | 仅 `steps` 可用。对象仅含 `input` 与 `output` 字符串。提供可复测的普通样例，轻划导入会校验。不要放用户隐私或密钥 |

### 语言与兼容性

新插件优先给四种界面提供自然的短名称和操作说明。中文作为顶层文案时可省略 `zh-CN`。所有名称都能用于搜索，不必为同一名称占用别名。插件的指令、数据去向和能力不能随界面语言变化。输出需跟随输入语言时在 `prompt` 中明确约定。不要声称此字段能给宿主增加新语言。

```json
{
  "schema": 1,
  "id": "myteam.count-text",
  "version": "1.0.0",
  "name": "文本长度",
  "description": "计算字符数量，含空格",
  "aliases": ["textlen"],
  "icon": "counter",
  "locales": {
    "en-US": {"name": "Text length", "description": "Count characters including spaces"},
    "ja-JP": {"name": "文字の長さ", "description": "空白を含む文字数を数えます"},
    "ko-KR": {"name": "텍스트 길이", "description": "공백을 포함한 글자 수를 셉니다"}
  },
  "steps": ["count"],
  "example": {"input": "A 中あ한", "output": "5"}
}
```

### 本地处理步骤

步骤按顺序将上一步结果作为字符串输入。输入 1–4096 个 Unicode 字符。每步结果不超过 16384 个字符。除换行和 TAB 外不要使用控制字符。

- `"trim"` 去首尾空白，`"squeeze"` 将空白分隔的词用一个空格连接，`"nospace"` 去全部空白。
- `"upper"`、`"lower"` 转大小写。`"reverse"`、`"count"` 按 Unicode 码点反转或计数。
- `"url_encode"`、`"url_decode"` 处理 UTF-8 百分号编码。空格为 `%20`，加号按字面处理。
- `"json_format"`、`"json_minify"` 解析再输出 JSON。对象键按序输出，数值表示可能变化。
- `{"op":"replace","from":"旧词","to":"新词"}` 全部按字面替换。`from` 为 1–128 字，`to` 最多 256 字，可为空。
- `{"op":"template","value":"标题 · {input}"}` 保留且仅保留一个 `{input}`，模板最多 1024 字。

## 验证并交付

从这个技能所在目录解析相对路径。用 Python 3.10 或更新版运行，无需第三方包。替换路径为用户工作区实际位置。

```sh
python scripts/build.py /work/manifest.json -o /work/my-tool.snapling
python scripts/build.py --check /work/my-tool.snapling
```

需要兼容 0.8.0 时另存文本插件，运行 `python scripts/build.py /work/my-tool.snapling --legacy -o /work/my-tool-0.8.snapling`。它会移除多语言标签、替换不兼容的图标，保留同一 ID 和实际处理逻辑。选择与宿主匹配的一份安装即可。0.8.0 不支持宿主能力。库存核对的格式检查不会读取文件，在 Windows 0.10.0+ 选择「载入示例」核对差异并试导出。

本地模式要验证一个典型样例，并尝试中文、空格或非法输入。检查器只检查文件和样例，无法预知对方机器上的名称冲突。缺少 Python 时仍可直接写 JSON 成品并对照规范检查，说明未运行脚本。模型模式报告格式检查结果，明确有无真实请求。

传文件模式的格式检查不会启动共享。向用户说明，同一可信局域网内可用浏览器扫码或打开链接双向收发，使用 HTTP 明文，持有链接的人都能上传和下载。单个文件上限 512 MiB，总量 1 GiB。会话最长 30 分钟，用户结束共享时清除临时文件。验证收发时使用临时测试文件，核对两端字节一致，再结束测试会话。区分同机测试和真实跨设备验证。

交付可点击的 `.snapling` 文件、搜索词、样例和数据去向。支持插件的 Windows 版可通过「插件 → 导入插件」选择文件，也可以在关联生效后双击文件。在 0.9.0+ 的插件页面可拖入文件、粘贴文件或按 Ctrl+I 多选。用户确认导入后搜索名称并回车。文本插件输入文本再按回车，传文件插件会打开轻划的桌面小窗，点「开始共享」才对局域网开放，访客通过浏览器收发。未获请求时不要安装到用户系统，也不要替用户发布。旧版 0.7.0 不支持导入。

## 向插件目录投稿

用户要求投稿时，在独立的 Snapling-Plugins 仓库阅读 [贡献指南](https://github.com/JeffGuo7/Snapling-Plugins/blob/main/CONTRIBUTING.md)。可以在[四语插件库](https://plugins.snapling.net/)本地预览投稿草稿，或在插件仓库根目录运行 `python scripts/submit.py --help` 了解离线准备流程。默认只预览，`--write` 生成社区目录和索引，不会提交。也可手动把成品和说明置于 `plugins/community/<id>/`，附上真实作者、原始链接、许可与再分发授权。保留原始许可文本，不要改动 Skill 内的示例。用 Python 运行 `scripts/catalog.py --write` 与 `scripts/catalog.py` 校验，提交时附测试范围。如果只收到这个 Skill，可从 [社区仓库](https://github.com/JeffGuo7/Snapling-Plugins) 查阅最新投稿规则。没有用户明确授权时只交付本地成品。
