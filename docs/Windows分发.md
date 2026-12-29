# Windows 分发与签名

轻划使用同一份桌面源码。进程启动时通过 Windows 包标识选择更新与存储方式。当前支持的打包目标为 Microsoft Store，未来如果提供商店外 MSIX，需要单独设计更新来源。

| 项目 | 官网与 GitHub | Microsoft Store |
| --- | --- | --- |
| 下载 | 保留现有 Snapling-Setup-x64.exe 文件名，与旧版更新器兼容 | 通过认证并公开后链接商店产品页，官网可选商店 Web 安装程序 |
| 签名 | 发布者自行安排受信任的代码签名。改为 MSI 仍要另行签名 | 微软免费重签商店分发的 MSIX。不会颁发可签其他文件的私钥 |
| 更新 | 应用内检查版本与下载校验 | 由系统商店管理，关于页打开商店更新列表 |
| 设置 | 程序目录，沿用现有布局 | ApplicationData.LocalFolder，内核仍从安装目录加载 |
| Windows 凭据 | Snapling 命名空间 | SnaplingStore 命名空间。切换版本需重新配置，撤回授权与清除密钥分开 |
| 登录启动 | 当前用户 Run 项 | 清单中默认关闭的 SnaplingStartup 任务，尊重用户与系统策略 |
| 插件导入 | --install-plugin 参数 | .snapling 文件关联，复用导入预览和确认 |

商店包内核与快捷键属于同一个应用。切换版本前请从托盘退出正在运行的版本。避免让两个版本同时开机启动。

## 安装前的完整性检查

[官网安装帮助](https://snapling.net/zh/#install-help)

Windows 给文件和进程分配完整性级别。项目目录的低完整性标签可以被新写入的 EXE 继承。即使 SHA-256 相同，工作区里的副本和浏览器下载的副本也可能以不同的权限启动。参阅 [Microsoft 的强制完整性控制说明](https://learn.microsoft.com/en-us/windows/win32/secauthz/mandatory-integrity-control)。

在 Windows 上，发布清单校验会只读检查安装文件的标签。校验和正常只表示文件内容一致。安装测试还需要在实际启动位置运行以下检查，并在返回非零时停止本地安装。

```powershell
python -I scripts/check-setup-integrity.py dist/v0.14.0/Snapling-Setup-x64.exe
```

- 遇到 SL-LOW-INTEGRITY 时，已有安装的用户可在「关于轻划」中检查更新。首次安装请从 [官网](https://snapling.net/zh/) 重新下载至个人「下载」目录，从资源管理器打开。仅重命名或在同一卷内移动旧文件可能保留原标签。受管理设备请遵循组织策略。
- 预检仅判断文件标签。启动器还会检查实际进程令牌。完整性低于中等时，在创建安装暂存目录、关闭应用或修改文件之前停止。新代码使用应用自定义退出码 0x20000005（536870917）。已发布的 0.14.0 仍返回 5，文件占用、写入失败等情况也可能返回 5。
- 发布者警告与完整性检查分开处理。不要通过关闭防护、更改目录安全标签或强制提升权限解决。若仍失败，记录版本、是否从浏览器下载、错误提示及发生步骤，无需提供个人路径或密钥。

## 回归测试

执行 cargo test --locked --release。准备好项目的测试内核后，在 Windows 上分别运行以下命令。界面测试仅在独立桌面和临时目录中使用模拟数据。

```powershell
$env:SNAPLING_QA_STORE = '0'
python -I -X utf8 scripts/windows-smoke.py
$env:SNAPLING_QA_STORE = '1'
python -I -X utf8 scripts/windows-smoke.py
Remove-Item Env:SNAPLING_QA_STORE
```

第二轮在测试程序内模拟包数据目录，验证商店更新入口、禁用官网更新器、授权拒绝、服务商切换隔离与撤回。正式程序没有环境变量切换分发渠道的入口。模拟测试无法证明真实包已安装或获得认证。

## 送审前

- 在干净的 Windows 测试机上验证包标识、安装升级、登录启动、文件关联、卸载、商店更新、热键、网络与凭据隔离。运行 Windows App Certification Kit。
- 核实个人账号使用自带密钥的政策适用性，核对隐私政策、AI 内容处理与反馈流程，按实际行为提供审核资料。
- 商店公开后再启用网站与 GitHub 中的商店入口。商店外发布单独签名。签名与时间戳完成后再计算发布文件的大小和 SHA-256。

参考[官方签名说明](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)、[分发要求](https://learn.microsoft.com/en-us/windows/apps/publish/get-started)和[微软商店 Web 安装程序](https://learn.microsoft.com/en-us/windows/apps/distribute-through-store/how-to-use-store-web-installer-for-distribution)。

## 构建与隔离验证

需要 Windows x64、PowerShell 7、Windows SDK、Rust、Node.js、npm 和 Python 3。测试身份只用于校验布局。正式产品标识文件放在仓库外，字段见 [示例](../installer/store/identity.example.json)。安装包使用独立的四段递增版本，最后一段为零。包构建不会更改官网版本号。

```powershell
npm --prefix kernel ci --ignore-scripts --no-audit --no-fund
./installer/store/build.ps1 -Out target/test.msix
```

脚本拒绝覆盖已有文件，使用清单中的载荷重新封装、解包、比对哈希，在解包目录测试模拟模型请求。若要准备提交，请传入 -Identity 指向正式标识并选择新的 -Out 文件名。生成的 MSIX 未签名，仅供提交前检查。报告文件只在本地留存。

[MSIX verification](../.github/workflows/msix.yml) 在一次性 Windows 主机上用虚拟身份生成两个包，为临时测试证书设置短期有效期，测试安装、启动、升级、卸载并清理证书。已安装的应用通过 --check-msix 检查包身份、应用数据目录和实际内核管道。该检查不会读取用户密钥或访问外部模型。Windows Server 上的认证工具仅用于提前发现问题。Windows 客户端与商店认证结果需要单独核实。

## 认证工具结果

CI 检查 WACK 的 XML 和退出码。完整报告必须包含测试结果，整体失败、部分运行、未知单项失败或高分屏声明异常都应复核。原生清单声明 PerMonitorV2，并保留 Windows Common Controls 依赖。

微软将桌面桥的 [Blocked executables](https://learn.microsoft.com/en-us/windows/uwp/debug-test-perf/windows-desktop-bridge-app-tests) 列为可选的 Windows S 模式兼容性检查。只有 XML 明确标记为可选且命中这一名称时，CI 才会记录警告并继续。每次都应检查具体文件和调用目标。

- 内置 Node 运行时处理翻译请求与可选的局域网传输。模型输入通过管道发送。插件只描述宿主支持的操作。
- 轻划通过系统接口打开网站、商店、邮件和语言设置。商店版禁用官网更新器。
- 可选的 Tesseract 需要系统另行安装，在受限环境可能不可用。尚未验证 S 模式兼容性。

在 Windows Server 上，若 WACK 的 DPI 检查明确报告无法处理二进制文件且结果为 WARNING，CI 还要求两个版本都通过已安装程序的清单检查和实际窗口的 PerMonitorV2 检查。仅在这些条件都满足时才将该服务器诊断作为可见警告保留。必检项的 FAIL 始终阻止检查通过。发布前需在客户端复测。
