<p align="center"><img src="assets/swift.png" alt="轻划" width="88"></p>
<h1 align="center">轻划 · Snapling</h1>
<p align="center">Windows 上的中英翻译和截图工具 · 内置 Pi 模型接口</p>
<p align="center"><strong><a href="https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Setup-x64.exe">下载 Windows x64 安装程序</a></strong> · <a href="https://github.com/JeffGuo7/Snapling/releases">版本记录</a></p>

按一下鼠标中键，在鼠标旁打开「截图 / 翻译」小面板。先拖选或双击选词，再按中键，就能直接看到译文。

<p align="center"><img src="previews/middle-panel.png" width="290" alt="中键小面板，截图、翻译与退出"></p>

<p align="center"><img src="previews/bar-result.png" width="584" alt="轻划输入栏和翻译结果"></p>

## 安装

下载 [Snapling-Setup-x64.exe](https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Setup-x64.exe)，双击安装，完成后勾选「立即启动轻划」。主程序自带 Pi 的模型调用模块和运行环境，无需另外安装 Pi、Node.js 或 Python。截图装好就能用。

**在线翻译**　按 Alt + Q，点「模型」，选择服务和模型，输入自己的 API 密钥，点「保存」。内置 [DeepSeek](https://api-docs.deepseek.com/) 和 [OpenCode Go](https://opencode.ai/docs/console/go/) 中部分支持 Chat Completions 的模型。OpenCode Go 主要面向编程助手，翻译请求可能受限。模型可用性、费用和额度由服务商决定。

**离线翻译**　先装主程序并退出轻划，再运行 [Snapling-Offline-x64.exe](https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Offline-x64.exe)。重新打开轻划，点「模型」，选择「本地离线」并保存。此时中英双向翻译和英汉词典都能断网使用，无需密钥。

**从 0.3 版升级**　主安装包会移除旧版附带的模型和词典。希望继续离线使用时，请一并下载离线组件。升级后不会自动开启在线翻译。

- 已在 Windows 11 x64 测试。按当前用户安装到 `%LOCALAPPDATA%\Programs\Snapling`，会创建桌面和开始菜单快捷方式。
- 默认不开机自启。在中键小面板或 Alt + Q 输入栏点「退出」，或者右键单击托盘的飞燕图标选择「退出轻划」。卸载请在 Windows 设置的「已安装的应用」中搜索「轻划」。
- 当前安装包未做数字签名。可用 PowerShell 的 `Get-FileHash .\Snapling-Setup-x64.exe -Algorithm SHA256` 核对发布页列出的文件摘要。

## 使用

| 操作 | 功能 |
| --- | --- |
| 按一下鼠标中键 | 打开小面板，点「截图」框选，点「翻译」输入文字。在原地再按一下中键收起 |
| 拖选或双击选词后按鼠标中键 | 弹出译文。双击译文复制，点外部关闭 |
| Ctrl + Alt + T | 翻译当前选区 |
| Alt + Q 或单击托盘图标 | 打开输入栏。输入或粘贴文字后按回车翻译，再按回车复制 |
| Ctrl + Alt + S | 框选截图。回车或双击复制，按 S 保存 PNG |
| × 或 Esc | 收起窗口，轻划继续在后台运行。截图时按 Esc 取消 |
| 退出 | 完全退出轻划，释放中键和快捷键。双击桌面快捷方式可再次启动 |

## 模型和内存

- Rust 负责界面、取词和截图。在线翻译时才启动随附的 [Pi AI](https://github.com/earendil-works/pi/tree/v1.8.0/packages/ai) 模型接口，完成后退出。它不加载个人 Pi 配置、聊天历史、工具或扩展。
- 离线组件为每个方向的编码器和解码器共享相同的词向量，合计节省约 63.5 MiB。默认闲置 45 秒后释放模型。右键托盘图标可勾选「离线省内存模式」，翻译结束立即释放，下次翻译整句时重新加载。重启后恢复默认。

<p align="center"><img src="previews/selection.png" alt="划词翻译小窗" width="344"></p>
<p align="center"><img src="previews/screenshot.png" alt="截图框选及操作按钮" width="520"></p>

## 隐私与兼容性

- 在线翻译会把主动翻译的原文发送给所选服务。密钥按服务保存在当前用户的 Windows 凭据管理器，可在「模型」中清除。轻划不保存翻译历史，不上传截图，不会在翻译失败后自动改用其他服务。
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

输出文件位于 `dist/Snapling-Setup-x64.exe` 和 `dist/Snapling-Offline-x64.exe`。可通过 `-MakeNSIS` 指定 makensis.exe，`-CRT` 指定 Microsoft.VC143.CRT 目录。若替换 ONNX Runtime 版本，请同步更新许可和第三方声明。图标源文件在 assets 目录。

模型、词典及运行库的来源和许可见[第三方说明](portable/来源与许可.txt)。安装目录还包含 Rust 依赖的许可文本。
