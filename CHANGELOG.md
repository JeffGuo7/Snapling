# 轻划更新记录 · Snapling changelog
## [0.19.0](https://github.com/JeffGuo7/Snapling/releases/tag/v0.19.0) · 在中键面板组合插件操作

- 在插件商店安装「编号整理」，中键输入「规范货号然后整理文本：ab-01」。核对步骤后确认，得到 AB01。按 Ctrl / ⌘ + J 可接着编辑。
- [插件库](https://plugins.snapling.net/?lang=zh-CN#mode=actions)新增五款可选插件。编号整理用于规范货号，媒体处理提供图片和 WAV 操作，订单检查与库存预警可只读检查表格。本机报告可配合对应插件将结果另存为 TXT。
- 可以用普通话听写输入任务，核对后再执行。原有划词翻译、截图和旧版插件仍可使用。[四语命令与示例文件](examples/actions/README.md)

**English** · Install Code cleanup from the plugin store. Middle-click and type “Normalize SKU then Clean text: ab-01”. Review both steps and confirm to get AB01. Press Ctrl / ⌘ + J to edit the result.

**日本語** · ストアで「コード整理」をインストールし、中クリックで「商品コード整形、次にテキスト整理：ab-01」と入力します。手順を確認して実行すると AB01 が返ります。Ctrl / ⌘ + J で結果を編集できます。

**한국어** · 스토어에서 코드 정리를 설치하고 마우스 가운데 버튼을 누른 뒤 “상품 코드 정규화 다음 텍스트 정리: ab-01”을 입력하세요. 단계를 확인하고 실행하면 AB01이 표시됩니다. Ctrl / ⌘ + J로 결과를 편집할 수 있습니다.

## [0.18.0](https://github.com/JeffGuo7/Snapling/releases/tag/v0.18.0) · 中键面板复用结果与普通话听写预览

- 在中键面板输入「帮我算一下 128 × 0.85」，得到 108.8 后按 Ctrl / ⌘ + J，补上「 × 3」即可继续计算。回填不会自动执行，也不会改写剪贴板。
- 按 Ctrl / ⌘ + M 启动普通话听写，查看音量、录音时间和临时文字。回车结束，检查后再回车提交。选中文字再听写可以只替换选区，Esc 可取消。
- 减少录音缓冲区复制和搜索时的重复分配，修复连续按键、取消后迟到的识别结果及插件接手时的面板状态问题。原有普通话语音包可继续使用。[使用说明](assistant/HUB.md)

**English** · Press Ctrl / ⌘ + J to bring a short, single-line result back into the launcher. Press Ctrl / ⌘ + M to dictate in Mandarin with a live preview. Press Enter to finish dictating, review the text, then press Enter again to submit.

**日本語** · Ctrl / ⌘ + J で短い 1 行の結果を入力欄に戻せます。Ctrl / ⌘ + M で中国語（普通話）の音声入力を開始すると、認識中の文字が表示されます。Enter で録音を止め、内容を確認してからもう一度 Enter で実行します。

**한국어** · Ctrl / ⌘ + J로 짧은 한 줄 결과를 입력란에 다시 넣을 수 있습니다. Ctrl / ⌘ + M을 누르고 중국어 표준어로 말하면 인식 중인 텍스트가 표시됩니다. Enter로 녹음을 마치고 내용을 확인한 후 Enter를 다시 눌러 실행하세요.

## [0.17.1](https://github.com/JeffGuo7/Snapling/releases/tag/v0.17.1) · 修复麦克风启动时听写中断

- 修复部分麦克风阵列刚打开就退出听写的问题。短暂丢帧后，中键面板和独立助手都会继续录音。
- 设备被占用、权限被拒、设备不可用和语音没听清会显示不同提示。连续 3 秒未收到音频帧时会提示检查连接。
- 现有普通话语音包可以继续使用。按 Ctrl / ⌘ + M 开始或结束听写，按 Esc 取消。[听写排查](assistant/HUB.md)

**English** · Dictation now continues if the microphone briefly drops audio at startup. Press Ctrl / ⌘ + M to start or stop Mandarin dictation. The panel now distinguishes a busy microphone, denied access and unclear speech.

**日本語** · マイクの起動時に音声が一瞬途切れても、入力を続けられます。Ctrl / ⌘ + M で中国語の音声入力を開始・停止できます。マイクの使用中、アクセス拒否、聞き取り失敗を区別して表示します。

**한국어** · 마이크를 켤 때 소리가 잠시 끊겨도 음성 입력이 계속됩니다. Ctrl / ⌘ + M으로 중국어 받아쓰기를 시작하거나 중지하세요. 마이크 사용 중, 접근 권한 거부, 음성 인식 실패를 구분해 안내합니다.

## [0.17.0](https://github.com/JeffGuo7/Snapling/releases/tag/v0.17.0) · 中键直接执行任务

- 空白处按中键，输入任务，回车自动选择工具。计算和文本处理结果直接显示在面板里。独立插件仍可打开自己的窗口。
- 点击麦克风或按 Ctrl / ⌘ + M 开始和停止普通话听写，转写内容可编辑。听写在本机完成，语音模型另行导入。
- 确认后才会发送模型请求或执行需要授权的操作。回车不会代替确认。选中文字按中键仍直接翻译，输入框内用 Ctrl / ⌘ + Enter 翻译，截图后按 T 翻译。
- [使用指南](assistant/HUB.md) · [平台说明](docs/跨平台架构.md)

**English** · Run typed or dictated tasks directly in the launcher. Review requests before sending them to a model. Existing translation and capture shortcuts still work.

**日本語** · メニューで依頼を入力し、ツールを自動選択。中国語の音声入力に対応し、モデルへの送信前に内容を確認できます。中クリック翻訳と画面切り取りも引き続き使えます。

**한국어** · 메뉴에서 직접 입력하거나 중국어로 말하면 도구가 자동으로 선택됩니다. 모델로 전송하기 전에 내용을 확인하세요. 기존 번역 및 캡처 단축키는 그대로 유지됩니다.

## [0.16.0](https://github.com/JeffGuo7/Snapling/releases/tag/v0.16.0) · 桌面助手

- 原有中键菜单、划词翻译、截图和截图翻译保留。选「助手」或按 Ctrl + Shift + Enter 交给助手，普通文字仍可用 Ctrl + Enter 翻译。
- Windows 助手使用原生控件，表格、语音和模型任务按需启动。表格助手支持 Excel 和 CSV 的预览、撤销和另存。中文听写支持本机导入，安装包不含模型权重。
- 支持导入受限的单文件 SKILL.md，以及手动连接本机 MCP 工具。助手在调用模型、MCP、文件或窗口操作前显示确认。窗口排列和切换仅在 Windows 可用。
- Windows x64、Mac Apple Silicon / Intel、Linux x64 共用中英日韩界面。详见[使用说明](assistant/HUB.md)。

**English** · Open Assistant from the launcher. Review spreadsheets, import offline Mandarin dictation packs and connect local MCP tools or Skills. Existing translation and capture shortcuts remain available.

**日本語** · メニューからアシスタントを起動できます。表計算の確認、中国語音声入力パックの取り込み、ローカル MCP とスキルに対応。翻訳と画面切り取りの操作は従来通りです。

**한국어** · 메뉴에서 도우미를 열어 스프레드시트를 검토하고 오프라인 중국어 받아쓰기 팩을 가져오거나 로컬 MCP와 스킬을 사용할 수 있습니다. 기존 번역 및 화면 캡처 단축키는 그대로입니다.

## [0.15.0](https://github.com/JeffGuo7/Snapling/releases/tag/v0.15.0) · 独立插件与离线配音

- 在「插件商店」搜索 `tts`，安装[离线配音](https://plugins.snapling.net/?lang=zh-CN#id=studio.voiceover)。声音包单独下载或从文件夹导入。可逐句试听、改读音、重新生成改动的句子，并导出 WAV 音频和 SRT 字幕。
- Kokoro 支持中文和英文。ZipVoice 支持普通话声音克隆，模型采用 CC BY-NC 许可，仅限非商业用途。使用自己的声音或经本人授权的录音，提供 1–12 秒 WAV 和对应逐字稿。四语界面可用，当前声音包不支持日语或韩语合成。
- 独立组件按系统和处理器架构下载，安装时和启动前均验证组件签名。配音引擎与声音包不随主程序安装。移除插件时会保留本机声音资料和声音包，请先在插件内删除不再需要的资料。
- Windows 安装器在系统限制导致无法启动安装时给出单独提示。官网 EXE 仍未签名。升级前请先保存工作、结束局域网共享，在「关于轻划」中检查更新。
- **English** · Search for `tts` in the plugin store. Voiceover supports Mandarin and English narration and WAV/SRT export. ZipVoice is for noncommercial use only under CC BY-NC. Use only your own or authorized voices.
- **日本語** · ストアで `tts` を検索します。中国語（普通話）と英語のナレーションを WAV 音声と SRT 字幕で保存できます。ZipVoice は CC BY-NC により非営利目的に限定されます。ご自身または許可を得た声だけをお使いください。
- **한국어** · 스토어에서 `tts`를 검색하세요. 중국어 표준어와 영어 더빙을 WAV 음성과 SRT 자막으로 저장할 수 있습니다. ZipVoice는 CC BY-NC에 따라 비영리 목적으로만 사용할 수 있습니다. 본인 또는 허가받은 음성만 사용하세요.

## [0.14.0](https://github.com/JeffGuo7/Snapling/releases/tag/v0.14.0) · 本机工具与插件商店优化

- 插件商店支持跨语言多词搜索。Mac 和 Linux 先展示缓存，后台刷新目录。切换筛选和翻页时可继续用键盘操作。
- 新增可选的文件搜索、截图回看和剪贴板暂存。二维码插件可离线读取 PNG、JPEG 中的文字二维码。
- Windows 在「关于轻划」、Mac 和 Linux 在「设置」可复制本机诊断。只包含版本、系统架构、界面语言和字号、内核与配置文件状态，以及本次运行中最近一次插件库刷新结果。不会自动上传。
- Mac 和 Linux 优化输入法选词和宫格重绘。桌面视图启动超过 20 秒仍未就绪时，尝试打开基础菜单或对应的原生操作。

## [0.13.0](https://github.com/JeffGuo7/Snapling/releases/tag/v0.13.0) · 首次提供 Mac 与 Linux 预览版

- Windows x64 继续使用 EXE 安装包，支持从旧版升级。三端共享宫格排序、搜索、插件校验和本机文件工具。
- Mac 和 Linux 可在应用内安装、更新和管理插件，使用四语界面、截图翻译、本机 OCR、模型设置和局域网传文件。
- Mac M 系列选 arm64.dmg，Intel 选 amd64.dmg。取词与截图需要系统授权。Mac 预览版仅临时签名，未经 Apple 公证，系统可能阻止启动。
- Linux x64 提供 DEB 和 AppImage。推荐 Ubuntu 24.04 上使用 DEB，AppImage 也依赖系统 WebKitGTK、Python 和桌面工具。Wayland 需在系统中绑定快捷键。
- Windows 安装包未签名。下载后可用同名 .sha256 文件校验完整性。升级前请结束文件传输并保存工作。

[官网](https://snapling.net/zh/#start) · [插件库](https://plugins.snapling.net/?lang=zh-CN) · [平台要求和使用说明](https://github.com/JeffGuo7/Snapling/blob/v0.13.0/docs/跨平台架构.md)

### English

The first Mac and Linux previews bring the grid launcher, Plugin Store, OCR, screenshot translation and file tools to all three desktops. Choose arm64 for Apple Silicon or amd64 for Intel. These Mac builds are ad hoc signed and not notarized. macOS may block launch. Windows setup is unsigned. For Ubuntu 24.04 x64, prefer the DEB. AppImage still requires WebKitGTK 4.1 and Python 3. Assign shortcuts in system settings on Wayland.

### 日本語

Mac と Linux のプレビュー版を公開しました。Mac は M シリーズなら arm64、Intel なら amd64 を選びます。Apple 未公証のため起動が制限される場合があります。Linux は Ubuntu 24.04 x64 の DEB を推奨します。Windows 版は未署名です。

### 한국어

Mac 및 Linux 미리 보기 버전을 공개합니다. M 시리즈 Mac은 arm64, Intel Mac은 amd64를 선택하세요. Apple 공증을 받지 않아 실행이 제한될 수 있습니다. Ubuntu 24.04 x64에서는 DEB를 권장합니다. Windows 설치 파일은 서명되지 않았습니다.

## [0.12.0](https://github.com/JeffGuo7/Snapling/releases/tag/v0.12.0) · 2026-12-29

[Windows x64 安装包](https://github.com/JeffGuo7/Snapling/releases/download/v0.12.0/Snapling-Setup-x64.exe) · 25.8 MiB · [SHA-256](https://github.com/JeffGuo7/Snapling/releases/download/v0.12.0/Snapling-Setup-x64.exe.sha256)

### 宫格菜单与内置插件商店

- 按 Alt + Q 或在未划词时按中键打开宫格。拖动图标排列，滚轮翻页，右上角可切换列表。输入文字即可搜索，划词中键仍直接翻译。
- 打开「插件商店」浏览、安装、更新和管理插件。核对用途与权限后确认，安装完成即可打开。按 Ctrl + D 固定到首页，F5 刷新目录。
- 与[网页插件库](https://plugins.snapling.net/?lang=zh-CN)共用 25 款插件。搜索在本机完成，目录可离线浏览。安装前校验版本、大小、SHA-256 和清单，更新保留固定状态。

### Grid launcher and Plugin Store

Drag tiles to reorder them, switch to list view or type to search. Browse, install and update plugins inside Snapling. Check permissions before confirming and press Ctrl + D to pin a tool. The catalog is cached for offline browsing.

**日本語**　ホームのグリッドとリストを切り替えられます。ストアでプラグインを追加・更新し、すぐに開けます。Ctrl + D でホームに固定できます。

**한국어**　격자와 목록 보기를 전환할 수 있습니다. 앱 안에서 플러그인을 설치하거나 업데이트한 뒤 바로 실행하세요. Ctrl + D로 홈에 고정할 수 있습니다.

## [0.11.0](https://github.com/JeffGuo7/Snapling/releases/tag/v0.11.0) · 2026-12-28

[Windows x64 安装包](https://github.com/JeffGuo7/Snapling/releases/download/v0.11.0/Snapling-Setup-x64.exe) · 25.7 MiB · [SHA-256](https://github.com/JeffGuo7/Snapling/releases/download/v0.11.0/Snapling-Setup-x64.exe.sha256)

从[插件库](https://plugins.snapling.net/?lang=zh-CN)选择需要的工具。升级轻划后双击下载的插件确认导入。五个工具均免费、本机处理，不默认安装，不需要模型或 API 密钥。

- [PDF 工具箱](https://plugins.snapling.net/?lang=zh-CN#id=studio.pdf-tools) 支持合并、提取与重排页面，另存为新 PDF。不支持加密文档，不保留数字签名或交互表单。
- [图片批量处理](https://plugins.snapling.net/?lang=zh-CN#id=studio.batch-images) 可缩小 PNG、JPEG 并转换格式，在原目录生成副本。
- [批量重命名](https://plugins.snapling.net/?lang=zh-CN#id=studio.batch-rename) 支持模板、序号和预览。确认后直接修改文件名，在关闭窗口前可撤销最近一批。
- [二维码生成](https://plugins.snapling.net/?lang=zh-CN#id=studio.qr-code) 可实时预览、复制图片、保存 PNG。
- [文本差异对比](https://plugins.snapling.net/?lang=zh-CN#id=studio.text-diff) 提供多行输入、行号、增删统计和复制结果。

Five optional [local Windows plugins](https://plugins.snapling.net/?lang=en-US) add PDF page selection, image resizing and conversion, batch renaming with preview and one-step undo, QR generation and line comparison. Install only the tools you need. No API key required. Before downgrading to 0.10.x, export and remove plugins using the new capabilities.

## [0.10.0](https://github.com/JeffGuo7/Snapling/releases/tag/v0.10.0) · 2026-12-27

[Windows x64 安装包](https://github.com/JeffGuo7/Snapling/releases/download/v0.10.0/Snapling-Setup-x64.exe) · 25.1 MiB · [SHA-256](https://github.com/JeffGuo7/Snapling/releases/download/v0.10.0/Snapling-Setup-x64.exe.sha256)

- 新增免费插件[库存核对](https://plugins.snapling.net/?lang=zh-CN#id=shopdesk.inventory-check)。导入后搜索 `SKU`，拖入两张 XLSX、UTF-8 CSV 或 TSV 表，或直接粘贴。按货号核对数量、缺项和异常，按筛选结果导出到新的 Excel 文件。
- 新增 Windows 宿主能力 `inventory-check` 与 `inventory` 图标，更新四语说明及制作 Skill。清单只能打开由轻划控制的窗口。数据仅在本机处理。
- 从 0.9.2 或更早版本升级需要手动运行一次安装包。便携版继续从官网下载。安装程序未签名。
- The free [Inventory check](https://plugins.snapling.net/?lang=en-US#id=shopdesk.inventory-check) plugin compares two local tables by SKU. Review missing items, changes and duplicates, then export the filtered results to a new Excel workbook. Version 0.10.0 adds the Windows-only `inventory-check` host capability and the `inventory` icon.
- Upgrading from 0.9.2 or earlier requires a one-time manual install. The EXE is unsigned. Portable copies continue to use the website.
- Windows 安装版可在「关于轻划」手动检查更新。发现新版后会显示目标版本和大小，点击「更新并重启」即可下载、校验和安装。下载时可以取消，关闭窗口也会取消。请先关闭局域网传输窗口。
- The installed Windows app can check for updates from About Snapling. Review the version and size, then select Update and restart. Cancel or close the panel to stop a download. Close LAN transfer before updating.

## [0.9.2](https://github.com/JeffGuo7/Snapling/releases/tag/v0.9.2) · 2026-12-27

[Windows x64 安装包](https://github.com/JeffGuo7/Snapling/releases/download/v0.9.2/Snapling-Setup-x64.exe) · 24.9 MiB · [SHA-256](https://github.com/JeffGuo7/Snapling/releases/download/v0.9.2/Snapling-Setup-x64.exe.sha256)

- Windows 升级改为先校验新程序，再替换旧文件。文件被占用时自动重试，替换失败会停止安装，保留原有版本登记。
- 新增「关于轻划」。点工具搜索左上角的飞燕、搜索「关于」，或从托盘菜单打开。可查看版本、打开官网、插件库和 GitHub，也可给作者写信或复制邮箱。
- 官网和插件库链接跟随轻划的界面语言。按 Esc 关闭窗口可回到之前的搜索。Windows 版沿用原生绘制，无需额外运行时。
- macOS 与 Linux 实验版新增「关于轻划」菜单和 `--about` 命令。

### English

- Windows setup now verifies the new app, retries replacement of a busy executable and stops before updating the registered version if replacement fails.
- Open About Snapling from the tray, click the swift in the launcher or search for “about”. Check your version, visit the website, plugin library or GitHub, and email the author or copy the address.
- Links follow your display language. Press Esc to return to the previous search. The experimental macOS and Linux builds also offer `--about`.

### 日本語

- Windows 版の更新時に実行ファイルを検証します。使用中の場合は再試行し、置き換えられない場合は登録バージョンを変更せずに停止します。
- 「Snapling について」を追加しました。検索パネル左上のツバメをクリックするか、「Snapling について」と検索するか、トレイメニューから開けます。バージョンの確認、公式サイトやプラグイン一覧、GitHub への移動、メールの作成やアドレスのコピーができます。
- リンク先は表示言語に合わせて開きます。Esc で元の検索に戻れます。macOS と Linux の実験版では `--about` も使えます。

### 한국어

- Windows 설치 프로그램이 새 실행 파일을 확인하고 사용 중인 파일의 교체를 재시도합니다. 교체에 실패하면 등록된 버전을 변경하지 않고 중단합니다.
- 도구 검색창 왼쪽 위의 새 아이콘을 누르거나 “Snapling 정보”를 검색하세요. 트레이 메뉴에서도 열 수 있습니다. 버전을 확인하고 공식 사이트, 플러그인 목록, GitHub를 열거나 개발자에게 이메일을 보내고 주소를 복사할 수 있습니다.
- 화면 언어에 맞는 페이지가 열립니다. Esc를 누르면 이전 검색으로 돌아갑니다. macOS와 Linux 실험 버전에는 `--about` 명령도 추가했습니다.

## [0.9.1](https://github.com/JeffGuo7/Snapling/releases/tag/v0.9.1) · 2026-12-27

[Windows x64 安装包](https://github.com/JeffGuo7/Snapling/releases/download/v0.9.1/Snapling-Setup-x64.exe) · 24.9 MiB · [SHA-256](https://github.com/JeffGuo7/Snapling/releases/download/v0.9.1/Snapling-Setup-x64.exe.sha256)

- Windows 版安装器使用独立的用户工作目录。系统临时路径无效时仍能打开向导，不改写系统或用户的环境变量。
- 在关闭旧进程前检查安装位置是否可写，检查可用空间并核对内嵌安装文件。Windows 限制写入时提供四语提示。安装时逐文件解压，降低临时磁盘占用。
- 如果曾看到临时文件写入错误，请关闭旧向导，从[官网](https://snapling.net/zh/#start)重新下载到个人「下载」目录。设备策略限制安装时请联系管理员。已正常使用 0.9.0 的用户可以继续使用原版本。

### English

- Windows setup uses a private working folder if TEMP or TMP is unusable. It checks access, available space and the embedded package before installation. Per-file extraction reduces temporary storage.
- A restricted process now receives a localized explanation. Download the latest EXE from the [website](https://snapling.net/en/#start) to your personal Downloads folder. Contact your administrator if device policy blocks installation. Users already running 0.9.0 can keep it.

## [0.9.0](https://github.com/JeffGuo7/Snapling/releases/tag/v0.9.0) · 2026-12-27

[Windows x64 EXE](https://github.com/JeffGuo7/Snapling/releases/download/v0.9.0/Snapling-Setup-x64.exe) · 24.5 MiB · [SHA-256](https://github.com/JeffGuo7/Snapling/releases/download/v0.9.0/Snapling-Setup-x64.exe.sha256) · [插件库](https://plugins.snapling.net/?lang=zh-CN)

安装包尚未签名。更新前请保存接收的文件并退出轻划，随后运行安装程序即可升级。The installer is unsigned. Save received files, exit Snapling and run the installer to upgrade.

### 主要变化

- 按 Alt + Q 后按 F2，分别设置简体中文、英语、日语或韩语界面，翻译目标、本机识别语言和译文字号也可单独修改。支持跟随系统和自动互译。可在本机识别语言菜单中查看已安装的识别组件。[选择语言](docs/国际化.md)
- 长译文支持滚动阅读，原文和译文分别保留阅读位置。Ctrl + 滚轮调整字号，点字号恢复默认。正常截图始终在本机处理。
- 插件页增加分类、分页、名称与说明搜索。用 F1 看详情、Ctrl + D 固定、Ctrl + I 批量导入、Ctrl + S 单独导出。确认前查看数据用途。整批检查通过后再写入。[插件指南](docs/轻划插件.md)
- [插件库](https://plugins.snapling.net/?lang=zh-CN)提供四语介绍和文件校验。安装局域网传文件后搜索 `lan`。点开始共享才开放访问。活跃会话在最小化时继续工作，空闲小窗最小化时释放辅助进程。仅用于可信网络，结束前请保存收到的文件。
- 翻译统一使用内置 Pi 与自行配置的在线服务。原离线模型不再加载。截图、提取文字和本地文本工具无需模型。视觉翻译每次发送选区前都要确认。
- macOS、Linux 实验版增加 `--languages` 和四语搜索。平台差异见[功能表](docs/跨平台架构.md)。

### 升级和回退

退出前先保存传输文件。备份安装目录里的 `plugins.json`、`note.txt`、`shortcuts.json` 和 `provider.json`（如有），妥善保管，不要上传。回退到 0.8.0 时恢复升级前的插件清单。旧版不支持多语言字段、新图标和局域网传输。可从[兼容目录](https://github.com/JeffGuo7/Snapling-Plugins/tree/main/legacy)重新导入文本插件。

### English

- Open the launcher with Alt + Q and press F2. Pick a UI language, translation target, OCR language and reading size independently. Simplified Chinese, US English, Japanese and Korean are available. Check installed language data from the Local OCR language menu. Ctrl + wheel resizes text. Click the size to reset it.
- Search, filter and page through plugins. Press F1 for details, Ctrl + D to pin, Ctrl + I to import a batch and Ctrl + S to export one plugin. Browse the [catalog](https://plugins.snapling.net/?lang=en-US) for localized manifests and the optional LAN tool. Save received files before ending a session. Use it only on trusted networks.
- Translation now uses the bundled Pi runtime and a configured online provider. Offline translation models no longer load. Capture, local OCR and local text tools need no model. Sending an image for translation requires confirmation every time.
- Experimental macOS and Linux builds add `--languages` and localized search. See the [build guide](CONTRIBUTING.md#english).
- Keep a private copy of your existing configuration, notes and `plugins.json`. Restore the original catalog if you return to 0.8.0. That version accepts the [legacy text plugins](https://github.com/JeffGuo7/Snapling-Plugins/tree/main/legacy) and cannot load new localized manifests or LAN transfer.

## [0.8.0](https://github.com/JeffGuo7/Snapling/releases/tag/v0.8.0)

加入插件机制、五个内置工具和插件制作 Skill。

Introduced plugin manifests, five built-in tools and a skill for creating plugins.
