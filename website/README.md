# 轻划官网 · Snapling website

[简体中文](https://snapling.net/zh/) · [English](https://snapling.net/en/) · [日本語](https://snapling.net/ja/) · [한국어](https://snapling.net/ko/)

官网提供可交互的划词示例、票面翻译、插件检索和[四语操作短片](../film/README.md)。浏览器只使用仓库内的例句与资源。搜索在浏览器内完成。点选工具后可进入[插件库](https://plugins.snapling.net/)的对应详情。找不到结果时，主动点击「去插件库搜索」才会把搜索词放到目标网址的片段中。片段不会随 HTTP 请求发送，但会出现在浏览器历史记录或手动复制的网址里。页面不读取剪贴板。用户点击复制时，才会写入示例译文、下载页链接、安装包校验值或作者邮箱。

[联系作者](https://snapling.net/zh/#contact)区分私下邮件与公开反馈。邮箱由 [build.py](build.py) 中的 `CONTACT` 统一生成，直接显示并通过 `mailto:` 打开邮件应用。浏览器拒绝复制权限时，页面会选中邮箱供手动复制。插件库保留当前语言并链接到同一段落。公开反馈由对应仓库的 GitHub Issues 接收。

根页面内嵌 [语言选择脚本](locale.js)，构建时按实际内容生成 CSP 哈希。首页、车票和邮票共用当前屏宽对应的 WebP，820 像素及以下使用小图。更新插画时请从 [原图](assets/railway.webp) 导出两种尺寸，分别控制在 45 KB 和 115 KB 以内。构建检查会核对体积，浏览器测试会检查首屏只使用对应尺寸。

```sh
ffmpeg -i website/assets/railway.webp -vf scale=1152:-2:flags=lanczos -c:v libwebp -quality 69 -compression_level 6 -frames:v 1 website/assets/railway-small.webp
ffmpeg -i website/assets/railway.webp -c:v libwebp -quality 74 -compression_level 6 -frames:v 1 website/assets/railway-wide.webp
```

## 运行与测试

在仓库根目录使用 Python 3.11 或更新版本。构建只用标准库。预览服务器仅监听本机，支持短片章节跳转所需的分段读取。

```sh
python -I website/build.py
python -I website/check.py
python -I website/preview.py
```

打开 [本地预览](http://127.0.0.1:8740/)。根地址按浏览器语言选择页面，`/zh/`、`/en/`、`/ja/`、`/ko/` 各有独立入口。在语言路径后加 `#film` 可直接打开播放器。

可选的浏览器测试使用本机 Chrome 或 Edge。测试会在隔离的页面里模拟剪贴板写入。

```sh
python -m pip install playwright==1.65.3
python -I website/browser_test.py --channel chrome
python -I website/browser_test.py --channel msedge --live
```

不带 `--live` 时会自动开关本地预览服务。测试覆盖屏幕宽度、键盘与中键、例句显示和翻译方向、截图对比滑块、语言切换、复制和手动选择、插件检索、视频加载、章节跳转和加载失败后的重试。播放器在小屏、浏览器省流量模式或首屏插画下载较慢时优先用 540p，可在播放时切回 1080p。画质选择只在当前页面生效。加载等待超过 8 秒时，播放器会提供手动重试入口并保留当前下载。关闭播放器会释放视频。下载链接始终指向 1080p 文件。部署前请确认视频不会在普通访问时预载。

## 更新与部署

- [页面模板](index.html)与 [站内交互](site.js)共用四套 [文案](content/)。车票内容与短片共享。推荐插件的名称、别名、图标和标识来自 [Snapling-Plugins](https://github.com/JeffGuo7/Snapling-Plugins)，链接以语言和插件 ID 定位。
- 发布客户端时，更新 [release.json](release.json) 中的版本、字节数和 SHA-256，再同步四语更新说明和 README。运行 `python -I website/build.py` 和 `python -I website/check.py --installer dist/Snapling-Setup-x64.exe`，同时检查本次 EXE、同目录的 .sha256 文件及网站内容。应先发布 GitHub Release，确认下载可用后再部署网站。[线上版本信息](https://snapling.net/release.json)与下载按钮共用同一份数据。
- [Website 工作流](../.github/workflows/website.yml)会验证构建和浏览器操作。合并到 main 后，只有 `target/website/` 里的公开文件会发布到 GitHub Pages。请勿将仓库根目录用作发布目录。
- 更新短片只需提交各语言的成片、封面、动图及相关源文件。网站构建与客户端安装均无需运行影片制作工具。

## 资源

飞燕和翻译图标来自 [assets](../assets/)，推荐插件图标沿用同一作者的 [MIT 插件库](https://github.com/JeffGuo7/Snapling-Plugins/tree/main/site/icons)。山湖插画为本项目生成，来源见 [railway.webp.json](assets/railway.webp.json)。Manrope 及 Noto Sans SC、JP、KR 通过 [Google Fonts](https://fonts.google.com/) 获取字形子集，字体与 SIL OFL 文本保存在 [assets](assets/)。更新标题时请复查新字是否需要扩充子集。

## English

Run `python -I website/build.py` and `python -I website/check.py` from the repository root. Preview the built files with `python -I website/preview.py`. The optional Playwright test uses Chrome or Edge and can recheck the public Pages deployment with `--live`. Only the reviewed static output goes online. Installer URLs and checksums are versioned together. The demos use local examples and require no model, account or API key.
