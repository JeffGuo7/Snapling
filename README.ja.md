<p align="center"><img src="assets/swift.png" width="80" alt="Snapling"></p>
<h1 align="center">Snapling · 轻划</h1>
<p align="center"><a href="README.md">简体中文</a> · <a href="README.en.md">English</a> · <strong>日本語</strong> · <a href="README.ko.md">한국어</a></p>
<p align="center">選択したテキストをマウスの中ボタンで翻訳。画面を範囲選択して T を押すと、元の画像に訳文を重ねて表示します。</p>
<p align="center">
  <a href="https://github.com/JeffGuo7/Snapling/actions/workflows/platform-check.yml"><img src="https://github.com/JeffGuo7/Snapling/actions/workflows/platform-check.yml/badge.svg?branch=main" alt="ビルドとテスト"></a>
  <a href="https://github.com/JeffGuo7/Snapling/releases/latest"><img src="https://img.shields.io/github/v/release/JeffGuo7/Snapling?label=Windows%20x64&amp;color=087c71" alt="最新リリース"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-42546A" alt="MIT License"></a>
</p>
<p align="center"><strong><a href="https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Setup-x64.exe">Windows x64 版をダウンロード</a></strong> · <a href="https://snapling.net/ja/">公式サイト</a> · <a href="https://plugins.snapling.net/?lang=ja-JP">プラグイン一覧</a> · <a href="https://github.com/JeffGuo7/Snapling/releases">リリース</a> · <a href="https://snapling.net/ja/#contact">お問い合わせ</a></p>

<p align="center">
  <a href="https://snapling.net/ja/#film">
    <picture>
      <source media="(prefers-reduced-motion: reduce)" srcset="previews/poster-ja.webp">
      <img src="previews/film-ja.webp" width="864" alt="Snapling 0.9.0 の操作例。文字を選んで中クリック、切符を囲んで T で翻訳、Alt + Q から LAN ファイル転送を開きます。">
    </picture>
  </a>
</p>
<p align="center"><strong><a href="https://snapling.net/ja/#film">▶ 22 秒の使い方動画</a></strong> · <a href="https://snapling.net/media/ja.mp4">1080p MP4 を保存</a></p>

> **[Snapling 0.17.0 正式版](https://github.com/JeffGuo7/Snapling/releases/tag/v0.17.0)** · Windows x64 · [SHA-256](https://github.com/JeffGuo7/Snapling/releases/download/v0.17.0/Snapling-Setup-x64.exe.sha256)
>
> **デスクトッププレビュー版** · [Mac Apple Silicon](https://github.com/JeffGuo7/Snapling/releases/download/v0.17.0/Snapling-0.17.0-arm64.dmg) · [Mac Intel](https://github.com/JeffGuo7/Snapling/releases/download/v0.17.0/Snapling-0.17.0-amd64.dmg) · [Linux DEB](https://github.com/JeffGuo7/Snapling/releases/download/v0.17.0/Snapling-0.17.0-amd64.deb) · [Linux AppImage](https://github.com/JeffGuo7/Snapling/releases/download/v0.17.0/Snapling-0.17.0-amd64.AppImage)
>
> Mac 版は Apple 未公証のため起動が制限される場合があります。Linux は Ubuntu 24.04 を推奨し、AppImage にもシステムの依存パッケージが必要です。 [動作環境と権限](docs/跨平台架构.md)
>
> 「Snapling について」から更新を確認できます。0.9.2 以前からは今回の EXE で上書きしてください。次回からは「更新して再起動」で更新できます。インストーラーは未署名です。0.8 をお使いの方は[互換プラグイン](https://plugins.snapling.net/?lang=ja-JP#v=0.8)をご利用ください。

**0.17.0 · メニューから直接実行**　文字を選択せずに中クリックし、依頼を入力するか中国語で音声入力して Enter を押します。「計算 128 × 0.85」をお試しください。ツールを自動で選び、モデルへの送信前に確認します。中クリック翻訳と画面切り取りも引き続き使えます。 表計算アシスタントで Excel や CSV の変更を確認し、別名で保存できます。Ctrl + M で音声入力を開始・停止し、Esc で取り消します。

中国語（普通話）の音声入力には、音声入力を押して model.int8.onnx と tokens.txt のあるフォルダを選択してください。提供元と利用条件を事前にご確認ください。 [音声パックのファイル](https://huggingface.co/csukuangfj/sherpa-onnx-paraformer-zh-small-2024-03-09/tree/63ddc3cd0f2810b68289a7b3876e62ef5d53d6df)

**0.15.0 の新機能** · ストアで `tts` を検索して[ナレーション](https://plugins.snapling.net/?lang=ja-JP#id=studio.voiceover)をインストール。音声パックを選び、原稿を貼り付けて一文ずつ試聴し、読み方を修正できます。WAV 音声と同期した SRT 字幕を書き出せます。

Kokoro は中国語（普通話）と英語に対応しています。普通話の音声クローンに使う ZipVoice モデルは CC BY-NC ライセンスで、非営利目的に限り利用できます。ご自身の声か、話者本人の許可を得た録音をお使いください。パックはプラグイン内でダウンロードまたは読み込み、音声は端末内で合成します。

## 最初の設定

1. **Alt + Q** でツールを開き、**F2** または地球のアイコンから「表示言語」を選びます。初期設定はシステムの言語です。簡体字中国語、英語（米国）、日本語、韓国語に対応します。
2. 「翻訳先」と「端末での認識言語」は別々に設定できます。「自動切替」では日本語の画面で英文が日本語になり、日本語の文章は英語になります。漢字だけの短文では翻訳先を固定すると便利です。
3. 「モデル」でサービスとモデルを選び、API キーを保存します。翻訳には内蔵の Pi を使います。画面キャプチャ、端末での文字抽出、ローカルのテキスト処理には API キーは不要です。

<p align="center"><img src="previews/home-ja.png" width="516" alt="日本語の検索パネル"></p>

## 主な操作

| 操作 | 方法 |
| --- | --- |
| 選択した文章を翻訳 | 選択範囲の近くで中クリック、または Ctrl + Alt + T |
| 入力した文章を翻訳 | Alt + Q で入力し Ctrl + Enter で翻訳。もう一度 Enter でコピー |
| 長い訳文を読む | ホイールでスクロール。Ctrl + ホイールで 14～26 に変更。数値を押すと 18 に戻ります |
| 画面を取り込む | Ctrl + Alt + S で範囲を指定し、Enter でコピー、S で PNG 保存、Esc で中止 |
| 画像を翻訳 | 範囲を指定して T。元画像との比較、訳画像のコピーや保存が可能です |
| 閉じる | × で非表示。右下の「終了」でアプリを終了。自動起動は初期状態ではオフです |

小さい文字や複雑な背景では読み間違いが生じます。位置が特定できないときは訳文だけを表示します。日本語の読み取りには対応する OCR 言語データが必要です。F2 →「端末での認識言語」→「インストール済みの言語を確認」で利用できる言語を確認できます。

## プラグイン

**Windows 0.17.0**　中クリックでグリッドを開き、ドラッグで並べ替えます。右上でリスト表示に切り替えられます。入力すると検索、選択したテキストを中クリックすると直接翻訳します。「ストア」では F1 で詳細を表示し、Enter でインストールや更新、起動ができます。バージョン、作成者、権限を確認してください。Ctrl + D でホームに固定できます。検索は端末内で行い、一覧と選んだプラグインは plugins.snapling.net から取得します。F5 で再読み込みできます。オフライン時は保存済みの一覧を閲覧できます。

[一覧](https://plugins.snapling.net/?lang=ja-JP)から `.snapling` をダウンロードし、ダブルクリックして内容を確認します。「拡張」では Ctrl + I で複数選択、Tab で絞り込み、Page Up / Down でページ切り替え、F1 で詳細表示、Ctrl + D でホームへの固定ができます。

PDF の結合と抽出、画像の一括縮小、連番リネーム、QR コード作成、テキスト比較を追加。必要なものだけ選べます。すべて端末内で動作し、API キーは不要です。

無料の[在庫照合](https://plugins.snapling.net/?lang=ja-JP#id=shopdesk.inventory-check)を追加し、`SKU` を検索してサンプルを試すか、2つの表をドロップします。品番と数量の列を確認し、差分、欠落、重複を確認して Excel に保存できます。照合は端末内で完結します。

[LAN 転送](https://plugins.snapling.net/?lang=ja-JP#id=studio.lan-transfer)を追加したら `lan` を検索してください。共有開始後、同じサブネットでリンクを知る人はファイルを送受信できます。暗号化されない HTTP のため、信頼できるネットワークでのみ使用し、受信ファイルは共有を終了する前に保存してください。

## データの扱い

- 翻訳時には選択したサービスに原文を送り、料金が発生する場合があります。通常の画面キャプチャでは送信しません。画像翻訳は端末で文字を認識し、標準設定ではテキストだけを送ります。視覚モデルでは毎回確認後に選択範囲のグレースケール画像を送ります。
- API キーは Windows 資格情報マネージャーに保存します。一部のブラウザーでは文字の取得時に Ctrl + C を使うため、クリップボード履歴に残る場合があります。
- 主な対応環境は Windows x64 です。macOS と Linux の[プレビュー版](docs/跨平台架构.md)では、グリッド表示、ストア、画面上の翻訳に対応しています。Wayland ではシステム設定でショートカットを割り当てます。インストーラーは未署名です。

## 開発とライセンス

[ビルドとテスト](CONTRIBUTING.md#english) · [作成用スキル](skills/snapling-plugin/) · [変更履歴](CHANGELOG.md) · [MIT ライセンス](LICENSE) · [第三者のライセンス](portable/来源与许可.txt)

## お問い合わせとフィードバック

- **<a href="mailto:guojeff7@gmail.com">guojeff7@gmail.com</a>**　ご質問や共同開発のご相談、公開を控えたい内容はメールでお送りください。
- **[アプリの不具合を報告](https://github.com/JeffGuo7/Snapling/issues/new/choose)**　Snapling のバージョン、OS、画面の拡大率、再現手順をお知らせください。

GitHub の投稿は公開されます。本文やスクリーンショットから API キーや個人情報を削除してください。
