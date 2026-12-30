<p align="center"><img src="assets/swift.png" width="80" alt="轻划"></p>
<h1 align="center">轻划 · Snapling</h1>
<p align="center"><strong>简体中文</strong> · <a href="README.en.md">English</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a></p>
<p align="center">选中文字，按一下鼠标中键看译文。框选屏幕，按 T 在原图上看翻译。</p>
<p align="center">
  <a href="https://github.com/JeffGuo7/Snapling/actions/workflows/platform-check.yml"><img src="https://github.com/JeffGuo7/Snapling/actions/workflows/platform-check.yml/badge.svg?branch=main" alt="持续集成"></a>
  <a href="https://github.com/JeffGuo7/Snapling/releases/latest"><img src="https://img.shields.io/github/v/release/JeffGuo7/Snapling?label=Windows%20x64&amp;color=087c71" alt="最新版本"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-42546A" alt="MIT License"></a>
</p>
<p align="center"><strong><a href="https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Setup-x64.exe">下载 Windows x64 版</a></strong> · <a href="https://snapling.net/zh/">轻划官网</a> · <a href="https://plugins.snapling.net/?lang=zh-CN">插件库</a> · <a href="https://github.com/JeffGuo7/Snapling/releases">发布记录</a> · <a href="https://snapling.net/zh/#contact">联系作者</a></p>

<p align="center">
  <a href="https://snapling.net/zh/#film">
    <picture>
      <source media="(prefers-reduced-motion: reduce)" srcset="previews/poster-zh.webp">
      <img src="previews/film-zh.webp" width="864" alt="轻划 0.9.0 演示。划词按中键查看译文，框选车票按 T 原位翻译，再用 Alt + Q 打开局域网传文件插件。">
    </picture>
  </a>
</p>
<p align="center"><strong><a href="https://snapling.net/zh/#film">▶ 观看 22 秒使用短片</a></strong> · <a href="https://snapling.net/media/zh.mp4">下载 1080p MP4</a></p>

轻划是一个用 Rust 编写的桌面工具。翻译和截图随时可用，常用插件可以自己固定到首页。截图、提取文字和本机文本工具无需密钥。翻译通过内置 Pi 使用你选择的在线服务。Windows 和 macOS 无需单独安装 Pi、Node.js 或 Python。

> **[轻划 0.17.0 正式版](https://github.com/JeffGuo7/Snapling/releases/tag/v0.17.0)** · Windows x64 · [SHA-256](https://github.com/JeffGuo7/Snapling/releases/download/v0.17.0/Snapling-Setup-x64.exe.sha256)
>
> **桌面预览版** · [Mac Apple Silicon](https://github.com/JeffGuo7/Snapling/releases/download/v0.17.0/Snapling-0.17.0-arm64.dmg) · [Mac Intel](https://github.com/JeffGuo7/Snapling/releases/download/v0.17.0/Snapling-0.17.0-amd64.dmg) · [Linux DEB](https://github.com/JeffGuo7/Snapling/releases/download/v0.17.0/Snapling-0.17.0-amd64.deb) · [Linux AppImage](https://github.com/JeffGuo7/Snapling/releases/download/v0.17.0/Snapling-0.17.0-amd64.AppImage)
>
> Mac 版未经 Apple 公证，系统可能限制启动。Linux 推荐 Ubuntu 24.04，AppImage 也需安装系统依赖。 [系统要求与权限](docs/跨平台架构.md)
>
> 打开「关于轻划」即可检查更新。0.9.2 及更早版本请先下载本版 EXE 覆盖安装，以后看到新版本可点「更新并重启」。安装包尚未签名。仍在用 0.8 的用户可下载[旧版兼容插件](https://plugins.snapling.net/?lang=zh-CN#v=0.8)。

**0.17.0 · 中键直接执行任务**　空白处按中键，打字或点麦克风说普通话，检查后回车。试试「帮我算一下 128 × 0.85」。轻划自动选择工具，需要联网调用模型时先确认。划词后按中键照常翻译，截图后按 T 原位翻译。 表格助手可预览 Excel 和 CSV 修改并另存副本。Ctrl + M 开始或停止听写，Esc 取消。

首次点「语音」时，选择含 model.int8.onnx 和 tokens.txt 的普通话语音包文件夹。请先核对来源和使用许可。 [下载语音包文件](https://huggingface.co/csukuangfj/sherpa-onnx-paraformer-zh-small-2024-03-09/tree/63ddc3cd0f2810b68289a7b3876e62ef5d53d6df)

**0.15.0 新功能** · 在插件商店搜索 `tts`，安装[离线配音](https://plugins.snapling.net/?lang=zh-CN#id=studio.voiceover)。选声音包后，粘贴文稿，逐句试听、修改读音，导出 WAV 和同步的 SRT 字幕。

Kokoro 支持中文、英文配音。ZipVoice 支持普通话声音克隆，模型采用 CC BY-NC 许可，仅限非商业用途。只使用自己的声音或本人已授权的录音。声音包在插件里单独下载或导入，合成在本机完成。

## 第一次用轻划

1. 按 **Alt + Q** 打开工具搜索。按 **F2** 或点右上角的地球，分别选择界面语言、翻译目标、本机识别语言和字号。
2. 点「模型设置」，选择服务商和模型，填入自己的 API 密钥并保存。内置 23 个在线入口，包括 DeepSeek、OpenCode Go、OpenAI、Gemini、Claude、Kimi 和 OpenRouter。[服务商与密钥说明](docs/模型接入.md)
3. 拖选一句文字，在松开鼠标的位置附近按一下中键。点「看原文」对照，双击译文复制。没有选中文字时，中键会在鼠标旁打开工具列表。

<p align="center"><img src="previews/launcher.png" width="516" alt="轻划搜索框与精简的翻译、截图入口"></p>

默认跟随系统，支持简体中文、美式英语、日语和韩语。自动互译优先译成界面语言，原文与界面同语种时译成英语，英语界面中的英语译成中文。想固定翻译成日语，保留中文界面，在 F2 菜单只改「翻译为」。要检查本机文字识别组件，选「本机识别语言 → 检查已安装的语言」。[语言选择和识别限制](docs/国际化.md)

<details>
<summary>查看模型设置、快捷键与开机自启</summary>

<p align="center"><img src="previews/translation-card.png" width="388" alt="在鼠标旁对照英文原文和中文译文，支持调整字号和复制"></p>

<p align="center"><img src="previews/model-setup.png" width="660" alt="搜索服务商、选择模型、填写 API 密钥和选择截图识别方式"></p>

点「唤醒」可修改中键行为和快捷键。按住 Alt 再点中键可临时跳过轻划。开机自启默认关闭，可在工具搜索或托盘菜单切换。点 × 收起窗口，点「退出」或托盘里的「退出轻划」才结束程序。

<p align="center"><img src="previews/wake.png" width="500" alt="唤醒和快捷键设置"></p>
</details>

## 快捷操作

| 想做什么 | 默认操作 |
| --- | --- |
| 翻译键盘选中的文字 | Ctrl + Alt + T |
| 输入整句翻译 | Alt + Q 输入文字，Ctrl + Enter 翻译，再按 Enter 复制 |
| 看长文 | 滚轮滚动，Ctrl + 滚轮调字号。点数字恢复 18，字号可选 14–26 |
| 复制或保存截图 | Ctrl + Alt + S 框选，Enter 复制，S 保存 PNG，Esc 取消 |
| 只识别文字 | 搜 `extract`，框选后按 Enter，本机完成 |
| 翻译图片 | 框选后按 T，点「看原图」对照。可复制或保存原尺寸译图 |
| 管理插件 | Alt + Q → 插件。Tab 切分类，Page Up / Page Down 翻页，F1 查看详情 |

<p align="center"><img src="previews/screenshot-translation.png" width="608" alt="译文覆盖原文位置，保留原图背景，可对照和导出"></p>

原位翻译适合横排、背景清晰的画面。小字、斜排、复杂纹理可能造成错字。识别位置不可靠、行号不匹配或文字放不下时，轻划会显示文字结果。普通截图不会触发翻译。

## 按需添加工具

**Windows 0.17.0**　中键打开宫格，拖动图标可排序，右上角可切换列表。输入文字自动搜索，划词后按中键仍直接翻译。进入「插件商店」即可搜索、安装和更新，按 F1 查看详情，按回车执行按钮操作。核对版本、作者和权限后确认，装好即可打开，Ctrl + D 可固定到首页。商店从 plugins.snapling.net 获取目录和所选插件，搜索在本机完成。F5 刷新，断网时可浏览上次缓存的目录。

计算器、单位换算、速记、提取文字和屏幕取色已内置。[打开四语插件库](https://plugins.snapling.net/?lang=zh-CN)可以找到 JSON 美化、字符统计、校对、局域网传文件等工具。下载 `.snapling` 后双击，或在插件页拖入、粘贴文件、按 Ctrl + I 多选。核对用途和数据去向后确认。

<p align="center"><img src="previews/plugins.png" width="516" alt="插件管理可搜索、切换分类、翻页和固定到首页"></p>

- Ctrl + D 切换首页固定。Ctrl + S 导出自定义插件，Ctrl + Delete 确认移除。
- 从插件库按需添加五款本机工具，合并或提取 PDF 页面、批量缩放图片、预览并批量改名、生成二维码、逐行对比文本。无需模型和密钥。

- 免费添加[库存核对](https://plugins.snapling.net/?lang=zh-CN#id=shopdesk.inventory-check)后搜 `SKU`，点「载入示例」或拖入两张表。确认 A、B 和货号列，查看数量变化、缺项及重复项。结果可另存为 Excel，全程在本机处理。
- 导入[局域网传文件](https://plugins.snapling.net/?lang=zh-CN#id=studio.lan-transfer)后搜 `lan`。点「开始共享」才开放访问。同网段持有链接的人均可通过明文 HTTP 收发文件，仅用于可信网络。结束前请另存收到的文件。
- 把[制作 Skill](skills/snapling-plugin/)交给 Agent，提供一个输入输出例子，生成自己的工具。[插件指南](docs/轻划插件.md) · [预览、投稿或推荐](https://github.com/JeffGuo7/Snapling-Plugins/blob/main/CONTRIBUTING.md)

## 数据与升级

- **翻译会发送什么？** 在线翻译会将原文发给所选服务，可能计费。默认在本机识别截图，发送识别出的文字。视觉模式每次确认后才发送框选灰度图。模型插件每次执行也会先询问。
- **密钥存在哪里？** Windows 凭据管理器按用户与服务商保存密钥。轻划不保存翻译历史，不读取个人 Pi 配置、会话或扩展。
- **划词读不到怎么办？** 轻划优先使用 Windows 辅助功能。在部分浏览器中可能尝试 Ctrl + C 并恢复原文字剪贴板，剪贴板历史仍可能保留此次复制。可用 Alt + Q 手动粘贴。请勿翻译敏感信息。
- **安装和卸载**　默认安装在 `%LOCALAPPDATA%\Programs\Snapling`。升级前请保存文件并结束共享。0.9.0 不再加载旧版离线翻译模型。卸载会保留 `plugins.json` 与 `note.txt`，速记是明文。
- **校验下载**　安装包暂未数字签名。用 `Get-FileHash .\Snapling-Setup-x64.exe -Algorithm SHA256` 与[发布页](https://github.com/JeffGuo7/Snapling/releases/latest)的校验值对照。

## 开发与许可

[构建与测试](CONTRIBUTING.md) · [跨平台能力表](docs/跨平台架构.md) · [国际化](docs/国际化.md) · [0.17.0 变更](CHANGELOG.md)

Windows x64 提供正式安装包。macOS 和 Linux 的[预览版](docs/跨平台架构.md)支持宫格、内置插件商店和截图原位翻译。Wayland 需通过系统设置绑定快捷键。

轻划自有代码采用 [MIT 许可证](LICENSE)。第三方软件、图标及商标各有归属，见[来源与许可](portable/来源与许可.txt)、[Pi](kernel/licenses/pi.txt) 和 [Node.js](kernel/licenses/node.txt)。

## 联系与反馈

- **<a href="mailto:guojeff7@gmail.com">guojeff7@gmail.com</a>**　有使用疑问、合作想法或需要私下沟通的内容，欢迎写信给我。
- **[反馈轻划问题](https://github.com/JeffGuo7/Snapling/issues/new/choose)**　请附上轻划版本、操作系统、显示缩放比例和复现步骤。

GitHub 上的反馈会公开。请先移除 API 密钥、个人信息和截图中的敏感内容。
