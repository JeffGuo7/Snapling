<p align="center"><img src="assets/swift.png" alt="轻划" width="88"></p>
<h1 align="center">轻划 · Snapling</h1>
<p align="center">Windows 上的离线中英翻译和截图工具</p>
<p align="center"><strong><a href="https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Setup-x64.exe">下载 Windows x64 安装程序</a></strong> · <a href="https://github.com/JeffGuo7/Snapling/releases">版本记录</a></p>

按一下鼠标中键，在鼠标旁打开「截图 / 翻译」小面板。先拖选或双击选词，再按中键，就能直接看到译文。

<p align="center"><img src="previews/middle-panel.png" width="237" alt="中键小面板，截图与翻译"></p>

<p align="center"><img src="previews/bar-result.png" width="540" alt="轻划输入栏和翻译结果"></p>

## 安装

下载 [Snapling-Setup-x64.exe](https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Setup-x64.exe)，双击安装，完成后勾选「立即启动轻划」。安装程序包含中英双向模型、词典和运行库。使用时无需联网、账号、API 密钥或 Python。

- 已在 Windows 11 x64 测试。按当前用户安装到 `%LOCALAPPDATA%\Programs\Snapling`，会创建桌面和开始菜单快捷方式。
- 默认不开机自启。右键单击托盘的飞燕图标可退出。卸载请在 Windows 设置的「已安装的应用」中搜索「轻划」。
- 当前安装包未做数字签名。可用 PowerShell 的 `Get-FileHash .\Snapling-Setup-x64.exe -Algorithm SHA256` 核对发布页列出的文件摘要。

## 使用

| 操作 | 功能 |
| --- | --- |
| 按一下鼠标中键 | 打开小面板，点「截图」框选，点「翻译」输入文字。在原地再按一下中键收起 |
| 拖选或双击选词后按鼠标中键 | 弹出译文。双击译文复制，点外部关闭 |
| Ctrl + Alt + T | 翻译当前选区 |
| Alt + Q 或单击托盘图标 | 打开输入栏。输入或粘贴文字后按回车翻译，再按回车复制 |
| Ctrl + Alt + S | 框选截图。回车或双击复制，按 S 保存 PNG |
| Esc | 收起窗口或取消截图 |

<p align="center"><img src="previews/selection.png" alt="划词翻译小窗" width="344"></p>
<p align="center"><img src="previews/screenshot.png" alt="截图框选及操作按钮" width="520"></p>

## 隐私与兼容性

- 翻译在本机完成，程序不记录翻译历史。英文单词优先查询本地词典。句子按需加载一个方向的模型，闲置 45 秒后释放。较长的内容请分段选择，专业术语和混合语言可能误译。
- 优先通过 Windows 辅助功能读取选区。部分浏览器不提供选区时，轻划可能临时模拟 Ctrl + C，随后尝试还原原有文字剪贴板。系统剪贴板历史或第三方管理器可能保留复制内容。请勿用它翻译敏感数据。
- 无法取词时，可复制后按 Alt + Q 粘贴翻译。按住 Alt 再按中键可临时跳过轻划。右键托盘取消「未划词时中键打开小面板」即可只保留划词翻译，取消「启用鼠标中键」可完全暂停中键功能。重启后恢复默认。

## 构建

开发需要 Windows x64、Rust stable MSVC、Visual Studio C++ Build Tools、Windows SDK 和 PowerShell 7。重建数据需要 Python 3 和 requests。制作安装程序还需要 NSIS 3 Unicode 版和 Visual C++ x64 可再发行组件。

1. 安装 Python 的 requests 和 Windows x64 CPU 版 onnxruntime。发布构建使用 onnxruntime 1.31.1。
2. 在项目根目录执行下列命令。模型按固定版本下载并校验，生成数据和二进制文件没有提交到 Git。

```powershell
python fetch_models.py
python dictionary.py
$ort = python -c "import onnxruntime,pathlib;print(pathlib.Path(onnxruntime.__file__).parent)"
Copy-Item "$ort\capi\onnxruntime.dll","$ort\capi\onnxruntime_providers_shared.dll" portable
cargo test --release --locked
./installer/build.ps1
```

输出文件位于 `dist/Snapling-Setup-x64.exe`。可通过 `-MakeNSIS` 指定 makensis.exe，`-CRT` 指定 Microsoft.VC143.CRT 目录。若替换 ONNX Runtime 版本，请同步更新许可和第三方声明。图标源文件在 assets 目录。

模型、词典及运行库的来源和许可见[第三方说明](portable/来源与许可.txt)。安装目录还包含 Rust 依赖的许可文本。
