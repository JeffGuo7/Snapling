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

推送到 `main`、提交 PR 或手动运行时，[CI](.github/workflows/platform-check.yml) 检查双语首页的本地链接、下载入口和版本号，在三个系统原生编译并测试。Windows 还会构建 Pi 模块，macOS 和 Linux 会运行命令行搜索。CI 不会生成或发布安装程序。桌面权限、实际模型和 OCR 语言包相关测试需要额外环境。

### 从源码运行

Windows 可以把 Pi 模块放到测试程序旁边。运行前请退出已安装的轻划，避免重复注册快捷键。

```powershell
npm --prefix kernel run build
New-Item -ItemType Directory -Force target\release\kernel | Out-Null
Copy-Item target\pi\* target\release\kernel
.\target\release\snapling.exe
```

### 修改与提交

- 可组合的本地文字处理或在线模型指令优先用[插件协议和制作 Skill](docs/轻划插件.md)。内置插件见 [Catalog](src/plugins.rs)。
- 新工具在[注册表](src/tools.rs)中声明，再接入各平台的执行入口。请先看[入口、任务取消和扩展测试](docs/utools/06-重构与工具接入.md)。新增服务商和图标请读[模型接入](docs/模型接入.md)。修改图标源文件后运行 `./assets/package-icon.ps1`。
- 更新 Pi 或 Node.js 时同步更新 [许可原文](kernel/licenses)、[校验值](kernel/build.mjs)和[第三方说明](portable/来源与许可.txt)。保留原文件的换行和编码。
- 修改用户可见的行为时，同步更新 [中文](README.md) 和 [英文](README.en.md) 说明。请说明复现步骤、系统、缩放和验证结果，移除密钥、个人截图和配置。

<details>
<summary>Windows 安装包和截图测试</summary>

在安装了 NSIS 3 Unicode 的环境中运行 `./installer/build.ps1`。可用 `-MakeNSIS` 指定 makensis.exe。主程序、Pi 和局域网传输模块随同一个安装包装入 `dist/`。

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

[CI](.github/workflows/platform-check.yml) runs on pushes to `main`, pull requests and manual dispatch. It checks both READMEs and version stamps, builds and tests on three platforms, bundles the Windows kernel, and exercises the macOS and Linux CLI. It does not publish releases. Interactive desktop access, installed OCR languages and real models require separate testing.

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

- For a local text pipeline or an online instruction, see the [plugin skill](skills/snapling-plugin/SKILL.md). System plugins are registered in [Catalog](src/plugins.rs).
- Register new tools in [src/tools.rs](src/tools.rs) and implement each platform action. See the [extension guide (Chinese)](docs/utools/06-重构与工具接入.md) for lifecycle and testing details. Update [provider metadata](kernel/providers.json) and the [icon map](assets/brands.txt) together. Use `./assets/package-icon.ps1` to regenerate icons.
- When updating Pi or Node.js, refresh the [upstream license texts](kernel/licenses), [checksums](kernel/build.mjs) and [third-party notices](portable/来源与许可.txt). Preserve the exact upstream bytes.
- Keep the [Chinese](README.md) and [English](README.en.md) guides in sync. Describe the issue, expected behavior, platform, display scaling and test results. Remove credentials, personal screenshots and local configuration.

<details>
<summary>Windows installer and screenshot checks</summary>

Run `./installer/build.ps1` with NSIS 3 Unicode. Use `-MakeNSIS` for a custom makensis.exe path. The installer in `dist/` contains Snapling, Pi and the local transfer helper.

With Windows OCR installed for English and Chinese, run `cargo test --release --locked --bin snapling screenshot -- --ignored --test-threads=1`. These checks use fixed text for rendering and never invoke an online provider.

</details>
