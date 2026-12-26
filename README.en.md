<p align="center"><img src="assets/swift.png" width="80" alt="Snapling"></p>
<h1 align="center">Snapling · 轻划</h1>
<p align="center"><a href="README.md">简体中文</a> · <strong>English</strong></p>
<p align="center">Middle-click selected text to translate it. Capture a region and press T to read the translation in place.</p>
<p align="center">
  <a href="https://github.com/JeffGuo7/Snapling/actions/workflows/platform-check.yml"><img src="https://github.com/JeffGuo7/Snapling/actions/workflows/platform-check.yml/badge.svg?branch=main" alt="CI status"></a>
  <a href="https://github.com/JeffGuo7/Snapling/releases/latest"><img src="https://img.shields.io/github/v/release/JeffGuo7/Snapling?label=Windows%20x64&amp;color=087c71" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-42546A" alt="MIT License"></a>
</p>
<p align="center">
  <strong><a href="https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Setup-x64.exe">Download for Windows x64</a></strong>
  · <a href="https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Offline-x64.exe">Optional offline add-on</a>
  · <a href="https://github.com/JeffGuo7/Snapling/releases">Release notes</a>
</p>

<p align="center"><img src="previews/screenshot-translation.png" width="608" alt="A meeting reminder translated in place, preserving the dark header, colored text and divider"></p>

Snapling is a Rust desktop app for Chinese–English translation and screenshots. **Screen capture works immediately.** For translation, connect your own model provider or install the offline add-on. The Windows interface is in Chinese. This guide includes the labels to look for. Experimental macOS and Linux versions [build from source](CONTRIBUTING.md#english).

## Get started

1. Run [Snapling-Setup-x64.exe](https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Setup-x64.exe) and leave **立即启动轻划** (launch Snapling) checked. The installer includes the Pi model client and runtime. No separate Pi, Node.js or Python installation is needed.
2. Press **Alt + Q** and open **模型设置** (model settings). Choose a translation mode below.
3. Select an English or Chinese sentence and click the mouse wheel. Double-click the translation to copy it, or click outside to dismiss it.

| Mode | Setup | Where your data goes |
| --- | --- | --- |
| Online | Choose a provider and model, enter its API key and click **保存** (save) | The selected provider receives the source text. Access and charges depend on your account. |
| Offline | Install the main app, exit Snapling, then run the [offline add-on](https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Offline-x64.exe). Restart Snapling, select **本地离线** (local offline) and save. | Both translation directions and the English–Chinese dictionary run locally without an API key. |

The [catalog](kernel/providers.json) includes 23 online entries, including DeepSeek, OpenCode Go, OpenAI, Gemini, Claude, Kimi, MiniMax and OpenRouter. You can search providers in English or Chinese. Each entry remembers its own key and model. Some providers have separate regional endpoints and plans.

<details>
<summary>View model settings and search</summary>

<p align="center"><img src="previews/model-search.png" width="660" alt="Provider list, model search and image support indicator"></p>

</details>

## Default shortcuts

| Action | Result |
| --- | --- |
| Middle-click selected text or press `Ctrl + Alt + T` | Open the translation card. Scroll to read long translations. |
| Middle-click without a selection | Open the launcher at the pointer. Click again in the same spot to close it. |
| `Alt + Q` or click the tray icon | Search for tools using aliases such as `jt`, `fanyi` or `screenshot`. Use arrow keys and Enter to open a tool. |
| Type a sentence and press Enter | Translate it. Press Enter again to copy. `Ctrl + Enter` translates even when the input matches a tool name. |
| `Ctrl + Alt + S` | Select a region. Press `T` to translate, Enter or double-click to copy the original, or `S` to save a PNG. |
| `Alt` + middle-click | Pass the click through to the active app. |
| `Esc` | Cancel a capture, dismiss a card or return from a translation to the launcher. |

<p align="center"><img src="previews/launcher.png" width="516" alt="Snapling launcher with translation and screenshot tools"></p>
<p align="center"><img src="previews/translation-card.png" width="388" alt="Translation card for selected text"></p>

## What’s new in Windows 0.8.0

Install over 0.7.0 to keep your model settings. Custom plugins can be imported and updated separately.

- Click **插件** (plugins) to find the calculator, unit converter, quick note, local text extraction and color picker. Pin favorites to the launcher or select **导入插件** to import a single `.snapling` file. See the [plugin guide (Chinese)](docs/轻划插件.md) or give your agent the [authoring skill](skills/snapling-plugin).
- Search for [settings](previews/find-settings.png) to open [activation and shortcuts](previews/wake.png) or [model settings](previews/model-setup.png). Search for `ocr` to find screenshot translation. Press `Ctrl + Enter` to translate the search term itself.
- To **customize middle-click**, click **唤醒** at the bottom of the launcher or choose **唤醒与快捷键** (activation and shortcuts) in the tray menu. Disable the launcher when nothing is selected, or turn off middle-click entirely. Changes are saved automatically and persist across restarts.
- To **change a global shortcut**, click the row for search, selection translation or capture in the same window and press the new shortcut. Use `Ctrl` or `Alt` with a letter or digit, or use `F1`–`F11`. Common editing shortcuts such as `Ctrl + C` and `Ctrl + V` stay available to the active app. If a shortcut is taken or saving fails, Snapling keeps the previous binding. Press `Delete` to restore the selected row’s default or `Esc` to cancel editing.
- In model settings, **测试连接** (test connection) translates only `Hello` with the selected online model. Charges may apply. The test neither saves settings nor checks screenshot recognition.
- **Adjust a capture** by dragging inside the selection to move it, dragging any edge or corner to resize it, or dragging outside to start over. Press `T` when ready to translate.
- If recognition succeeds but translation fails, **重试文字翻译** (retry text translation) uses the recognized text alone. It never resends the image. Choose **重新框选** to capture a region again for an in-place translation.

<details>
<summary>Preview plugin management and a custom plugin</summary>

<p align="center"><img src="previews/plugins.png" width="516" alt="Pin tools or import a Snapling plugin"></p>
<p align="center"><img src="previews/plugin-result.png" width="516" alt="A local plugin turns a title into a slug"></p>

Try [product title formatting](skills/snapling-plugin/assets/new-product-title.snapling) locally. The [Chinese editing plugin](skills/snapling-plugin/assets/polish.snapling) sends its instruction and your input to the selected online model after confirmation for each run. Charges may apply. Windows keeps imported plugins and the plain-text quick note after uninstall.

</details>

## Translate a screenshot in place

Select an image, subtitle or scanned passage and press **T**. Snapling shows the original crop first, then places the translation over the source text. Switch between **看原图** (original) and **看译图** (translation). **复制译图** copies the translated image and **存译图** saves it. Both export at the original resolution without the toolbar. You can also copy either text separately.

<p align="center"><img src="previews/screenshot.png" width="520" alt="Capture toolbar with copy, translate, save and cancel controls"></p>

By default, Windows recognizes text locally. Snapling can fall back to an installed copy of Tesseract if the Windows component is unavailable. This lets text-only models translate screenshots. Horizontal text on a plain background works best. Tiny, rotated or tightly packed text and complex backgrounds can reduce accuracy. If locations are unreliable, lines cannot be matched or the translation will not fit, Snapling shows a text result.

## Privacy and troubleshooting

- **Are screenshots uploaded?** Ordinary capture never starts translation. With local recognition, online providers receive only the recognized text. If you explicitly select a vision model, Snapling asks before sending a grayscale image of the selection each time.
- **Where are keys stored?** Windows Credential Manager stores them per user and provider. Remove a key in model settings. Snapling keeps no translation history and does not read your personal Pi setup, conversations or extensions.
- **Selection unavailable?** Snapling uses Windows accessibility APIs first. In some browsers it may briefly simulate `Ctrl + C` and try to restore the previous clipboard text. Clipboard history may retain the selection. You can also paste into `Alt + Q`. Check your translation mode and clipboard settings before handling sensitive text.
- **Middle-click conflicts?** Hold `Alt` to bypass Snapling for one click. For selection translation only, turn off the middle-click launcher in the tray menu. Middle-click preferences persist across restarts.
- **Start at login or quit?** **开机自启** is off by default. Toggle it in the launcher or tray menu for the current user. The × hides the window. Use **退出** in the launcher or **退出轻划** in the tray menu to quit.
- **Offline memory use?** Models unload after 45 seconds of inactivity. Enable **离线省内存模式** in the tray menu to release them after each translation. The next sentence reloads the model.

<details>
<summary>Installation, upgrades, removal and checksums</summary>

The installer creates desktop and Start menu shortcuts and installs under `%LOCALAPPDATA%\Programs\Snapling`. Save your settings before upgrading. Upgrading from 0.3 removes the old bundled models and dictionary. Install the add-on to continue using offline translation. To uninstall, search for **轻划** in Windows Installed apps.

The installers are unsigned. Run this in your download folder and compare the SHA-256 digest with the [release notes](https://github.com/JeffGuo7/Snapling/releases/latest).

```powershell
Get-FileHash .\Snapling-Setup-x64.exe -Algorithm SHA256
```

</details>

## Development and feedback

- [Build, test and contribute](CONTRIBUTING.md#english) · [Platform notes (Chinese)](docs/跨平台架构.md) · [Tool registry](src/tools.rs)
- [Report a problem](https://github.com/JeffGuo7/Snapling/issues/new/choose) with your app version, operating system and reproduction steps. Remove credentials and personal information from screenshots and logs.

## License

Snapling's own code is licensed under the [MIT License](LICENSE). Third-party software, offline models, dictionary data and provider logos retain their respective terms. See [third-party notices](portable/来源与许可.txt), the [Pi license](kernel/licenses/pi.txt) and the [Node.js license](kernel/licenses/node.txt). Provider trademarks belong to their owners.
