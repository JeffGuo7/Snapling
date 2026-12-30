<p align="center"><img src="assets/swift.png" width="80" alt="Snapling"></p>
<h1 align="center">Snapling · 轻划</h1>
<p align="center"><a href="README.md">简体中文</a> · <a href="README.en.md">English</a> · <a href="README.ja.md">日本語</a> · <strong>한국어</strong></p>
<p align="center">텍스트를 선택하고 마우스 가운데 버튼을 누르면 바로 번역됩니다. 화면 영역을 선택한 뒤 T를 누르면 원문 자리에 번역문이 표시됩니다.</p>
<p align="center">
  <a href="https://github.com/JeffGuo7/Snapling/actions/workflows/platform-check.yml"><img src="https://github.com/JeffGuo7/Snapling/actions/workflows/platform-check.yml/badge.svg?branch=main" alt="빌드 및 테스트"></a>
  <a href="https://github.com/JeffGuo7/Snapling/releases/latest"><img src="https://img.shields.io/github/v/release/JeffGuo7/Snapling?label=Windows%20x64&amp;color=087c71" alt="최신 릴리스"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-42546A" alt="MIT License"></a>
</p>
<p align="center"><strong><a href="https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Setup-x64.exe">Windows x64 다운로드</a></strong> · <a href="https://snapling.net/ko/">공식 사이트</a> · <a href="https://plugins.snapling.net/?lang=ko-KR">플러그인 목록</a> · <a href="https://github.com/JeffGuo7/Snapling/releases">릴리스</a> · <a href="https://snapling.net/ko/#contact">개발자 문의</a></p>

<p align="center">
  <a href="https://snapling.net/ko/#film">
    <picture>
      <source media="(prefers-reduced-motion: reduce)" srcset="previews/poster-ko.webp">
      <img src="previews/film-ko.webp" width="864" alt="Snapling 0.9.0 사용 예시. 텍스트를 선택하고 가운데 클릭한 뒤 승차권을 캡처해 T로 번역합니다. Alt + Q에서 LAN 파일 전송을 엽니다.">
    </picture>
  </a>
</p>
<p align="center"><strong><a href="https://snapling.net/ko/#film">▶ 22초 사용 영상</a></strong> · <a href="https://snapling.net/media/ko.mp4">1080p MP4 다운로드</a></p>

> **[Snapling 0.17.0 정식 버전](https://github.com/JeffGuo7/Snapling/releases/tag/v0.17.0)** · Windows x64 · [SHA-256](https://github.com/JeffGuo7/Snapling/releases/download/v0.17.0/Snapling-Setup-x64.exe.sha256)
>
> **데스크톱 미리 보기** · [Mac Apple Silicon](https://github.com/JeffGuo7/Snapling/releases/download/v0.17.0/Snapling-0.17.0-arm64.dmg) · [Mac Intel](https://github.com/JeffGuo7/Snapling/releases/download/v0.17.0/Snapling-0.17.0-amd64.dmg) · [Linux DEB](https://github.com/JeffGuo7/Snapling/releases/download/v0.17.0/Snapling-0.17.0-amd64.deb) · [Linux AppImage](https://github.com/JeffGuo7/Snapling/releases/download/v0.17.0/Snapling-0.17.0-amd64.AppImage)
>
> Mac 버전은 Apple 공증을 받지 않아 실행이 제한될 수 있습니다. Linux는 Ubuntu 24.04를 권장하며 AppImage에도 시스템 의존성이 필요합니다. [시스템 요구 사항 및 권한](docs/跨平台架构.md)
>
> Snapling 정보에서 업데이트를 확인할 수 있습니다. 0.9.2 이하 버전에서는 이번 EXE를 한 번 설치하세요. 다음 버전부터는 업데이트 후 재시작을 누르면 됩니다. 설치 파일은 서명되지 않았습니다. 0.8 사용자는 [호환 플러그인](https://plugins.snapling.net/?lang=ko-KR#v=0.8)을 이용하세요.

**0.17.0 · 메뉴에서 바로 실행**　텍스트를 선택하지 않고 가운데 버튼을 누른 뒤, 직접 입력하거나 중국어로 말하고 Enter를 누르세요. ‘계산 128 × 0.85’를 입력해 보세요. 도구가 자동으로 선택되며 모델에 전송하기 전에 확인을 요청합니다. 가운데 버튼 번역과 화면 캡처도 그대로 사용할 수 있습니다. 표 도우미에서 Excel 또는 CSV의 변경 사항을 확인한 뒤 사본을 저장하세요. Ctrl + M으로 받아쓰기를 시작하거나 중지하고 Esc로 취소하세요.

오프라인 중국어(표준어) 받아쓰기는 말하기를 누르고 model.int8.onnx와 tokens.txt가 들어 있는 폴더를 선택하세요. 사용 전에 출처와 이용 조건을 확인하세요. [음성 팩 파일](https://huggingface.co/csukuangfj/sherpa-onnx-paraformer-zh-small-2024-03-09/tree/63ddc3cd0f2810b68289a7b3876e62ef5d53d6df)

**0.15.0 새 기능** · 플러그인 스토어에서 `tts`를 검색해 [더빙](https://plugins.snapling.net/?lang=ko-KR#id=studio.voiceover)을 설치하세요. 음성 팩을 선택하고 대본을 붙여 넣으면 문장별로 듣고 발음을 고칠 수 있습니다. WAV 파일과 음성에 맞춘 SRT 자막을 내보낼 수 있습니다.

Kokoro는 중국어 표준어와 영어를 지원합니다. 중국어 표준어 음성 복제에 쓰는 ZipVoice 모델은 CC BY-NC 라이선스에 따라 비영리 목적으로만 사용할 수 있습니다. 본인 또는 화자의 허락을 받은 음성만 사용하세요. 팩은 플러그인에서 별도로 다운로드하거나 가져오며 음성은 기기에서 합성됩니다.

## 시작하기

1. **Alt + Q**를 누른 뒤 **F2** 또는 지구본 아이콘으로 표시 언어를 선택하세요. 기본값은 시스템 언어입니다. 중국어 간체, 미국 영어, 일본어, 한국어를 지원합니다.
2. 번역 언어와 기기 문자 인식 언어를 각각 선택할 수 있습니다. 한국어 화면에서 자동 전환을 선택하면 영어는 한국어로, 한국어는 영어로 번역합니다. 언어가 섞인 짧은 글은 번역 언어를 직접 지정하세요.
3. **모델**에서 서비스와 모델을 선택하고 API 키를 저장하세요. 번역은 내장 Pi를 사용합니다. 캡처, 기기 내 문자 추출, 로컬 텍스트 도구는 API 키 없이 사용할 수 있습니다.

<p align="center"><img src="previews/home-ko.png" width="516" alt="한국어 도구 검색창"></p>

## 주요 단축키

| 작업 | 사용 방법 |
| --- | --- |
| 선택한 글 번역 | 선택한 위치 근처에서 마우스 가운데 버튼을 누르거나 Ctrl + Alt + T |
| 입력한 글 번역 | Alt + Q에서 입력하고 Ctrl + Enter로 번역한 뒤 Enter로 복사 |
| 긴 번역 읽기 | 휠로 스크롤합니다. Ctrl + 휠로 글자 크기를 14~26으로 조절하고, 숫자를 클릭하면 기본 크기인 18로 돌아갑니다 |
| 화면 캡처 | Ctrl + Alt + S로 영역을 고르고 Enter로 복사, S로 PNG 저장, Esc로 취소 |
| 이미지 번역 | 영역 선택 후 T를 눌러 원본과 비교하고 번역 이미지를 복사하거나 저장합니다 |
| 앱 종료 | ×를 누르면 창만 숨겨집니다. 오른쪽 아래의 종료를 눌러 앱을 닫습니다. 자동 시작은 기본적으로 꺼져 있습니다 |

작은 글자나 복잡한 배경은 인식 오류를 일으킬 수 있습니다. 위치가 불확실하면 번역문만 표시됩니다. 한국어 문자 인식에는 기기에 해당 언어 데이터가 필요합니다. F2 → ‘기기 문자 인식 언어’ → ‘설치된 언어 확인’에서 사용 가능한 언어를 확인하세요.

## 플러그인

**Windows 0.17.0**　가운데 버튼으로 격자 메뉴를 열고 아이콘을 끌어 순서를 바꿀 수 있습니다. 오른쪽 위에서 목록 보기로 전환하세요. 입력하면 검색되고, 텍스트를 선택한 뒤 가운데 버튼을 누르면 바로 번역됩니다. 플러그인 스토어에서 F1로 상세 정보를 보고 Enter로 설치, 업데이트 또는 실행하세요. 버전, 제작자, 권한을 확인한 뒤 승인하세요. Ctrl + D로 홈에 고정할 수 있습니다. 검색은 기기에서 처리하며 목록과 선택한 플러그인은 plugins.snapling.net에서 받습니다. F5로 새로 고치거나 오프라인에서 저장된 목록을 볼 수 있습니다.

[목록](https://plugins.snapling.net/?lang=ko-KR)에서 `.snapling` 파일을 받아 두 번 클릭하고 내용을 확인하세요. 플러그인 화면에서 Ctrl + I로 여러 파일 선택, Tab으로 분류 전환, Page Up / Down으로 페이지 이동, F1로 상세 정보 확인, Ctrl + D로 홈 고정이 가능합니다.

PDF 병합과 추출, 이미지 일괄 축소, 파일 이름 일괄 변경, QR 코드 생성, 텍스트 비교 도구를 추가했습니다. 필요한 도구만 설치하세요. API 키 없이 기기에서 실행됩니다.

무료 [재고 대조](https://plugins.snapling.net/?lang=ko-KR#id=shopdesk.inventory-check)를 추가한 뒤 `SKU`를 검색해 예시를 불러오거나 표 두 개를 끌어 놓으세요. 상품 코드와 수량 열을 확인하고 변동, 누락, 중복을 검토한 뒤 Excel로 내보낼 수 있습니다. 비교는 기기 안에서만 진행됩니다.

[LAN 전송](https://plugins.snapling.net/?lang=ko-KR#id=studio.lan-transfer)을 추가한 뒤 `lan` 을 검색하세요. 공유를 시작하면 같은 서브넷에서 링크를 가진 사람은 파일을 주고받을 수 있습니다. 암호화되지 않은 HTTP를 사용하므로 신뢰할 수 있는 네트워크에서만 사용하고 종료 전에 받은 파일을 저장하세요.

## 데이터 처리

- 번역할 원문을 선택한 서비스에 보내며 비용이 발생할 수 있습니다. 일반 캡처는 전송하지 않습니다. 기본 설정에서는 기기에서 문자를 인식해 텍스트만 전송합니다. 시각 모델은 매번 확인을 거쳐 선택한 영역의 회색조 이미지를 전송합니다.
- API 키는 Windows 자격 증명 관리자에 저장합니다. 일부 브라우저에서 텍스트를 읽을 때 Ctrl + C를 사용하므로 클립보드 기록에 남을 수 있습니다.
- Windows x64가 기본 지원 환경입니다. macOS 및 Linux [미리 보기 버전](docs/跨平台架构.md)는 격자 메뉴, 플러그인 스토어, 화면 번역 오버레이를 지원합니다. Wayland에서는 시스템 설정에서 단축키를 지정하세요. 설치 파일에는 디지털 서명이 없습니다.

## 개발 및 라이선스

[빌드 및 테스트](CONTRIBUTING.md#english) · [제작 스킬](skills/snapling-plugin/) · [변경 내역](CHANGELOG.md) · [MIT 라이선스](LICENSE) · [제삼자 라이선스](portable/来源与许可.txt)

## 문의 및 피드백

- **<a href="mailto:guojeff7@gmail.com">guojeff7@gmail.com</a>**  사용 문의나 협업 제안, 비공개로 나누고 싶은 의견은 이메일로 보내 주세요.
- **[앱 문제 신고](https://github.com/JeffGuo7/Snapling/issues/new/choose)**  Snapling 버전과 운영 체제, 화면 배율, 재현 방법을 알려 주세요.

GitHub에 등록한 내용은 공개됩니다. 본문과 스크린샷에서 API 키와 개인 정보를 지워 주세요.
