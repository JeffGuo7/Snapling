<p align="center"><img src="assets/swift.png" width="80" alt="Snapling"></p>
<h1 align="center">Snapling · 轻划</h1>
<p align="center"><a href="README.md">简体中文</a> · <strong>English</strong> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a></p>
<p align="center">Middle-click selected text to translate it. Capture a region and press T to read the translation in place.</p>
<p align="center">
  <a href="https://github.com/JeffGuo7/Snapling/actions/workflows/platform-check.yml"><img src="https://github.com/JeffGuo7/Snapling/actions/workflows/platform-check.yml/badge.svg?branch=main" alt="CI status"></a>
  <a href="https://github.com/JeffGuo7/Snapling/releases/latest"><img src="https://img.shields.io/github/v/release/JeffGuo7/Snapling?label=Windows%20x64&amp;color=087c71" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-42546A" alt="MIT License"></a>
</p>
<p align="center"><strong><a href="https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Setup-x64.exe">Download for Windows x64</a></strong> · <a href="https://snapling.net/en/">Website</a> · <a href="https://plugins.snapling.net/?lang=en-US">Plugins</a> · <a href="https://github.com/JeffGuo7/Snapling/releases">Releases</a> · <a href="https://snapling.net/en/#contact">Contact</a></p>

<p align="center">
  <a href="https://snapling.net/en/#film">
    <picture>
      <source media="(prefers-reduced-motion: reduce)" srcset="previews/poster-en.webp">
      <img src="previews/film-en.webp" width="864" alt="Snapling 0.9.0 in action. Middle-click a selection, translate a captured ticket with T, and use Alt + Q to open the LAN transfer plugin.">
    </picture>
  </a>
</p>
<p align="center"><strong><a href="https://snapling.net/en/#film">▶ Watch the 22-second demo</a></strong> · <a href="https://snapling.net/media/en.mp4">Download 1080p MP4</a></p>

Snapling is a small Rust desktop app. Start with translation and screen capture, then pin your favorite tools. Capture, local OCR and local text tools work without a key. For translation, connect your own provider through the bundled Pi client. Windows users do not need to install Pi, Node.js or Python separately.

> **[Snapling 0.17.0](https://github.com/JeffGuo7/Snapling/releases/tag/v0.17.0)** · Windows x64 · [SHA-256](https://github.com/JeffGuo7/Snapling/releases/download/v0.17.0/Snapling-Setup-x64.exe.sha256)
>
> **Desktop previews** · [Mac Apple Silicon](https://github.com/JeffGuo7/Snapling/releases/download/v0.17.0/Snapling-0.17.0-arm64.dmg) · [Mac Intel](https://github.com/JeffGuo7/Snapling/releases/download/v0.17.0/Snapling-0.17.0-amd64.dmg) · [Linux DEB](https://github.com/JeffGuo7/Snapling/releases/download/v0.17.0/Snapling-0.17.0-amd64.deb) · [Linux AppImage](https://github.com/JeffGuo7/Snapling/releases/download/v0.17.0/Snapling-0.17.0-amd64.AppImage)
>
> macOS may block these unnotarized builds. Ubuntu 24.04 is recommended. The AppImage also needs system dependencies. [Requirements and permissions](docs/跨平台架构.md)
>
> Use **About Snapling → Check for updates**. On 0.9.2 or earlier, install this EXE once. Future releases can be installed with **Update and restart**. The installer is unsigned. Still on 0.8? Use the [legacy plugins](https://plugins.snapling.net/?lang=en-US#v=0.8).

**0.17.0 · Run tasks in the launcher**　Middle-click without a selection, type or dictate in Mandarin, then press Enter. Try “calculate 128 × 0.85”. Snapling picks a tool and asks before sending a request to a model. Middle-click translation and screen capture still work. Use Sheet Assistant to preview Excel and CSV edits and save a copy. Ctrl + M toggles dictation. Esc cancels.

For offline Mandarin dictation, click Dictate and select a folder with model.int8.onnx and tokens.txt. Check the source and terms before use. [Voice pack files](https://huggingface.co/csukuangfj/sherpa-onnx-paraformer-zh-small-2024-03-09/tree/63ddc3cd0f2810b68289a7b3876e62ef5d53d6df)

**New in 0.15.0** · Search for `tts` in the plugin store and install [Voiceover](https://plugins.snapling.net/?lang=en-US#id=studio.voiceover). Choose a voice pack, paste your script, review each line and adjust pronunciation. Export a WAV file and matching SRT subtitles.

Kokoro supports Mandarin and English. ZipVoice clones Mandarin voices and is licensed for noncommercial use only under CC BY-NC. Use your own voice or a recording you have permission to use. Download or import packs in the plugin. Speech synthesis runs locally.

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
| Translate typed or pasted text | Alt + Q, type, then press Ctrl + Enter to translate. Press Enter again to copy |
| Read long results | Scroll to read. Ctrl + wheel changes the text size from 14 to 26. Click the number to reset to 18 |
| Capture a region | Ctrl + Alt + S, then Enter to copy, S to save a PNG or Esc to cancel |
| Extract text locally | Search for `extract`, select an area and press Enter |
| Translate a screenshot | Press T after selecting a region. Switch between the original and the result. Copy or save the translated image at its original resolution |
| Manage tools | Open Plugins, use Tab to change filters, Page Up / Down to browse and F1 for details |

<p align="center"><img src="previews/screenshot-translation.png" width="608" alt="In-place translation of a meeting reminder"></p>

Horizontal text on a plain background works best. Small or rotated text and complex backgrounds can cause recognition errors. If positions, line mapping or text fit are unreliable, Snapling shows the translation as text. Ordinary screenshots never start a translation.

## Add plugins

**Windows 0.17.0**　Middle-click to open the grid. Drag tiles to rearrange them or switch to the list at the top right. Type to search. Middle-click a selection to translate it directly. In **Plugin Store**, press F1 for details or Enter to install, update or open a plugin. Review the version, author and permissions before confirming. Pin it with Ctrl + D. Search runs locally. The store fetches the catalog and requested plugins from plugins.snapling.net. Press F5 to refresh or browse the cached catalog offline.

Calculator, unit converter, quick note, text extraction and color picker are built in. [Browse the catalog](https://plugins.snapling.net/?lang=en-US) for JSON tools, character count, proofreading and LAN transfer. Double-click a `.snapling` file or open Plugins to drop, paste or select files with Ctrl + I. Review the actions and permissions before confirming.

<p align="center"><img src="previews/plugins-en.png" width="516" alt="Search and page through plugins, filter by origin or pin to Home"></p>

- Ctrl + D pins or unpins a tool. Ctrl + S exports a custom plugin. Ctrl + Delete asks before removal.
- Add five optional tools for PDF pages, image resizing, batch renaming, QR codes and line comparisons. They run on your device without an API key.

- Add the free [Inventory check](https://plugins.snapling.net/?lang=en-US#id=shopdesk.inventory-check) plugin, search for `SKU` and try the sample or drop two tables. Check the SKU and quantity columns, review differences and duplicates, and export to Excel. The comparison runs entirely on your device.
- After importing [LAN transfer](https://plugins.snapling.net/?lang=en-US#id=studio.lan-transfer), search for `lan` and start sharing. Anyone on the subnet with the link can upload and download over unencrypted HTTP. Use a trusted network. Save incoming files before ending the session.
- Give your agent the entire [authoring skill](skills/snapling-plugin/) and an input/output example. [Preview or submit a plugin](https://github.com/JeffGuo7/Snapling-Plugins/blob/main/CONTRIBUTING.md#contribute-a-plugin).

## Data and updates

- Translation sends text to your chosen provider and may incur charges. Local OCR sends only the recognized text for translation. Vision mode asks before sending a grayscale crop. Model plugins ask for confirmation on every run.
- Windows Credential Manager stores keys per user and provider. Snapling keeps no translation history and does not read personal Pi settings, sessions or extensions.
- Selection uses Windows accessibility features. In supported browsers a fallback may simulate Ctrl + C and try to restore plain text. Clipboard history may retain the copied selection. Use Alt + Q to paste manually when selection is unavailable.
- Installation is per user in `%LOCALAPPDATA%\Programs\Snapling`. Save incoming files before updating. Version 0.9.0 no longer loads legacy offline translation models. Uninstall keeps `plugins.json` and the plain-text `note.txt`.
- The installer is unsigned. Compare `Get-FileHash .\Snapling-Setup-x64.exe -Algorithm SHA256` with the checksum on the [release page](https://github.com/JeffGuo7/Snapling/releases/latest).

## Development and licensing

[Build and test](CONTRIBUTING.md#english) · [Platform support](docs/跨平台架构.md) · [Language design](docs/国际化.md) · [Changelog](CHANGELOG.md)

Windows x64 has a public installer. The [experimental macOS and Linux desktop builds](docs/跨平台架构.md) include a grid launcher, the Plugin Store and screenshot translation overlays. Assign shortcuts in system settings on Wayland.

Snapling code is licensed under [MIT](LICENSE). Third-party packages and icons retain their own terms. See [credits](portable/来源与许可.txt), [Pi](kernel/licenses/pi.txt) and [Node.js](kernel/licenses/node.txt).

## Contact and feedback

- **<a href="mailto:guojeff7@gmail.com">guojeff7@gmail.com</a>**  For questions, collaboration or private feedback, email me directly.
- **[Report an app issue](https://github.com/JeffGuo7/Snapling/issues/new/choose)**  Include your Snapling version, operating system, display scale and steps to reproduce the issue.

GitHub issues are public. Remove API keys and personal details from text and screenshots before posting.
