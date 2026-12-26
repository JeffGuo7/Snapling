<p align="center"><img src="assets/swift.png" alt="轻划" width="88"></p>
<h1 align="center">轻划 · Snapling</h1>
<p align="center">Windows 上的中英翻译和截图工具 · 内置 Pi 模型接口</p>
<p align="center"><strong><a href="https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Setup-x64.exe">下载 Windows x64 安装程序</a></strong> · <a href="https://github.com/JeffGuo7/Snapling/releases">版本记录</a></p>

轻划在鼠标旁打开工具搜索，输入文字可以找工具或直接翻译。先拖选或双击选词，再按中键，直接看到译文。

当前发布的是 Windows x64 版 0.7.0。macOS 和 Linux 已有实验性入口，详见[跨平台支持与验证](docs/跨平台架构.md)。

<p align="center"><img src="previews/launcher.png" width="516" alt="搜索工具和输入翻译文字"></p>

<p align="center"><img src="previews/translation-card.png" width="388" alt="划词翻译小窗"></p>

## 安装

下载 [Snapling-Setup-x64.exe](https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Setup-x64.exe)，双击安装，完成后勾选「立即启动轻划」。主程序自带 Pi 的模型调用模块和运行环境，无需另外安装 Pi、Node.js 或 Python。截图装好就能用。

**在线翻译**　按 Alt + Q，点「模型设置」。左侧搜索服务商，右侧点「模型」筛选模型 ID，回车确认，Esc 取消。填写对应的 API 密钥并保存。每个在线入口独立保存密钥和上次选用的模型。

**模型设置**　[服务商目录](kernel/providers.json) 包含 23 个在线入口和本地离线，支持 DeepSeek、OpenCode Go、OpenAI、Google Gemini、Anthropic Claude、Kimi、MiniMax、OpenRouter 等。模型旁标明是否支持图片，纯文字模型也能搭配本机文字识别进行截图翻译。

<p align="center"><img src="previews/settings.png" alt="模型设置" width="660"></p>

内置目录随 Pi 版本构建，无需另装供应商插件。可见的模型取决于内置目录，实际权限、支持的输入和计费以服务商账号为准。选择千问 Token Plan、智谱 Coding Plan 或 OpenCode 等入口时，请确认使用对应地区和套餐的密钥。详见[模型接入说明](docs/模型接入.md)。

**离线翻译**　先装主程序并退出轻划，再运行 [Snapling-Offline-x64.exe](https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Offline-x64.exe)。重新打开轻划，点「模型设置」，选择「本地离线」并保存。此时中英双向翻译和英汉词典都能断网使用，无需密钥。

**从 0.3 版升级**　主安装包会移除旧版附带的模型和词典。希望继续离线使用时，请一并下载离线组件。升级后不会自动开启在线翻译。

- 已在 Windows 11 x64 测试。按当前用户安装到 `%LOCALAPPDATA%\Programs\Snapling`，会创建桌面和开始菜单快捷方式。
- 默认不开机自启。可在工具搜索左下角或托盘右键菜单切换「开机自启」。启用后仅为当前用户登记登录启动项，登录时静默驻留托盘。关闭开关或卸载会清除启动项。在中键面板或 Alt + Q 窗口点「退出」，或者右键单击托盘的飞燕图标选择「退出轻划」。卸载请在 Windows 设置的「已安装的应用」中搜索「轻划」。
- 当前安装包未做数字签名。可用 PowerShell 的 `Get-FileHash .\Snapling-Setup-x64.exe -Algorithm SHA256` 核对发布页列出的文件摘要。

## 快捷键和操作

| 操作 | 功能 |
| --- | --- |
| 按一下鼠标中键 | 在指针旁打开工具搜索。原地再按一次收起 |
| 拖选或双击选词后按鼠标中键 | 弹出译文。双击译文复制，点外部关闭 |
| Ctrl + Alt + T | 翻译当前选区 |
| Alt + Q 或单击托盘图标 | 打开工具搜索。可输入名称、拼音或别名，如 jt、fanyi 或 screenshot。上下键选择，回车打开 |
| 输入整句并按回车 | 直接翻译，翻译结束后再按回车复制 |
| Ctrl + Enter | 直接翻译输入的内容，包括和工具名相同的文字 |
| Ctrl + Alt + S | 框选截图。按 T 翻译，回车或双击复制图片，按 S 保存 PNG |
| × 或 Esc | × 收起窗口。Esc 从翻译页回到工具搜索，再按一次收起。截图时按 Esc 取消 |
| 退出 | 完全退出轻划，释放中键和快捷键。双击桌面快捷方式可再次启动 |

## 截图翻译

按 **Ctrl + Alt + S** 框选图片、视频字幕或扫描件中的文字，松开后点「翻译」或按 **T**。轻划会先显示框选的原图，再尽量把译文放回原文位置。点击「看原图」对照，点「看译图」切回。选择「复制译图」或「存译图」可导出原尺寸的翻译图片，工具栏不会出现在图片里。也可以单独复制原文或译文。按 Esc 关闭，再按 Ctrl + Alt + S 可以重新框选。

普通截图不会触发翻译。原图、译图都只在内存中处理，只有主动复制或保存时才会写入剪贴板或图片文件。横排文字和纯色背景效果较好。复杂纹理、斜排、小字或紧密排版可能影响效果。识别位置不可靠、行数不匹配或译文放不下时会显示文字结果。

「模型设置」中的识别方式默认为「自动（仅本机）」。先用 Windows 识别，组件不可用时尝试已安装的 Tesseract。在线翻译仅发送识别出的文字，图片留在本机。配合离线模型可断网使用。识别不准时可放大原文再框选，缺少组件时请检查 Windows 中文或英文文字识别功能。

选择「视觉模型」需使用支持图片的在线模型。每次发送前都会显示服务和模型名称，只有确认后才会将本次框选区域的灰度图发给该服务，可能产生费用。取消后本次翻译结束。

<p align="center"><img src="previews/screenshot.png" alt="截图框选及操作按钮" width="520"></p>
<p align="center"><img src="previews/screenshot-translation.png" alt="截图上的译文以及原图对照、复制和保存按钮" width="608"></p>

## 模型和内存

- Rust 负责界面、取词和截图。在线翻译时才启动随附的 [Pi AI](https://github.com/earendil-works/pi/tree/v1.8.0/packages/ai) 模型接口，完成后退出。它不加载个人 Pi 配置、聊天历史、工具或扩展。
- 离线组件为每个方向的编码器和解码器共享相同的词向量，合计节省约 63.5 MiB。默认闲置 45 秒后释放模型。右键托盘图标可勾选「离线省内存模式」，翻译结束立即释放，下次翻译整句时重新加载。重启后恢复默认。

新工具可在 [工具注册表](src/tools.rs) 中声明名称、别名、描述、图标和动作。详见[工具搜索与扩展设计](docs/uTools-交互调研与扩展设计.md)。

## 隐私与兼容性

- 在线翻译会把主动翻译的原文发送给所选服务。密钥按服务保存在当前用户的 Windows 凭据管理器，可在「模型设置」中清除。轻划不保存翻译历史，不会自动发送图片或切换服务。
- 选择本地离线时，英文单词优先查词典，整句按需加载一个方向的模型。较长的内容请分段选择，专业术语和混合语言可能误译。
- 优先通过 Windows 辅助功能读取选区。部分浏览器不提供选区时，轻划可能临时模拟 Ctrl + C，随后尝试还原原有文字剪贴板。系统剪贴板历史或第三方管理器可能保留复制内容。请勿用它翻译敏感数据。
- 无法取词时，可复制后按 Alt + Q 粘贴翻译。按住 Alt 再按中键可临时跳过轻划。右键托盘取消「未划词时中键打开小面板」即可只保留划词翻译，取消「启用鼠标中键」可完全暂停中键功能。重启后恢复默认。

## 构建

开发需要 Windows x64、Rust stable MSVC、Visual Studio C++ Build Tools、Windows SDK 和 PowerShell 7。打包主程序还需要 Node.js 24、npm 和 NSIS 3 Unicode 版。构建时下载并校验 Pi 和 Node.js 的许可文件。

```powershell
npm --prefix kernel ci --ignore-scripts
npm --prefix kernel test
cargo test --release --locked -- --skip engine::tests::offline
./installer/build.ps1
```

可选离线组件还需要 Visual C++ x64 可再发行组件和 Python 3，安装 requests、onnx 1.24.0、Windows x64 CPU 版 onnxruntime 1.31.1。然后执行以下命令。

```powershell
python fetch_models.py
python dictionary.py
$ort = python -c "import onnxruntime,pathlib;print(pathlib.Path(onnxruntime.__file__).parent)"
Copy-Item "$ort\capi\onnxruntime.dll","$ort\capi\onnxruntime_providers_shared.dll" portable
cargo test --release --locked
./installer/build.ps1 -Offline
```

构建脚本将共享词向量写入 `target/compact-models`，回读校验四个模型与原始内容一致后再打包。原始模型仍保留在构建用的 portable 目录中。

输出文件位于 `dist/Snapling-Setup-x64.exe` 和 `dist/Snapling-Offline-x64.exe`。可通过 `-MakeNSIS` 指定 makensis.exe，`-CRT` 指定 Microsoft.VC143.CRT 目录。若替换 ONNX Runtime 版本，请同步更新许可和第三方声明。图标的 SVG 源文件和多尺寸 ICO 在 [assets](assets) 目录。修改 SVG 后用 PowerShell 运行 `./assets/package-icon.ps1` 重新生成图标。绘图依赖仅在生成图标时使用。

在本机运行 `cargo test --release --locked render_bench -- --ignored --nocapture --test-threads=1`，可以分别测量双工具面板切换和模拟 4K 桌面框选拖动的绘制耗时。各预热 10 次，再统计 200 帧，不包含系统合成、输入延迟或翻译推理。

模型、词典及运行库的来源和许可见[第三方说明](portable/来源与许可.txt)。安装目录还包含 Rust 依赖的许可文本。
