export const copy = {
  zh: {
    name: "轻划",
    select: "划词，按下鼠标中键",
    capture: ["框选", "这张车票"],
    translate: ["按 T 翻译", "原位看译文"],
    launcher: ["打开工具", "找到插件"],
    share: ["同一局域网", "手机电脑互传"],
    imported: "插件  →  已导入",
    outro: "划词翻译、截图和你的常用工具",
    font: "Microsoft YaHei",
  },
  en: {
    name: "Snapling",
    select: "Select text and middle-click",
    capture: ["Select", "the ticket"],
    translate: ["Press T to", "translate it"],
    launcher: ["Open your", "plugins"],
    share: ["Share files", "on your LAN"],
    imported: "Plugins  →  Added",
    outro: "Translate, capture and launch your tools",
    font: "Segoe UI",
  },
  ja: {
    name: "Snapling",
    select: "文字を選んで中クリック",
    capture: ["切符を", "囲んで選択"],
    translate: ["T キーで", "画像を翻訳"],
    launcher: ["ツールから", "拡張を開く"],
    share: ["同じ LAN で", "ファイル転送"],
    imported: "拡張  →  追加済み",
    outro: "選択した文字の翻訳も、画面の切り取りも",
    font: "Yu Gothic UI",
  },
  ko: {
    name: "Snapling",
    select: "텍스트 선택 후 마우스 가운데 클릭",
    capture: ["승차권을", "드래그해 선택"],
    translate: ["T를 눌러", "이미지 번역"],
    launcher: ["도구에서", "플러그인 열기"],
    share: ["같은 네트워크로", "파일 전송"],
    imported: "플러그인  →  설치됨",
    outro: "선택 번역과 화면 캡처, 자주 쓰는 도구까지",
    font: "Malgun Gothic",
  },
};

export type Language = keyof typeof copy;
export type Props = {lang: Language};
