'use strict';
const $ = (id) => document.getElementById(id);
const draft = $('draft'),
  post = (o) => window.ipc.postMessage(JSON.stringify(o));
const dict = Object.fromEntries(
  `
/*LABELS*/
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
  workflow: 'M5 4h5v5H5zM14 15h5v5h-5zM10 6h6v5m-3-3 3 3 3-3M5 13v6h5',
  media: 'M3 5h18v14H3zM3 16l5-5 5 5 3-3 5 5M15 9h1',
  table: 'M11 20H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v5M3 9h18M9 9v11M3 14h8m3 3 2.5 2.5L22 14',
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
  $('skill').title = t('import');
  $('connect').title = t('connect');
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
    b.append(icon(paths[kind] ? kind : 'local'), wrap);
    b.onclick = () => {
      select(item.id);
      if (item.empty || draft.value.trim()) run();
      else note(item.hint || item.description);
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
  $('detail').textContent = [
    v.progress,
    v.detail,
    v.provider ? t('notice') + ' ' + v.provider : '',
    v.review === 'route'
      ? t('routeNotice')
      : (v.steps || []).map((id) => name(id) + ' (' + id + ')').join(' → '),
  ]
    .filter(Boolean)
    .join('\n');
  $('metadata').hidden = !v.instruction;
  $('metadata').open = false;
  $('metadata').querySelector('summary').textContent = t('details');
  $('metadata').querySelector('pre').textContent =
    (v.instruction || '') + (v.tools ? '\n' + v.tools.map((x) => x.join(' · ')).join('\n') : '');
  $('result').textContent = v.input ?? v.output;
  $('next').hidden = !!review || v.output?.length > draft.maxLength;
  $('next').textContent = t('next');
  $('copy').textContent = t(
    review ? (['call', 'route', 'external'].includes(v.review) ? 'send' : 'confirm') : 'copy',
  );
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
  if (v.updated)
    init({
      catalog: v.updated,
      lang: document.documentElement.lang,
      voice: model,
      provider: $('status').textContent,
    });
  if (v.error) {
    note(
      t(dict[v.error] ? v.error : wasVoice ? 'microphone' : v.error === 'modelKey' ? 'noModel' : 'invalid'),
      v.error !== 'cancelled',
    );
    draft.focus();
    return;
  }
  if (v.voiceReady) {
    model = v.voiceReady;
    $('mic').title = t('mic');
    $('mic').setAttribute('aria-label', t('mic'));
    draft.focus();
    return note(t('voiceReady'));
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
  if (!model) return request({ op: 'importVoice' });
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
$('connect').onclick = () => {
  select('');
  if (/^\d{4,5}$/.test(draft.value.trim())) {
    request({ op: 'run', text: 'mcp ' + draft.value.trim() });
  } else {
    note(t('mcpPort'));
    if (!draft.value) draft.value = 'mcp ';
    draft.focus();
  }
};
$('skill').onclick = () => request({ op: 'run', text: 'import skill' });
post({ op: 'init' });
