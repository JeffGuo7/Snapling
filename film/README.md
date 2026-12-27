# 轻划使用短片 · Snapling in 22 seconds

[简体中文](https://snapling.net/zh/#film) · [English](https://snapling.net/en/#film) · [日本語](https://snapling.net/ja/#film) · [한국어](https://snapling.net/ko/#film)

这支 22 秒短片演示 0.9.0 源码版。示例采用预先准备的文字、票面和窗口截图，动作和节奏经过编排。实际翻译速度与服务商和网络有关。公开安装包的版本见[发布记录](https://github.com/JeffGuo7/Snapling/releases)。

| 时间 | 操作 | 素材 |
| --- | --- | --- |
| 00:00 | 划选文字并按鼠标中键 | 四语译文浮窗，来自 [previews](../previews/) |
| 00:06 | 按 Ctrl + Alt + S 框选车票，按 T 原位翻译 | 与官网共用的[示例车票](../website/content/tickets.json) |
| 00:13 | 按 Alt + Q 打开插件，选已导入的局域网传文件 | 轻划窗口和文档示例地址。演示未启动共享 |
| 00:18 | 飞燕收拢，显示项目地址 | 来自项目的[飞燕图标](../assets/swift.svg) |

## 本地制作

需要 Node.js 24、npm 和支持 `libx264`、`libwebp_anim` 的 FFmpeg。发布文件在 Windows 上使用 Segoe UI、Microsoft YaHei、Yu Gothic UI、Malgun Gothic 和 Georgia 渲染。其他系统渲染前请检查中文、日文和韩文字形。首次运行 Remotion 可能需要下载渲染浏览器。

在本目录运行以下命令。

```sh
npm ci
npm run check
npm run studio
```

退出预览后，运行 `npm run export -- zh` 单独制作中文，或 `npm run export` 制作四种语言。代码从 [src/Film.tsx](src/Film.tsx) 编排镜头，文案在 [src/copy.ts](src/copy.ts)。节目长度为 660 帧，每秒 30 帧。`out/` 和 `public/` 只用于本地制作。`npm run export -- --reuse zh` 可用已有的中文母版重新编码。

- 官网提供 `../website/media/<lang>.mp4`（1920 × 1080，保留母版音轨）和 `<lang>-lite.mp4`（960 × 540，AAC 96 kb/s）。两版都使用 H.264 和 AAC，支持边下载边播放，在 0、6 和 13 秒各有关键帧。改动章节时，同步更新 `export.mjs` 和官网的构建、测试脚本。
- README 使用 `../previews/film-<lang>.webp`，864 × 486。启用减弱动效时，支持媒体条件的阅读器可显示 `poster-<lang>.webp`。
- 新增或替换素材时，更新对应的来源记录，检查四种语言的字形、光标、声音和章节时间。按[官网说明](../website/README.md)复测。不要提交私人桌面、真实地址、密钥、会话数据或音频制作状态文件。

## 素材来源

原生界面由本项目使用示例内容生成。网站和短片共用 [ImageGen 原创山湖插画](../website/assets/railway.webp.json)，配乐 `media/flight.m4a` 由 Sound 为本片生成，无人声。制作工程依赖 [Remotion](https://www.remotion.dev/license)，使用制作工具时请查阅其许可。轻划客户端和静态网站均无需安装这些制作依赖。

## English

The 22-second edited demo shows the 0.9.0 source build with staged examples and native captures. Run `npm ci`, `npm run check` and `npm run studio` here with Node 24. Use `npm run export -- en` for English or omit the language flag for all four editions. FFmpeg needs libx264 and animated WebP support. Keep the forced keyframes in sync with the website chapter buttons. Review font coverage, audio, timing and all four READMEs before publishing. The movie project is separate from the desktop app and the static website.
