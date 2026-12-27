# 参与轻划开发 · Contributing to Snapling

[简体中文](#简体中文) · [English](#english)

## 简体中文

### 准备环境

使用 Rust stable（含 rustfmt 和 Clippy）、Node.js 24 和 npm。Windows x64 需要 MSVC 工具链、Visual Studio C++ Build Tools、Windows SDK 和 PowerShell 7。macOS 需要 Xcode 命令行工具。Linux 和 macOS 的桌面依赖见[跨平台说明](docs/跨平台架构.md)。

### 日常验证

在仓库根目录执行下方命令。无需 API 密钥或安装程序。文档检查需要 Python 3.11 或更高版本，macOS 和 Linux 可将 `python` 替换为 `python3`。

```sh
python .github/check-repository.py
cargo fmt --all --check
cargo clippy --locked --release --all-targets -- -D warnings
cargo build --release --locked
cargo test --locked --release
npm --prefix kernel ci --ignore-scripts
npm --prefix kernel test
```

推送到 `main`、提交 PR 或手动运行时，[CI](.github/workflows/platform-check.yml) 检查四语首页、开发指南、本地链接、安装程序文案、下载入口和版本号，在三个系统原生编译并测试。Windows 还会在临时键中验证自启设置、构建并离线测试 Pi 模块，macOS 和 Linux 会运行命令行搜索。常规 CI 不打包。手动触发的候选版检查只在临时环境构建安装包，不会自动发布。桌面权限、实际模型和 OCR 语言包相关测试需要额外环境。

### 从源码运行

Windows 可以把 Pi 模块放到测试程序旁边。运行前请退出已安装的轻划，避免重复注册快捷键。

```powershell
npm --prefix kernel run build
New-Item -ItemType Directory -Force target\release\kernel | Out-Null
Copy-Item target\pi\* target\release\kernel
.\target\release\snapling.exe
```

### 可复现的专项测试

- 安装内核依赖并执行 `npm --prefix kernel run build` 后，运行 `node kernel/check-bundle.cjs`。它通过真实的管道协议和随程序交付的运行时，模拟 DeepSeek 与 OpenCode Go 的文本和逐行译图请求，覆盖四种目标语言。测试只使用合成密钥和固定应答。
- `cargo run --locked --release --example check_plugins -- skills/snapling-plugin/assets/slug.snapling` 用真实宿主检查导入、导出和多语言搜索。可以接收多个文件。它不会读写本机插件列表。
- Windows 上可安装 Python 3.11+、pywin32 和 Pillow，执行 `python -X utf8 scripts/windows-smoke.py`。在私有桌面内使用示例数据验证四语面板、识别语言检查、翻页、拖入多文件与整批取消、切换后保留结果、模型与快捷键设置、局域网小窗、关闭。截图保存至 `target/ui-smoke/`。此测试不适合无图形桌面的机器。
- 可选局域网闭环测试另需 psutil、numpy、opencv-python、playwright 及 Chromium。运行 `python -m playwright install chromium`，将环境变量 `SNAPLING_TEST_LAN` 设为 `1` 后执行相同脚本。它仅监听回环地址，识别演示二维码、核对双向文件、检查最小化、取消退出、清理和断连。不能替代在真实路由器和手机上的跨设备测试。
- 四语名称、OCR、环境变量和新增文案说明见[国际化](docs/国际化.md)。截图和演示中不要放真实桌面、密钥、分享链接或聊天记录。

### 修改与提交

- 改动产品介绍时，按[官网构建与预览](website/README.md)和[短片制作](film/README.md)同步四语说明。演示请使用示例文本和窗口，注明演示版本。如有未发布功能，请明确标注。

- 可组合的本地文字处理或在线模型指令优先用[插件协议和制作 Skill](docs/轻划插件.md)。内置插件见 [Catalog](src/plugins.rs)。
- 新工具在[注册表](src/tools.rs)中声明，再接入各平台的执行入口。请先看[入口、任务取消和扩展测试](docs/utools/06-重构与工具接入.md)。新增服务商和图标请读[模型接入](docs/模型接入.md)。修改图标源文件后运行 `./assets/package-icon.ps1`。
- 更新 Pi 或 Node.js 时同步更新 [许可原文](kernel/licenses)、[校验值](kernel/build.mjs)和[第三方说明](portable/来源与许可.txt)。保留原文件的换行和编码。
- 修改用户可见的行为时，同步更新 [中文](README.md)、[英文](README.en.md)、[日文](README.ja.md) 和 [韩文](README.ko.md) 说明。请说明复现步骤、系统、缩放和验证结果，移除密钥、个人截图和配置。

<details>
<summary>Windows 安装包和截图测试</summary>

使用 PowerShell 7、Windows SDK 和 NSIS 3 Unicode 运行 `./installer/build.ps1`。可用 `-MakeNSIS` 指定 makensis.exe。请发布 `dist/` 里的 `Snapling-Setup-x64.exe` 和同名 SHA-256 文件。`target/setup/` 内的 NSIS 文件仅供构建使用，单独运行会跳过临时目录和权限检查。

设置 `SNAPLING_TEST_XLSX=1` 并安装 openpyxl、XlsxWriter，可让 `scripts/windows-smoke.py` 在独立桌面额外核验工作簿导入和导出。发布后等官网版本清单同步，再在标签上运行检查更新测试。首次升级使用仅修改 Cargo 版本号的测试构建，点击真实按钮完成下载、安装、重启及设置保留检查。

在 `release/v<版本号>` 分支手动运行 CI，发布后再对同名的 `v<版本号>` 标签运行一次。分支从源码构建，标签下载并核验发布的 EXE。临时 Windows 环境会模拟 TEMP 和 TMP 不可用，检查全新安装、从运行中的 0.8.0、0.9.0、0.9.1 和 0.9.2 升级、笔记保留、目录清理和已安装的 Pi 模块。请在本机用 `cargo test --locked --release --example snapling-setup` 单独测试安装器逻辑。

在有 Windows 中英文 OCR 的机器上运行 `cargo test --release --locked --bin snapling screenshot -- --ignored --test-threads=1`。使用固定中英文本校验识别和排版，不会调用实际服务商。运行 `cargo test --release --locked render_bench -- --ignored --nocapture --test-threads=1` 测面板与模拟 4K 框选绘制。

</details>

## English

### Set up and test

Install stable Rust with rustfmt and Clippy, Node.js 24, npm and Python 3.11+ for documentation checks. On Windows x64, use the MSVC toolchain, Visual Studio C++ Build Tools, Windows SDK and PowerShell 7. Run these from the repository root. No API keys are required.

```sh
python3 .github/check-repository.py
cargo fmt --all --check
cargo clippy --locked --release --all-targets -- -D warnings
cargo build --release --locked
cargo test --locked --release
npm --prefix kernel ci --ignore-scripts
npm --prefix kernel test
```

On Windows, use `python` in place of `python3`. To run locally, close the installed app first and use the [PowerShell commands above](#从源码运行) to build the Pi module beside the executable.

[CI](.github/workflows/platform-check.yml) runs on pushes to `main`, pull requests and manual dispatch. It checks all four READMEs, developer guides, installer strings and version stamps, builds and tests on Windows, Linux and Intel macOS, cross-builds for Apple Silicon, bundles the Windows kernel, and exercises the macOS and Linux CLI. It does not publish releases. Interactive desktop access, installed OCR languages and real models require separate testing.

For Windows desktop checks, build the kernel first. Run `node kernel/check-bundle.cjs` for eight offline pipe tests. Run `python -X utf8 scripts/windows-smoke.py` with Python 3.11+, pywin32 and Pillow to exercise a private desktop with synthetic data, including local OCR discovery and multi-file plugin import, cancellation and duplicate detection. For the optional loopback LAN test, install psutil, numpy, opencv-python, playwright and Chromium, then set `SNAPLING_TEST_LAN=1`. Test data stays under `target/`. Do not publish real session links or personal screenshots.

Validate one or more plugins in memory with `cargo run --locked --release --example check_plugins -- path/to/plugin.snapling`. This uses the host parser and checks export and localized search. It does not modify an installed catalog.

### Experimental macOS and Linux builds

macOS requires Xcode Command Line Tools and screen recording permission for capture. Linux uses Zenity, gnome-screenshot, libsecret-tools with an active keyring, and Tesseract with `eng` and `chi_sim` data. Search and local OCR do not require Pi. After the Rust build, try the CLI.

```sh
target/release/snapling --help
printf 'jt' | target/release/snapling --search
target/release/snapling --ocr < sample.png
```

For online translation, use a standalone Node.js 24.24.0 executable on the target platform to match the bundled license. Complete the npm installation above, then run the following commands.

```sh
npm --prefix kernel run build
mkdir -p target/release/kernel
cp -R target/pi/. target/release/kernel/
target/release/snapling --settings
target/release/snapling --prompt
target/release/snapling --capture
```

### Submitting changes

- To update the product tour, see the [static site](website/README.md) and [demo project](film/README.md). Use sample content, note the version shown and label any unreleased features in every language.

- For a local text pipeline or an online instruction, see the [plugin skill](skills/snapling-plugin/SKILL.md). System plugins are registered in [Catalog](src/plugins.rs).
- Register new tools in [src/tools.rs](src/tools.rs) and implement each platform action. See the [extension guide (Chinese)](docs/utools/06-重构与工具接入.md) for lifecycle and testing details. Update [provider metadata](kernel/providers.json) and the [icon map](assets/brands.txt) together. Use `./assets/package-icon.ps1` to regenerate icons.
- When updating Pi or Node.js, refresh the [upstream license texts](kernel/licenses), [checksums](kernel/build.mjs) and [third-party notices](portable/来源与许可.txt). Preserve the exact upstream bytes.
- Keep the [Chinese](README.md), [English](README.en.md), [Japanese](README.ja.md) and [Korean](README.ko.md) guides in sync. Describe the issue, expected behavior, platform, display scaling and test results. Remove credentials, personal screenshots and local configuration.

<details>
<summary>Windows installer and screenshot checks</summary>

Use PowerShell 7, the Windows SDK and NSIS 3 Unicode to run `./installer/build.ps1`. Use `-MakeNSIS` for a custom makensis.exe path. Publish `Snapling-Setup-x64.exe` and its SHA-256 file from `dist/`. The intermediate NSIS executable in `target/setup/` skips the checks for permissions and temporary storage.

On a public release tag, wait for the updated site manifest before running the About panel test. The first updater transition uses a throwaway build reporting the previous version. The test clicks the real update button, verifies the restart and checks that preferences survive. Use `SNAPLING_TEST_XLSX=1` with openpyxl and XlsxWriter to enable the workbook interoperability test in `scripts/windows-smoke.py`.

Dispatch CI on `release/v<version>` to build from source. After uploading the release, dispatch it on `v<version>` to check the exact published EXE. Disposable Windows runners test unusable TEMP and TMP paths, clean installation, upgrades from running copies of 0.8.0 and 0.9.0, note preservation, workspace cleanup and the installed Pi runtime. Use `cargo test --locked --release --example snapling-setup` to test the launcher locally without installing the app.

### Windows update checks

The About panel reads [release.json](https://snapling.net/release.json) only on request. Publish a stable numeric version (three components), its Windows x64 EXE (at most 128 MiB) and the exact `.exe.sha256` sidecar to the matching GitHub tag before deploying the website metadata. Keep both assets immutable. The client constructs the versioned GitHub URLs, requires agreement with the site and verifies the file before running it. These checks do not authenticate the publisher independently of the release infrastructure.

Run `cargo test --release --locked --bin snapling live_update_no_install -- --ignored --nocapture` for an opt-in public download, integrity and staging check without installation. On disposable release runners the 0.9.2 baseline exercises the `/UPDATE` handoff, including relaunch and cleanup. `/S` remains unattended with no relaunch. For a manual check, install a client containing this feature, publish a newer release, open **About Snapling → Check for updates** and confirm **Update and restart**. Verify the new version and existing preferences.

With Windows OCR installed for English and Chinese, run `cargo test --release --locked --bin snapling screenshot -- --ignored --test-threads=1`. These checks use fixed text for rendering and never invoke an online provider.

</details>
