<p align="center"><img src="assets/swift.png" width="80" alt="轻划"></p>
<h1 align="center">轻划 · Snapling</h1>
<p align="center"><strong>简体中文</strong> · <a href="README.en.md">English</a></p>
<p align="center">选中文字，按一下鼠标中键看译文。框选屏幕，按 T 在原图上看翻译。</p>
<p align="center">
  <a href="https://github.com/JeffGuo7/Snapling/actions/workflows/platform-check.yml"><img src="https://github.com/JeffGuo7/Snapling/actions/workflows/platform-check.yml/badge.svg?branch=main" alt="持续集成"></a>
  <a href="https://github.com/JeffGuo7/Snapling/releases/latest"><img src="https://img.shields.io/github/v/release/JeffGuo7/Snapling?label=Windows%20x64&amp;color=087c71" alt="最新版本"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-42546A" alt="MIT License"></a>
</p>
<p align="center">
  <strong><a href="https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Setup-x64.exe">下载 Windows x64 安装程序</a></strong>
  · <a href="https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Offline-x64.exe">可选离线组件</a>
  · <a href="https://github.com/JeffGuo7/Snapling/releases">更新记录</a>
</p>

<p align="center"><img src="previews/screenshot-translation.png" width="608" alt="原位翻译示例，标题和正文保留各自位置、颜色和背景，底部可对照原图或复制译图"></p>

轻划是用 Rust 编写的桌面中英翻译和截图工具。**截图装好就能用**。翻译可以接入自己的模型服务，也可以加装离线组件，断网使用。当前提供 Windows x64 安装包，macOS 和 Linux 的[实验性入口](docs/跨平台架构.md)需要从源码构建。

## 第一次使用

1. 运行 [Snapling-Setup-x64.exe](https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Setup-x64.exe)，完成后勾选「立即启动轻划」。主程序自带 Pi 模型调用模块和运行环境，无需另装 Pi、Node.js 或 Python。
2. 按 **Alt + Q** 打开工具搜索，点击「模型设置」，按下表选择一种翻译方式。
3. 选中一句英文或中文，按一下鼠标中键。双击译文即可复制，点击窗口外部收起。

| 翻译方式 | 如何设置 | 数据发送到哪里 |
| --- | --- | --- |
| 在线模型 | 选择服务商和模型，输入对应的 API 密钥并保存 | 原文发给所选服务，费用和权限取决于账号 |
| 本地离线 | 安装主程序后先退出轻划，运行[离线组件](https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Offline-x64.exe)。重启轻划，选择「本地离线」并保存 | 中英互译和英汉词典在本机运行，无需密钥 |

内置 23 个在线入口，包括 DeepSeek、OpenCode Go、OpenAI、Gemini、Claude、Kimi、MiniMax 和 OpenRouter。可按中英文名称搜索，各入口分别保存密钥和模型选择。查看[服务商与套餐说明](docs/模型接入.md)。

<details>
<summary>查看模型设置与搜索界面</summary>

<p align="center"><img src="previews/model-search.png" width="660" alt="按服务商筛选，搜索模型名称，查看图片支持情况"></p>

</details>

## 默认快捷操作

| 操作 | 效果 |
| --- | --- |
| 划词后按中键，或按 `Ctrl + Alt + T` | 弹出译文。长译文可滚动 |
| 未划词时按中键 | 在指针旁打开工具搜索，在原处再按一次收起 |
| `Alt + Q` 或单击托盘图标 | 搜索工具，支持 `jt`、`fanyi`、`screenshot` 等别名。方向键选择，回车打开 |
| 输入整句后按回车 | 翻译，完成后再按回车复制。`Ctrl + Enter` 可强制翻译与工具同名的文字 |
| `Ctrl + Alt + S` | 框选屏幕。按 `T` 翻译，回车或双击复制原图，`S` 保存 PNG |
| `Alt` + 中键 | 本次中键交给当前应用 |
| `Esc` | 取消截图、关闭小窗，或从翻译页返回工具搜索 |

<p align="center"><img src="previews/launcher.png" width="516" alt="中键工具搜索面板"></p>
<p align="center"><img src="previews/translation-card.png" width="388" alt="中键划词翻译小窗"></p>

## Windows 0.8.0 新功能

从 0.7.0 直接覆盖升级即可。主程序保留原有模型配置，自定义插件可独立导入和更新。

- **插件**　点底栏「插件」可打开计算器、单位换算、速记、提取文字和屏幕取色。常用项可加入首页。选择「导入插件」载入单个 `.snapling` 文件。查看[插件指南](docs/轻划插件.md)或把[制作 Skill](skills/snapling-plugin)交给自己的 Agent。
- **搜索设置**　输入 [设置](previews/find-settings.png) 可选[唤醒与快捷键](previews/wake.png)或[模型设置](previews/model-setup.png)。搜 `ocr` 会显示「截图翻译」及操作提示。按 `Ctrl + Enter` 仍可翻译输入的词。
- **中键开关**　点工具搜索底部的「唤醒」，或右键托盘图标选「唤醒与快捷键」。可关闭无选区时的搜索面板，或停用整个中键功能。修改自动保存，重启后仍生效。
- **全局快捷键**　在同一窗口点选搜索、划词翻译或截图，再按新组合键。支持 `Ctrl` 或 `Alt` 加字母或数字，也可用 `F1`–`F11`。`Ctrl + C`、`Ctrl + V` 等常用编辑键保留给原应用。新键被占用或保存失败时保留原键。按 `Delete` 恢复选中行的默认键，按 `Esc` 取消改键。
- **测试连接**　在「模型设置」中点击「测试连接」，只用 `Hello` 作为原文请求所选在线模型。测试可能计费，不会保存配置，也不测试截图识别。
- **调整截图**　框选后拖动选区内部可移动，拖动任意边或角可调整大小。选区外拖动可重新框选。调整好再按 `T` 翻译。
- **重试文字翻译**　截图已识别出原文但翻译失败时，此按钮只重试文字，不会重新发送图片。需要译图时请点「重新框选」。

<details>
<summary>查看插件管理和自定义插件效果</summary>

<p align="center"><img src="previews/plugins.png" width="516" alt="切换首页插件或导入自定义插件"></p>
<p align="center"><img src="previews/plugin-result.png" width="516" alt="标题转短链名插件的本地处理结果"></p>

直接试用[新品商品名](skills/snapling-plugin/assets/new-product-title.snapling)或[中文润色](skills/snapling-plugin/assets/polish.snapling)。前者在本地处理。后者每次确认后才将插件指令和当前输入发送到所选在线模型，可能计费。速记使用本地明文文件。卸载时保留便笺和插件配置。

</details>

## 截图原位翻译

框选图片、视频字幕或扫描件，松开鼠标后按 **T**。轻划先显示选区原图，再把译文放回原文位置。点「看原图」对照，点「看译图」返回。**复制译图**和**存译图**导出原尺寸图片，不包含工具栏。也可以单独复制原文或译文。

<p align="center"><img src="previews/screenshot.png" width="520" alt="框选后可复制、翻译、保存或取消"></p>

默认用 Windows 在本机识别文字，系统组件不可用时尝试已安装的 Tesseract。这样即使模型只支持文字，也能翻译截图。横排文字和纯色背景效果较好。小字、复杂纹理或斜排可能影响识别。位置不可靠、行数不匹配或译文放不下时会显示文字结果。

## 隐私与常见问题

- **截图会上传吗？** 普通截图不会触发翻译。默认识别模式下，在线服务只收到识别出的文字。手动选择视觉模式后，每次都会列出服务商和模型，确认后才会发送选区灰度图。
- **密钥存在哪里？** Windows 凭据管理器按当前用户和服务商保存密钥，可在「模型设置」清除。轻划不保存翻译历史，也不读取个人 Pi 配置、会话或扩展。
- **划词读不到怎么办？** 优先使用 Windows 辅助功能。部分浏览器下会临时模拟 `Ctrl + C` 并尝试恢复原文字剪贴板，剪贴板历史仍可能保留内容。可改用 `Alt + Q` 粘贴翻译。处理敏感内容前请检查翻译方式和剪贴板设置。
- **中键与其他软件冲突？** 按住 `Alt` 再按中键可临时跳过轻划。若只需划词翻译，在托盘菜单关闭未划词时的中键面板。中键开关重启后仍会保留。
- **如何自启或完全退出？** 默认不开机自启。工具搜索和托盘菜单均可切换当前用户的登录启动项。点「×」只收起窗口，点「退出」或托盘菜单的「退出轻划」才结束进程。
- **离线模型占内存？** 默认闲置 45 秒后释放模型。托盘菜单的「离线省内存模式」会在翻译后立即释放，下次翻译整句时重新加载。

<details>
<summary>安装位置、升级、卸载和文件校验</summary>

按当前用户安装到 `%LOCALAPPDATA%\Programs\Snapling`，创建桌面和开始菜单快捷方式。升级前请保存设置。由 0.3 版升级时会移除旧版自带的模型和词典，继续离线使用需加装离线组件。卸载时在 Windows「已安装的应用」中搜索「轻划」。

安装包暂未数字签名。在下载目录运行以下命令，与[发布页](https://github.com/JeffGuo7/Snapling/releases/latest)中的 SHA-256 对照。

```powershell
Get-FileHash .\Snapling-Setup-x64.exe -Algorithm SHA256
```

</details>

## 开发与反馈

- [构建、测试与贡献](CONTRIBUTING.md) · [跨平台架构](docs/跨平台架构.md) · [工具扩展设计](docs/uTools-交互调研与扩展设计.md)
- [提交问题](https://github.com/JeffGuo7/Snapling/issues/new/choose)时请附版本、系统和复现步骤，移除密钥及截图中的个人信息。

## 许可证

轻划自有代码采用 [MIT 许可证](LICENSE)。第三方软件、离线模型、词典数据和服务商图标沿用各自的许可。详见[第三方来源与许可](portable/来源与许可.txt)、[Pi 许可](kernel/licenses/pi.txt)和 [Node.js 许可](kernel/licenses/node.txt)。服务商商标归各自所有者所有。
