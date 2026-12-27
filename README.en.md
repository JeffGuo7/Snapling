<p align="center"><img src="assets/swift.png" width="80" alt="Snapling"></p>
<h1 align="center">Snapling · 轻划</h1>
<p align="center"><a href="README.md">简体中文</a> · <strong>English</strong> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a></p>
<p align="center">Middle-click selected text to translate it. Capture a region and press T to read the translation in place.</p>
<p align="center">
  <a href="https://github.com/JeffGuo7/Snapling/actions/workflows/platform-check.yml"><img src="https://github.com/JeffGuo7/Snapling/actions/workflows/platform-check.yml/badge.svg?branch=main" alt="CI status"></a>
  <a href="https://github.com/JeffGuo7/Snapling/releases/latest"><img src="https://img.shields.io/github/v/release/JeffGuo7/Snapling?label=Windows%20x64&amp;color=087c71" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-42546A" alt="MIT License"></a>
</p>
<p align="center">
  <strong><a href="https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Setup-x64.exe">Download for Windows x64</a></strong>
  · <a href="https://github.com/JeffGuo7/Snapling/releases">Releases</a> · <a href="https://jeffguo7.github.io/Snapling-Plugins/?lang=en-US">Plugins</a>
</p>

<p align="center">
  <a href="https://jeffguo7.github.io/Snapling/en/#film">
    <picture>
      <source media="(prefers-reduced-motion: reduce)" srcset="previews/poster-en.webp">
      <img src="previews/film-en.webp" width="864" alt="Snapling 0.9.0 in action. Middle-click a selection, translate a captured ticket with T, and use Alt + Q to open the LAN transfer plugin.">
    </picture>
  </a>
</p>
<p align="center"><a href="https://jeffguo7.github.io/Snapling/en/">Website</a> · <strong><a href="https://jeffguo7.github.io/Snapling/en/#film">▶ Watch the 22-second demo</a></strong> · <a href="https://jeffguo7.github.io/Snapling/media/en.mp4">Download 1080p MP4</a></p>

Snapling is a small Rust desktop app. Start with translation and screen capture, then pin your favorite tools. Capture, local OCR and local text tools work without a key. For translation, connect your own provider through the bundled Pi client. Windows users do not need to install Pi, Node.js or Python separately.

> This guide covers **0.9.0 source builds**. The current **0.8.0 installer** predates the four-language interface, plugin pages and LAN transfer. Use [compatible text plugins](https://github.com/JeffGuo7/Snapling-Plugins/tree/main/legacy) with 0.8.0, or [build the current source](CONTRIBUTING.md#english).

## Get started

1. Press **Alt + Q**. Press **F2** or select the globe to choose the interface language, translation target, local OCR language and text size independently. Go to **Local OCR language → Check installed languages** to see which OCR data is available on this PC.
2. Open **Models**, pick a provider and model, enter an API key and save. There are 23 online entries, including DeepSeek, OpenCode Go, OpenAI, Gemini, Claude, Kimi and OpenRouter. [Provider notes](docs/模型接入.md)
3. Drag to select a sentence and middle-click near the selection. Choose **Source** for the full original. Double-click the translation to copy it. Middle-click without selecting text to open the launcher near your pointer.

<p align="center"><img src="previews/home-en.png" width="516" alt="The Snapling launcher with a search field, Translate and Capture"></p>

Snapling follows the system language by default. It supports Simplified Chinese, US English, Japanese and Korean. Auto translates to your interface language. If the source already matches it, Auto translates to English, or to Chinese for an English interface. Set a fixed target for mixed text and short phrases.

<details>
<summary>Models, shortcuts and startup</summary>

<p align="center"><img src="previews/reading-en.png" width="388" alt="Translation card showing the Chinese source, English translation and text size controls"></p>

<p align="center"><img src="previews/model-en.png" width="660" alt="The provider list, model picker, key field and OCR preferences"></p>

Use **Keys** to customize hotkeys and middle-click behavior. Hold Alt while middle-clicking to bypass Snapling. Startup is optional and off by default. The × button hides the window. Choose **Quit** or the tray menu to exit.
</details>

## Default controls

| Task | Action |
| --- | --- |
| Translate a keyboard selection | Ctrl + Alt + T |
| Translate typed or pasted text | Alt + Q, type and press Enter. Press Enter again to copy. Ctrl + Enter translates even if the text matches a command |
| Read long results | Scroll to read. Ctrl + wheel changes the text size from 14 to 26. Click the number to reset to 18 |
| Capture a region | Ctrl + Alt + S, then Enter to copy, S to save a PNG or Esc to cancel |
| Extract text locally | Search for `extract`, select an area and press Enter |
| Translate a screenshot | Press T after selecting a region. Switch between the original and the result. Copy or save the translated image at its original resolution |
| Manage tools | Open Plugins, use Tab to change filters, Page Up / Down to browse and F1 for details |

<p align="center"><img src="previews/screenshot-translation.png" width="608" alt="In-place translation of a meeting reminder"></p>

Horizontal text on a plain background works best. Small or rotated text and complex backgrounds can cause recognition errors. If positions, line mapping or text fit are unreliable, Snapling shows the translation as text. Ordinary screenshots never start a translation.

## Add plugins

Calculator, unit converter, quick note, text extraction and color picker are built in. [Browse the catalog](https://jeffguo7.github.io/Snapling-Plugins/?lang=en-US) for JSON tools, character count, proofreading and LAN transfer. Double-click a `.snapling` file or open Plugins to drop, paste or select files with Ctrl + I. Review the actions and permissions before confirming.

<p align="center"><img src="previews/plugins-en.png" width="516" alt="Search and page through plugins, filter by origin or pin to Home"></p>

- Ctrl + D pins or unpins a tool. Ctrl + S exports a custom plugin. Ctrl + Delete asks before removal. **Library** opens the web catalog.
- After importing [LAN transfer](https://jeffguo7.github.io/Snapling-Plugins/?lang=en-US#id=studio.lan-transfer), search for `lan` and start sharing. Anyone on the subnet with the link can upload and download over unencrypted HTTP. Use a trusted network. Save incoming files before ending the session.
- Give your agent the entire [authoring skill](skills/snapling-plugin/) and an input/output example. [Preview or submit a plugin](https://github.com/JeffGuo7/Snapling-Plugins/blob/main/CONTRIBUTING.md#contribute-a-plugin).

## Data and updates

- Translation sends text to your chosen provider and may incur charges. Local OCR sends only the recognized text for translation. Vision mode asks before sending a grayscale crop. Model plugins ask for confirmation on every run.
- Windows Credential Manager stores keys per user and provider. Snapling keeps no translation history and does not read personal Pi settings, sessions or extensions.
- Selection uses Windows accessibility features. In supported browsers a fallback may simulate Ctrl + C and try to restore plain text. Clipboard history may retain the copied selection. Use Alt + Q to paste manually when selection is unavailable.
- Installation is per user in `%LOCALAPPDATA%\Programs\Snapling`. Save incoming files before updating. Version 0.9.0 no longer loads legacy offline translation models. Uninstall keeps `plugins.json` and the plain-text `note.txt`.
- The installer is unsigned. Compare `Get-FileHash .\Snapling-Setup-x64.exe -Algorithm SHA256` with the checksum on the [release page](https://github.com/JeffGuo7/Snapling/releases/latest).

## Development

[Build and test](CONTRIBUTING.md#english) · [Platform support](docs/跨平台架构.md) · [Language design](docs/国际化.md) · [Changelog](CHANGELOG.md) · [Report an issue](https://github.com/JeffGuo7/Snapling/issues/new/choose)

Windows x64 is the main desktop platform. macOS and Linux have experimental dialogs and CLI entry points. Include the OS, version, scale and reproduction steps when reporting issues. Remove keys and personal information first.

Snapling code is licensed under [MIT](LICENSE). Third-party packages and icons retain their own terms. See [credits](portable/来源与许可.txt), [Pi](kernel/licenses/pi.txt) and [Node.js](kernel/licenses/node.txt).
