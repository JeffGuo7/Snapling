'use strict';
const $ = (id) => document.getElementById(id);
const draft = $('draft'),
  post = (o) => window.ipc.postMessage(JSON.stringify(o));
const dict = Object.fromEntries(
  `
brand|轻划助手|Snapling Assistant|Snapling アシスタント|Snapling 도우미
hint|想做什么？试试「帮我算一下 128 × 0.85」|Try “calculate 128 × 0.85”|依頼を入力、例 128 × 0.85|작업을 입력하세요. 예 128 × 0.85
tools|可用工具|Available tools|使えるツール|사용 가능한 도구
refresh|刷新插件|Refresh plugins|再読み込み|새로 고침
mic|中文听写，点按开始或按住说话|Dictate in Mandarin · click or hold|中国語の音声入力・クリックまたは長押し|중국어 받아쓰기 · 클릭 또는 길게 누르기
speechModel|请先安装中文语音包|Install a Mandarin voice pack|中国語の音声パックが必要です|중국어 음성 팩이 필요합니다
automatic|自动选择|Auto|自動選択|자동 선택
start|执行|Run|実行|실행
sample|试试示例|Try example|例を試す|예시 사용
local|本机处理|On device|ローカル処理|기기에서 처리
run|处理中…|Working…|処理中…|처리 중…
system.translate|翻译|Translate|翻訳|번역
system.answer|问模型|Ask AI|AI に質問|AI에게 질문
translateInfo|中英互译 · 发送前确认|Chinese ↔ English · confirm first|中英翻訳・送信前に確認|중영 번역 · 전송 전 확인
answerInfo|写作、总结与问答|Write, summarize and ask|文章作成・要約・質問|글쓰기, 요약 및 질문
stop|停止|Stop|停止|중지
finish|说完了|Finish|完了|완료
listening|正在听，请说普通话…|Listening in Mandarin…|中国語を聞き取り中…|중국어 듣는 중…
heard|已转写，可修改后执行|Review before running|確認して実行してください|확인한 후 실행하세요
decoding|正在识别…|Transcribing…|認識中…|인식 중…
microphone|无法识别，请检查麦克风权限或重试|Check microphone access and retry|マイクの権限を確認して再試行|마이크 권한 확인 후 다시 시도
back|返回|Back|戻る|뒤로
result|处理结果|Result|結果|결과
next|接着处理|Use result|結果を使う|결과 사용
copy|复制|Copy|コピー|복사
copied|已复制|Copied|コピー済み|복사됨
route|让模型选择工具？|Ask AI to plan?|AI にツール選択を依頼しますか？|AI에게 도구 선택을 맡길까요?
call|发送给模型？|Send to AI?|AI に送信しますか？|AI에게 전송할까요?
steps|确认执行步骤|Review steps|手順を確認|실행 단계 확인
confirm|确认执行|Run plan|実行する|실행 확인
send|确认发送|Send once|今回のみ送信|한 번 전송
notice|以下文字将发送到|Send the text below to|次の内容を送信|다음 내용을 전송합니다
routeNotice|会附带工具名称、标识和类型，可能产生费用。|Includes tool names, IDs and types. Fees may apply.|ツール名・ID・種類を含みます。料金が発生する場合があります。|도구 이름, ID, 유형이 포함되며 비용이 발생할 수 있습니다.
details|查看附带的指令与工具|Review instructions and tools|指示とツールを確認|지침 및 도구 확인
cancelled|已取消，草稿已保留|Cancelled · draft kept|中止・下書きを保持|취소됨 · 초안 유지
empty|请先输入任务或选择工具|Enter a task or choose a tool|依頼を入力してください|작업을 입력하세요
calc|请输入算式，例如 128 × 0.85|Enter an expression like 128 × 0.85|計算式の例 128 × 0.85|계산식 예 128 × 0.85
units|请输入换算内容，例如 36 km/h to m/s|Try 36 km/h to m/s|例 36 km/h to m/s|예 36 km/h to m/s
missing|缺少所需插件，请安装后刷新|Install the required plugin and refresh|プラグインをインストールして再読み込み|필요한 플러그인 설치 후 새로 고침
stale|工具或模型已变更，请刷新后重试|Tool or model changed. Refresh and retry.|設定が変わりました。再読み込みしてください|설정이 변경되었습니다. 새로 고침하세요
component|无法验证独立插件，请重新安装|Plugin verification failed. Reinstall it.|プラグインを検証できません|플러그인 확인 실패 · 다시 설치하세요
opened|已打开|Opened|開きました|열림
invalid|无法执行这项任务，请选择工具或换个说法|Choose a tool or rephrase the task|ツールの選択か再入力をお願いします|도구를 선택하거나 다시 입력하세요
tooBig|内容过长，请拆成几步|Too long. Try smaller steps.|短く分けてください|짧게 나누어 주세요
noModel|请在轻划中配置模型，或直接选择本机工具|Configure AI in Snapling or select a local tool|モデルを設定するかローカルツールを選択|모델 설정 또는 로컬 도구 선택
modelFailed|模型请求失败，请检查配置和网络|Check your AI settings and connection|モデル設定と接続を確認してください|모델 설정과 연결을 확인하세요
file|请先打开表格插件，再拖入文件|Open the sheets plugin before dropping a file|表計算プラグインにドロップしてください|표 플러그인에 파일을 놓으세요
window|请清空输入后打开此插件|Clear the input to launch this plugin|入力を消して起動|입력을 지우고 실행하세요
broken|插件配置异常，已加载基础工具|Plugin list unavailable · basic tools only|基本ツールのみ読み込みました|기본 도구만 로드됨
`
    .trim()
    .split('\n')
    .map((l) => {
      let [k, ...v] = l.split('|');
      return [k, v];
    }),
);
let lang = 0,
  catalog = [],
  mode = '',
  review = null,
  busy = false,
  voice = false,
  original = '',
  position = [],
  held = 0,
  model = false,
  sample = 0;
const t = (k) => dict[k]?.[lang] || dict.invalid[lang];
const paths = {
  mic: 'M8 6a4 4 0 0 1 8 0v6a4 4 0 0 1-8 0zM5 11v1a7 7 0 0 0 14 0v-1M12 19v3',
  refresh: 'M20 10a8 8 0 1 0-1 7M20 4v6h-6',
  go: 'M12 20V4m-7 7 7-7 7 7',
  cancel: 'M6 6l12 12M6 18 18 6',
  calc: 'M4 3h16v18H4zM8 7h8M8 12h1m3 0h.2M16 12h.2M8 16h1m3 0h.2M16 16h.2',
  units: 'M3 7h17l-4-4M21 17H4l4 4',
  online: 'M10 3c0 6-3 9-8 9 5 0 8 3 8 9 0-6 3-9 8-9-5 0-8-3-8-9M19 2v6m-3-3h6',
  translate: 'M2 5h12M8 2v3M5 8q2 5 8 8M12 5Q11 13 3 17M13 21l4-11 5 11M15 17h5',
  capture: 'M8 4H4v4M16 4h4v4M4 16v4h4M16 20h4v-4M8 9h8v6H8z',
  voiceover: 'M3 10v4M7 6v12M12 3v18M17 7v10M21 10v4',
  window: 'M3 4h18v16H3zM3 9h18M3 14h18M10 9v11',
  local: 'M4 6h16M4 12h10M4 18h7M15 17l2 2 5-6',
};
function icon(key) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('aria-hidden', 'true');
  const p = document.createElementNS(svg.namespaceURI, 'path');
  for (const [k, v] of Object.entries({
    d: paths[key],
    fill: 'none',
    stroke: 'currentColor',
    'stroke-width': 1.8,
    'stroke-linecap': 'round',
    'stroke-linejoin': 'round',
  }))
    p.setAttribute(k, v);
  svg.append(p);
  return svg;
}
function name(id) {
  return dict[id] ? t(id) : catalog.find((x) => x.id === id)?.name || id;
}
function note(text = '', error = false) {
  $('message').textContent = text;
  $('message').classList.toggle('error', error);
}
function controls() {
  draft.readOnly = busy || voice;
  $('mode').replaceChildren(mode ? name(mode) : t('automatic'), ...(mode ? [icon('cancel')] : []));
  $('mode').disabled = busy || voice;
  $('go').disabled = !!review;
  $('go').replaceChildren(t(voice ? 'finish' : busy ? 'stop' : 'start'), icon(busy ? 'cancel' : 'go'));
  $('level').hidden = !voice;
  $('mic').disabled = busy;
  $('key').textContent = busy || voice || review ? 'Esc' : 'Enter ↵';
  $('refresh').disabled = busy || voice;
  $('library').inert = busy || voice;
  $('panel').inert = busy || voice;
  for (const b of $('tools').children) b.setAttribute('aria-pressed', String(b.dataset.id === mode));
}
function reset() {
  if (review) post({ op: 'dismiss' });
  review = null;
  $('panel').hidden = true;
  $('result').textContent = '';
  $('metadata').querySelector('pre').textContent = '';
  $('copy').onclick = null;
  $('sample').hidden = !!draft.value.trim() && draft.value !== draft.dataset.sample;
  $('library').hidden = false;
  note();
  controls();
}
function select(id) {
  mode = id;
  reset();
  draft.focus();
}
function request(data) {
  busy = true;
  note(t('run'));
  controls();
  post(data);
}
function run() {
  if (voice) return stopVoice();
  if (busy) return post({ op: 'cancel' });
  if (review) return;
  reset();
  request({ op: 'run', text: draft.value, tool: mode });
}
function init(v) {
  catalog = v.catalog;
  lang = Math.max(0, ['zh-CN', 'en-US', 'ja-JP', 'ko-KR'].indexOf(v.lang));
  document.documentElement.lang = v.lang;
  model = v.voice;
  $('status').textContent = v.provider || t('local');
  $('status').title = $('status').textContent;
  for (const id of ['brand', 'sample', 'copy', 'back']) $(id).textContent = t(id);
  $('actions').textContent = t('tools');
  draft.placeholder = t('hint');
  draft.setAttribute('aria-label', t('hint'));
  for (const id of ['mic', 'refresh']) {
    let b = $(id);
    b.replaceChildren(icon(id));
    b.setAttribute('aria-label', (b.title = t(id === 'mic' && !model ? 'speechModel' : id)));
  }
  const ranks = [
    'system.translate',
    'capture',
    'system.calculator',
    'system.units',
    'studio.sheets',
    'system.answer',
  ];
  const rank = (t) => {
    const i = ranks.indexOf(t.id);
    return i < 0 ? 10 : i;
  };
  $('tools').replaceChildren();
  for (const item of catalog.sort((a, b) => rank(a) - rank(b))) {
    const b = document.createElement('button');
    b.className = 'tile';
    b.dataset.id = item.id;
    const kind =
      {
        capture: 'capture',
        'system.extract': 'capture',
        'studio.voiceover': 'voiceover',
        'system.calculator': 'calc',
        'system.units': 'units',
        'system.translate': 'translate',
      }[item.id] || item.mode;
    b.dataset.tone = kind === 'units' ? kind : item.mode;
    const wrap = document.createElement('div'),
      title = document.createElement('b'),
      info = document.createElement('small');
    title.textContent = name(item.id);
    info.textContent =
      item.id === 'system.translate'
        ? t('translateInfo')
        : item.id === 'system.answer'
          ? t('answerInfo')
          : item.description;
    b.title = title.textContent + ' · ' + info.textContent;
    wrap.append(title, info);
    b.append(icon(kind), wrap);
    b.onclick = () => {
      select(item.id);
      if (item.mode === 'window' || draft.value.trim()) run();
    };
    $('tools').append(b);
  }
  if (v.draft) draft.value = v.draft;
  select('');
  if (v.invalid) note(t('broken'), true);
  document.body.dataset.ready = 'true';
  if (v.initialError) note(t(v.initialError), true);
  else if (v.draft && v.submit) run();
}
function show(v) {
  review = v.review ? v : null;
  controls();
  $('library').hidden = true;
  $('panel').hidden = false;
  $('caption').textContent = t(v.review || 'result');
  $('detail').textContent =
    v.review === 'steps'
      ? v.steps.map(name).join(' → ')
      : v.review
        ? t('notice') +
          ' ' +
          v.provider +
          '\n' +
          (v.review === 'route' ? t('routeNotice') : name(v.steps[0]))
        : '';
  $('metadata').hidden = !v.instruction;
  $('metadata').open = false;
  $('metadata').querySelector('summary').textContent = t('details');
  $('metadata').querySelector('pre').textContent =
    (v.instruction || '') + (v.tools ? '\n' + v.tools.map((x) => x.join(' · ')).join('\n') : '');
  $('result').textContent = v.input ?? v.output;
  $('next').hidden = !!review || v.output?.length > draft.maxLength;
  $('next').textContent = t('next');
  $('copy').textContent = t(review ? (v.review === 'steps' ? 'confirm' : 'send') : 'copy');
  $('copy').onclick = () => {
    if (review) {
      const ticket = review.ticket;
      review = null;
      reset();
      request({ op: 'approve', ticket });
      return;
    }
    const range = document.createRange();
    range.selectNodeContents($('result'));
    const sel = getSelection();
    sel.removeAllRanges();
    sel.addRange(range);
    if (document.execCommand('copy')) {
      $('copy').textContent = t('copied');
      sel.removeAllRanges();
    }
  };
  document.querySelector('main').scrollTop = 0;
  if (!review) $('result').focus({ preventScroll: true });
  else $('back').focus({ preventScroll: true });
}
window.receive = (v) => {
  if (v.notice) return note(t(v.notice));
  if (v.type === 'partial') return note(v.text);
  if (v.type === 'level') {
    $('level').style.setProperty('--level', Math.min(1, v.value * 4));
    return;
  }
  if (v.type === 'recording' || v.type === 'decoding')
    return note(t(v.type === 'recording' ? 'listening' : 'decoding'));
  const wasVoice = voice;
  busy = voice = false;
  controls();
  note();
  if (v.catalog) return init(v);
  if (v.error) {
    note(
      t(dict[v.error] ? v.error : wasVoice ? 'microphone' : v.error === 'modelKey' ? 'noModel' : 'invalid'),
      v.error !== 'cancelled',
    );
    draft.focus();
    return;
  }
  if (v.heard !== undefined) {
    let [a, b] = position;
    const text = original.slice(0, a) + v.heard + original.slice(b);
    if (text.length > draft.maxLength) return note(t('tooBig'), true);
    draft.value = text;
    draft.focus();
    draft.setSelectionRange(a + v.heard.length, a + v.heard.length);
    return note(t('heard'));
  }
  if (v.opened) {
    mode = '';
    controls();
    note(t('opened') + ' · ' + name(v.opened));
    return;
  }
  show(v);
};
function listen() {
  if (!model) return note(t('speechModel'), true);
  if (voice || busy) return;
  reset();
  original = draft.value;
  position = [draft.selectionStart, draft.selectionEnd];
  voice = true;
  controls();
  note(t('listening'));
  post({ op: 'listen' });
}
function stopVoice() {
  if (voice) {
    post({ op: 'finish' });
    note(t('decoding'));
  }
}
$('mic').onpointerdown = (e) => {
  if (e.button !== 0) return;
  e.preventDefault();
  $('mic').setPointerCapture(e.pointerId);
  if (voice) {
    stopVoice();
    return;
  }
  held = performance.now();
  listen();
};
$('mic').onpointerup = () => {
  if (held && performance.now() - held > 360) stopVoice();
  held = 0;
};
$('mic').onpointercancel = () => {
  held = 0;
  if (voice) post({ op: 'cancel' });
};
$('mic').onclick = (e) => {
  if (!e.detail) voice ? stopVoice() : listen();
};
$('go').onclick = run;
$('mode').onclick = () => select('');
$('refresh').onclick = () => request({ op: 'refresh' });
$('back').onclick = () => select(mode);
$('next').onclick = () => {
  draft.value = $('result').textContent;
  select('');
};
$('sample').onclick = () => {
  if (!draft.value.trim() || draft.dataset.sample === draft.value) {
    draft.value = [
      ['帮我算一下 (128 + 32) × 0.85', '请帮我整理表格，去掉空行', '36 km/h to m/s'],
      ['(128 + 32) × 0.85', '36 km/h to m/s'],
    ][lang ? 1 : 0][sample++ % (lang ? 2 : 3)];
    draft.dataset.sample = draft.value;
    select('');
    draft.select();
  } else draft.focus();
};
draft.oninput = () => {
  reset();
};
document.onkeydown = (e) => {
  if (e.isComposing || e.keyCode === 229) return;
  if (e.key === 'Escape') {
    if (voice || busy) post({ op: 'cancel' });
    else if (!$('panel').hidden) select(mode);
    else if (mode) select('');
    else post({ op: 'close' });
  } else if (e.key === 'Enter' && e.target === draft && !e.shiftKey) {
    e.preventDefault();
    if (!busy && !review) run();
  } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'm' && !e.repeat) {
    e.preventDefault();
    voice ? stopVoice() : listen();
  }
};
post({ op: 'init' });
