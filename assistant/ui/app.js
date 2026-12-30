// The host is authoritative. This view owns focus, input and a single page.
// All external strings stay in text nodes or form values.
const $ = (id) => document.getElementById(id),
  cmd = $('command'),
  dlg = $('dialog');
const make = (tag, cls, txt) => {
  const n = document.createElement(tag);
  if (cls) n.className = cls;
  if (txt != null) n.textContent = txt;
  return n;
};
const button = (title, fn, cls = '') => {
  const b = make('button', cls, title);
  b.type = 'button';
  b.onclick = fn;
  return b;
};
function tip(el, title) {
  el.title = title;
  el.setAttribute('aria-label', title);
}
const hide = (id, v = true) => {
  $(id).hidden = !!v;
};
let state = { lang: 0, revision: 0, doc: null, plugins: [] },
  doc = null,
  view = null;
let pending = null,
  delay,
  toastTimer,
  anchor,
  mcpPort = 0,
  online = false,
  pinned = false,
  voice = '',
  dictation = null,
  voiceChoice = '';
let afterEdit = null,
  compositing = false,
  currentCell = null,
  active = null,
  headHint = '',
  savedLabel = '',
  lastType = '';
const post = (value) => window.ipc.postMessage(JSON.stringify(value));
const text = (id, v) => {
  $(id).textContent = v;
};
const keyName = navigator.platform?.startsWith('Mac') ? '⌘' : 'Ctrl';
const labelCount = (n) => (n === 1 ? t('diffOne') : t('diff', n));
function localize() {
  document.documentElement.lang = tags[lang];
  document.querySelectorAll('[data-t]').forEach((el) => {
    el.textContent = t(el.dataset.t);
  });
  document.querySelectorAll('[data-label]').forEach((el) => tip(el, t(el.dataset.label)));
  for (const [id, key] of [
    ['copy', 'S'],
    ['undo', 'Z'],
    ['redo', 'Y'],
  ])
    tip($(id), t(id) + '  ' + keyName + '+' + key);
  hide('excel', !state.excel);
  tip(
    $('mic'),
    state.voice ? t('mic') + '  Alt+M · ' + t('dictationModel', voiceName()) : t('speechModel'),
  );
  tip($('pin'), t(pinned ? 'unpin' : 'pin'));
}
function fit() {
  cmd.style.height = '1px';
  cmd.style.height = Math.max(30, cmd.scrollHeight + 2) + 'px';
  $('send').disabled = !cmd.value.trim() || !!voice || !!pending;
  cmd.placeholder = t(
    state.question
      ? 'questionHint'
      : !doc
        ? 'placeholder'
        : state.insight
          ? answerPlaceholder()
          : !$('suggestions').offsetHeight
            ? 'offlineText'
            : 'readyText',
  );
  text(
    'hint',
    voice
      ? ''
      : headHint ||
          t(
            state.question
              ? 'resumeHint'
              : online
                ? 'onlineHint'
                : cmd.value.trim()
                  ? 'enter'
                  : doc
                    ? 'draftHint'
                    : 'editHint',
          ),
  );
}
function setDraft(s, focus = true) {
  cmd.value = s;
  headHint = '';
  fit();
  if (focus) {
    cmd.focus({ preventScroll: true });
    cmd.setSelectionRange(s.length, s.length);
  }
}
function notify(value, err = false, action = null, keep = false) {
  clearTimeout(toastTimer);
  const node = $('notice');
  node.classList.toggle('error', err);
  $('noticeIcon').replaceChildren(icon(err ? 'warn' : 'check'));
  text('noticeText', value);
  hide('noticeAction', !action);
  $('noticeAction').onclick = null;
  if (action) {
    text('noticeAction', action[0]);
    $('noticeAction').onclick = () => {
      hide('notice');
      action[1]();
    };
  }
  hide('notice', false);
  if (!keep) toastTimer = setTimeout(() => hide('notice'), err || action ? 6500 : 3400);
}
$('dismiss').onclick = () => hide('notice');
function busy(request) {
  pending = request;
  document.body.classList.toggle('working', !!request);
  cmd.readOnly = !!request;
  clearTimeout(delay);
  hide('loading');
  if (request)
    delay = setTimeout(() => {
      hide('loading', false);
      $('stop').hidden = ['copy', 'copyLinked', 'replace', 'open', 'init', 'plugin'].includes(request.kind);
    }, 400);
  fit();
}
function request(kind, args = {}, extra = {}) {
  if (voice || pending) return false;
  closeMenu(false);
  hide('notice');
  const ctx = { kind, args, hadDoc: !!doc, ...extra };
  busy(ctx);
  post({ kind, ...args, revision: state.revision });
  return true;
}
function closeMenu(focus = true) {
  if (!anchor) return;
  const prev = anchor;
  prev.setAttribute('aria-expanded', 'false');
  anchor = null;
  hide('menu');
  $('menu').replaceChildren();
  if (focus && prev.isConnected) prev.focus({ preventScroll: true });
}
function menu(el, items, above = false) {
  if (anchor === el) {
    closeMenu();
    return;
  }
  closeMenu(false);
  hide('notice');
  anchor = el;
  el.setAttribute('aria-expanded', 'true');
  const pop = $('menu');
  pop.replaceChildren();
  for (const entry of items.filter((x) => x !== false)) {
    if (!entry) {
      if (pop.childElementCount) pop.append(make('hr'));
      continue;
    }
    const [key, title, go, shortcut = '', selected = false] = entry;
    const b = button(
      '',
      () => {
        closeMenu(false);
        go?.();
      },
      selected ? 'selected' : '',
    );
    b.disabled = !go;
    b.append(icon(selected ? 'check' : key), make('span', '', title));
    if (shortcut) b.append(make('small', '', shortcut));
    pop.append(b);
  }
  pop.hidden = false;
  pop.style.left = '0';
  pop.style.top = '0';
  const r = el.getBoundingClientRect(),
    w = pop.offsetWidth,
    h = pop.offsetHeight;
  const y = above || r.bottom + 8 + h > innerHeight ? r.top - 6 - h : r.bottom + 6;
  pop.style.left = Math.max(8, Math.min(innerWidth - w - 10, r.left)) + 'px';
  pop.style.top = Math.max(8, Math.min(innerHeight - h - 10, y)) + 'px';
  pop.querySelector('button:enabled')?.focus({ preventScroll: true });
}
$('menu').onkeydown = (e) => {
  if (!['ArrowDown', 'ArrowUp', 'End', 'Home', 'Tab', 'Escape'].includes(e.key)) return;
  e.preventDefault();
  e.stopPropagation();
  if (e.key === 'Escape' || e.key === 'Tab') {
    closeMenu();
    return;
  }
  const options = [...$('menu').querySelectorAll('button:enabled')],
    i = options.indexOf(document.activeElement);
  options[
    e.key === 'Home'
      ? 0
      : e.key === 'End'
        ? options.length - 1
        : (i + (e.key === 'ArrowUp' ? -1 : 1) + options.length) % options.length
  ]?.focus();
};
// A toolbar press commits a cell before it runs the requested action.
document.addEventListener(
  'click',
  (e) => {
    const b = e.target.closest('button');
    if (currentCell && b?.id && !b.disabled) {
      e.preventDefault();
      e.stopImmediatePropagation();
      const id = b.id;
      commitThen(() => $(id)?.click());
    }
  },
  true,
);
document.addEventListener(
  'pointerdown',
  (e) => {
    if (currentCell && e.target.closest('button')?.id && e.button === 0) {
      e.preventDefault();
      e.stopImmediatePropagation();
      return;
    }
    if (anchor && !anchor.contains(e.target) && !$('menu').contains(e.target)) closeMenu(false);
    if (!$('notice').contains(e.target)) hide('notice');
  },
  true,
);
function dialog(title, content, submit, apply, focus, disabled = false) {
  closeMenu(false);
  hide('notice');
  dlg.classList.remove('wide');
  text('dlgTitle', title);
  $('dlgBody').replaceChildren(...content);
  const extra = $('dlgActions');
  const ok = button(
    submit || t('done'),
    () => {
      if (apply && apply() === false) return;
      dlg.close();
    },
    'primary',
  );
  ok.disabled = disabled;
  const cancel = button(t('cancel'), () => dlg.close());
  extra.replaceChildren(...(submit ? [cancel, ok] : [ok]));
  if (!dlg.open) {
    post({ kind: 'modal', open: true });
    dlg.showModal();
  }
  $('dlgBody').scrollTop = 0;
  (focus || (!submit ? ok : cancel)).focus();
  return ok;
}
let needsDismiss = false;
dlg.addEventListener('close', () => {
  if (dlg.open) return;
  post({ kind: 'modal', open: false });
  $('dlgBody').replaceChildren();
  $('dlgActions').replaceChildren();
  text('dlgTitle', '');
  if (needsDismiss && !pending) request('dismiss');
  needsDismiss = false;
});
$('closeDialog').onclick = () => dlg.close();
dlg.addEventListener('click', (e) => {
  if (e.target === dlg) {
    const r = dlg.getBoundingClientRect();
    if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) dlg.close();
  }
});
function fieldLabel(title, el) {
  const l = make('label');
  l.append(make('span', '', title), el);
  return l;
}
function pickerDialog(title, content, focus) {
  dialog(title, content, null, null, focus);
  // The file row is the action. A primary Done button here made it look as
  // though it would select the first file while it really closed the picker.
  $('dlgActions').replaceChildren(button(t('cancel'), () => dlg.close()));
}
function help() {
  dialog(t('guide'), [
    make('p', '', t('help1')),
    make('p', '', t('help2')),
    make('p', '', t('help3')),
    make('p', '', t('formulaHint')),
    make('div', 'example', t('sampleCommands')),
    make('p', '', t('deskHelp')),
    make('p', '', t('voiceSave')),
    make('div', 'review', t('shortcuts').replaceAll('Ctrl', keyName)),
    make('small', '', 'SenseVoiceSmall · FunAudioLLM / Alibaba Group · sherpa-onnx'),
  ]);
}
function paste() {
  const box = make('textarea');
  box.placeholder = t('pasteHint');
  box.maxLength = 400000;
  const ok = dialog(
    t('pasteLabel'),
    [box],
    t('load'),
    () => request('paste', { table: box.value }),
    box,
    true,
  );
  box.oninput = () => (ok.disabled = !box.value.trim());
  box.onkeydown = (e) => {
    if (e.key === 'Enter' && (e.ctrlKey || e.metaKey) && !e.isComposing) {
      e.preventDefault();
      ok.click();
    }
  };
}
function setup() {
  $('stopQuestion').onclick = () => request('cancelQuestion');
  $('fileMenu').onclick = () =>
    menu($('fileMenu'), [
      ['folder', t('open'), () => request('open'), keyName + '+O'],
      ['sheet', t('desktop'), () => request('desktopFiles', { command: '' }), keyName + '+Shift+D'],
      state.excel && ['sheet', t('excel'), () => request('excelWindows'), keyName + '+Shift+O'],
      ['paste', t('paste'), paste, keyName + '+V'],
      ['play', t('demo'), () => request('demo')],
      ['lookup', t('lookupDemo'), () => request('lookupDemo')],
      doc && ['table', t('header'), changeHeader],
      doc && ['x', t('close'), () => request('close')],
    ]);
  $('open').onclick = () => request('open');
  $('demo').onclick = () => request('demo');
  $('analyzeDemo').onclick = () => request('demo', {}, { example: 'tryRanking' });
  $('shipDemo').onclick = () => request('demo', {}, { example: 'tryShipping' });
  $('lookupDemo').onclick = () => request('lookupDemo');
  $('paste').onclick = paste;
  $('excel').onclick = () => request('excelWindows');
  $('copy').onclick = () => request('copy');
  $('saveMenu').onclick = () =>
    menu($('saveMenu'), [
      ['save', t('copy'), () => request('copy'), keyName + '+S'],
      !!doc?.formulaColumns && ['formula', t('copyLinked'), () => request('copyLinked')],
      ['compare', t('review'), doc?.changed ? review : null],
      ['change', t('replace'), doc?.canReplace && doc.changed ? () => request('replace') : null],
    ]);
  $('undo').onclick = () => request('undo');
  $('redo').onclick = () => request('redo');
  $('more').onclick = () =>
    menu($('more'), [
      [
        'language',
        t('language'),
        () =>
          menu(
            $('more'),
            languages.map((l, i) => [
              'language',
              l,
              () => request('language', { lang: i }),
              '',
              lang === i,
            ]),
          ),
        languages[lang],
      ],
      ['extension', t('extensions'), extensions],
      state.voice && ['mic', t('dictation'), () => dictationMenu($('more')), voiceName()],
      ['pin', t(pinned ? 'unpin' : 'pin'), () => post({ kind: 'pin' }), '', pinned],
      ['help', t('guide'), help, 'F1'],
    ]);
  $('pin').onclick = () => post({ kind: 'pin' });
  $('model').onclick = () =>
    menu(
      $('model'),
      [
        ['local', t('local'), () => setMode(false), '', !online],
        ['online', t('online'), () => setMode(true), '', online && !mcpPort],
        ['extension', t('mcp'), localService, '', !!mcpPort],
      ],
      true,
    );
  $('sheetSelect').onclick = () =>
    menu(
      $('sheetSelect'),
      doc.sheets.map((v, i) => [
        'sheet',
        v.name,
        () => request('sheet', { index: i }),
        v.changed ? labelCount(v.changed) : '',
        i === doc.sheet,
      ]),
      true,
    );
  $('diff').onclick = () => request('page', { start: 0, changes: !doc.changesOnly });
  $('previous').onclick = () =>
    request('page', { start: Math.max(0, view.start - view.pageSize), changes: doc.changesOnly });
  $('next').onclick = () =>
    request('page', { start: view.start + view.pageSize, changes: doc.changesOnly });
  $('stop').onclick = () => post({ kind: 'cancel' });
  $('activityText').onclick = review;
  $('actions').onclick = actions;
  $('send').onclick = submit;
  $('command').oncompositionstart = () => {
    compositing = true;
  };
  $('command').oncompositionend = () => {
    compositing = false;
    fit();
  };
  cmd.oninput = () => {
    if (!$('noticeAction').hidden) hide('notice');
    headHint = '';
    fit();
  };
  cmd.onkeydown = (e) => {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing && !compositing && e.keyCode !== 229) {
      e.preventDefault();
      submit();
    }
  };
  window.addEventListener('resize', () => {
    closeMenu(false);
    fit();
  });
  window.addEventListener('focus', () => post({ kind: 'active', focused: true }));
  window.addEventListener('blur', () => {
    post({ kind: 'active', focused: false });
    closeMenu(false);
    if (voice === 'listening' || voice === 'starting') cancelVoice();
  });
}
function setMode(useAI) {
  if (useAI && !state.provider) {
    notify(t('noModel'), true);
    return;
  }
  online = useAI;
  mcpPort = 0;
  showMode();
  fit();
  cmd.focus();
}
function localService() {
  const field = make('input');
  field.inputMode = 'numeric';
  field.maxLength = 5;
  field.value = mcpPort ? String(mcpPort) : '';
  field.placeholder = '8000';
  const url = make('div', 'example');
  const ok = dialog(
    t('mcpPrompt'),
    [make('p', '', t('mcpDescription')), fieldLabel(t('mcpPortLabel'), field), url],
    t('done'),
    () => {
      mcpPort = Number(field.value);
      online = true;
      showMode();
      fit();
    },
    field,
  );
  field.oninput = () => {
    ok.disabled =
      !/^[1-9]\d{3,4}$/.test(field.value) || Number(field.value) < 1024 || Number(field.value) > 65535;
    url.textContent =
      field.value && ok.disabled ? t('mcpPort') : 'http://127.0.0.1:' + (field.value || '…') + '/mcp';
  };
  field.oninput();
}
function showMode() {
  // Numeric replies are resolved against the pending local plan. They do
  // not open a second connection or send the answer back to the planner.
  const remote = online && !state.question;
  const name = !remote ? t('local') : mcpPort ? 'MCP · ' + mcpPort : state.provider || t('online');
  text('modeName', name);
  $('modelIcon').replaceChildren(icon(remote ? 'online' : 'local'));
  $('model').classList.toggle('online', remote);
  tip($('model'), name);
}
function submit() {
  if (compositing || pending || !cmd.value.trim() || voice) return;
  if (state.question) {
    request('answer', { command: cmd.value.trim() });
    return;
  }
  if (
    /^(?:(?:请|请你|你|轻划|打开|帮我|替我|处理|把|将|看一下|看看|看下|检查|在|给我|[，, ])*(?:桌面|デスクトップ|바탕\s*화면)|(?:please )?(?:open |use |check )?(?:(?:the |a )?(?:sheet|table|spreadsheet|file) on )?(?:the |my )?desktop\b)/iu.test(
      cmd.value.trim(),
    )
  ) {
    request('desktopFiles', { command: cmd.value.trim() }, { spokenFile: true });
    return;
  }
  if (!doc) {
    const route =
      state.excel &&
      /(Excel|当前(?:的)?表|这张表|这个表|当前工作簿|이 표|この表|current sheet)/i.test(cmd.value)
        ? 'excelWindows'
        : 'open';
    request(route, {}, { returnToInput: true });
    return;
  }
  const command = cmd.value.trim();
  if (online && !mcpPort && state.insight?.type === 'clarify') {
    const q = state.insight;
    request('share', { command: t('askContext', q.original, q.prompt, command) });
  } else if (online && mcpPort) request('share', { command, port: mcpPort });
  else
    request(online ? 'share' : 'local', {
      command,
      focus: active?.isConnected ? active.dataset.address : undefined,
    });
}
function openShare(extra) {
  const q = extra.payload;
  const data = [
    make('strong', '', extra.share),
    make('p', '', t(extra.mcp ? 'mcpNote' : 'shareNote')),
    make('div', 'review', q.instruction),
    make('div', 'example', t('row', q.headerRow) + '  ·  ' + q.headers.join(' / ')),
  ];
  if (q.operators.length)
    data.push(
      make(
        'small',
        '',
        q.operators
          .map((v) => v.id + ' · ' + v.title + (v.kind === 'skill' ? '' : ' → ' + v.suggestedOutput))
          .join(' / '),
      ),
    );
  const raw = make('details', 'past');
  raw.append(make('summary', '', t('sentFields')), make('div', 'review', JSON.stringify(q, null, 2)));
  data.push(raw);
  dialog(t(extra.mcp ? 'mcpShare' : 'share'), data, t('sendOnce'), () => request('confirmPlan'));
}

function colName(s) {
  const col = view?.cols.find((c) => '@' + c.key === s);
  return col?.name || s || t('allColumns');
}
function symbol(op) {
  return (
    {
      calculate: 'formula',
      extension: 'extension',
      shipping: 'formula',
      duplicates: 'duplicates',
      lookup: 'lookup',
      trim: 'trim',
      fill: 'fill',
      replace: 'change',
    }[op] || 'edit'
  );
}
function expressionTitle(formula) {
  // Keep operators inside a bracketed field name untouched.
  return formula
    .replace(/\[([^\]]+)\]|\s*([*/+-])\s*/gu, (_, name, op) =>
      name ? colName(name) : ' ' + ({ '*': '×', '/': '÷', '-': '−' }[op] || op) + ' ',
    )
    .trim();
}
function stepTitle(s) {
  const c = colName(s.column);
  if (s.op === 'calculate') return c + ' = ' + expressionTitle(s.expression);
  if (s.op === 'shipping')
    return c + '  ' + s.base + '   ·   ' + expressionTitle(s.expression) + ' ≥ ' + s.threshold + ' → 0';
  if (s.op === 'extension') return s.id + '   ' + s.inputs.map(colName).join(', ') + ' → ' + c;
  if (s.op === 'lookup') return t('lookup') + '  ' + s.sheet + ' · ' + s.key + ' → ' + s.columns.join(', ');
  if (s.op === 'duplicates') return t('duplicates') + '   ' + colName(s.source) + ' → ' + c;
  if (s.op === 'replace') return c + '   ' + s.from + ' → ' + (s.to || t('emptyCell'));
  if (s.op === 'match')
    return colName(s.key) + ' = ' + s.equals + '   ·   ' + c + ' → ' + (s.value || t('emptyCell'));
  if (s.op === 'set') return t('row', s.row) + '  ' + c + ' → ' + (s.value || t('emptyCell'));
  return t(s.op) + '   ' + c + (s.value ? ' → ' + s.value : '');
}
function stepItem(s) {
  const item = make('div', 'step');
  item.append(icon(symbol(s.op)), make('span', '', stepTitle(s)));
  return item;
}
function visibleValue(v) {
  return v
    ? v.replace(/^\s+|\s+$/gu, (w) => w.replaceAll(' ', '·').replaceAll('\t', '⇥').replaceAll('\n', '↵'))
    : t('emptyCell');
}
function review() {
  if (view) request('review', { start: 0 });
}
function reviewPage(data) {
  const stats = make('div', 'diffStats');
  const caption = make('strong', '', doc.sheets[doc.sheet].name + '   ·   ' + labelCount(data.count));
  stats.append(caption);
  const nodes = [stats];
  if (data.count) {
    if (data.count > data.pageSize) {
      const turn = (forward) => {
        const b = button(
          '',
          () => request('review', { start: data.start + (forward ? 1 : -1) * data.pageSize }),
          'icon',
        );
        tip(b, t(forward ? 'next' : 'prev'));
        b.append(icon(forward ? 'right' : 'left'));
        b.disabled = forward ? data.start + data.pageSize >= data.count : data.start === 0;
        return b;
      };
      stats.append(
        turn(false),
        make('small', '', data.start + 1 + '–' + (data.start + data.lines.length)),
        turn(true),
      );
    }
    const group = make('div', 'diffList');
    const heading = make('div', 'changeLine diffHead');
    heading.append(
      make('span', '', t('location')),
      make('span', '', t('before')),
      make('span'),
      make('span', '', t('after')),
    );
    group.append(heading);
    for (const row of data.lines) {
      const b = button(
        '',
        () => {
          dlg.close();
          request(
            'page',
            { start: row.index, changes: false },
            row.header ? { highlight: row.column } : { after: row.address },
          );
        },
        'changeLine',
      );
      const name = make('span', 'changeAt', row.address);
      name.append(make('small', '', row.name));
      const value = (v, cls) => make('span', v ? cls : 'emptyValue', visibleValue(v));
      b.append(name, value(row.before, 'oldValue'), icon('right'), value(row.after, 'newValue'));
      tip(
        b,
        t('goTo', row.address) +
          ' · ' +
          row.name +
          '\n' +
          visibleValue(row.before) +
          ' → ' +
          visibleValue(row.after),
      );
      group.append(b);
    }
    nodes.push(group);
  }
  if (view.steps.length)
    nodes.push(make('small', '', t(view.correction ? 'corrected' : 'steps')), ...view.steps.map(stepItem));
  if (view.rules.length)
    nodes.push(make('small', '', t('rules')), ...view.rules.map(stepItem), make('p', '', t('stepHelp')));
  if (data.earlier.length) {
    const past = make('details', 'past'),
      body = make('div');
    past.append(make('summary', '', t('earlier')), body);
    for (const group of data.earlier) body.append(...group.map(stepItem));
    nodes.push(past);
  }
  if (view.hidden) nodes.push(make('small', '', t('hidden')));
  if (view.locked) nodes.push(make('small', '', t('locked')));
  if (view.cached) nodes.push(make('small', '', t('cachedHint')));
  for (const [i, s] of doc.sheets.entries())
    if (i !== doc.sheet && s.changed) {
      nodes.push(
        button(
          s.name + ' · ' + labelCount(s.changed),
          () => {
            dlg.close();
            request('sheet', { index: i }, { review: true });
          },
          'link',
        ),
      );
    }
  dialog(
    t('review'),
    nodes,
    data.count ? t(doc.changesOnly ? 'all' : 'diffOn') : null,
    data.count ? () => request('page', { start: 0, changes: !doc.changesOnly }) : null,
  );
  dlg.classList.add('wide');
  $('dlgBody').scrollTop = 0;
}
function extensions() {
  if (doc?.sample) request('examples');
  else showExtensions([]);
}
function runExtension(item) {
  if (item.kind === 'wasm') editStep('extension', item);
  else request('pluginStep', { id: item.id });
}
function showExtensions(examples) {
  const body = [make('p', '', t('aboutExt'))];
  for (const item of state.plugins) {
    const row = make('div', 'row');
    row.append(
      icon('extension'),
      make('span', '', item.title),
      button(
        t('remove'),
        () => {
          dlg.close();
          request('removePlugin', { id: item.id });
        },
        'danger',
      ),
    );
    body.push(row);
  }
  const choices = examples
    .map((item, index) => ({ item, index }))
    .filter(({ item }) => !state.plugins.some((p) => p.id === item.id));
  if (choices.length) body.push(make('small', '', t('sampleTools')));
  for (const { item, index } of choices) {
    const b = button(
      '',
      () => {
        if (request('chooseExample', { index })) dlg.close();
      },
      'exampleTool',
    );
    b.dataset.kind = item.kind;
    const details = make('div');
    details.append(make('strong', '', item.title), make('small', '', t(item.kind) + ' · ' + item.id));
    b.append(icon('extension'), details, icon('right'));
    body.push(b);
  }
  dialog(t('extensions'), body, t('addExt'), () => request('plugin'));
}
function approve(item) {
  const body = [
    make('strong', '', item.title),
    make('small', '', item.id + ' · ' + t(item.kind)),
    ...item.steps.map(stepItem),
    make('p', '', t('extNote')),
  ];
  dialog(t('reviewExt'), body, t('addExt'), () => request('acceptPlugin'));
}
function changeHeader() {
  if (!view) return;
  if (view.changed) {
    notify(t('dirty'), true);
    return;
  }
  request('headerChoices');
}
function headerPicker(rows) {
  if (!rows.length) return notify(t('noRows'), true);
  const sel = make('select'),
    preview = make('div', 'headerPreview');
  for (const { row, fields } of rows) {
    const hint = fields
      .slice(0, 3)
      .map((f) => f.text)
      .join('  ·  ');
    sel.add(
      new Option(t('row', row) + (hint ? '    ' + hint : ''), String(row), false, row === view.header),
    );
  }
  preview.setAttribute('aria-live', 'polite');
  sel.onchange = () => {
    const fields = rows[sel.selectedIndex].fields;
    preview.replaceChildren(
      ...fields.map(({ key, text }) => {
        const chip = make('span');
        chip.append(make('small', '', key), document.createTextNode(text));
        return chip;
      }),
    );
    preview.hidden = !fields.length;
  };
  sel.onchange();
  dialog(
    t('header'),
    [fieldLabel(t('firstRows'), sel), preview],
    t('done'),
    () => {
      if (Number(sel.value) !== view.header) return request('header', { row: Number(sel.value) });
    },
    sel,
  );
}
function chooseEncoding(options, ctx) {
  const sel = make('select'),
    sample = make('div', 'example');
  for (const o of options) sel.add(new Option(o.label, String(o.id)));
  sel.onchange = () => (sample.textContent = options[sel.selectedIndex].preview);
  sel.onchange();
  dialog(
    t('encoding'),
    [make('p', '', t('encodingHelp')), fieldLabel(t('encoding'), sel), sample],
    t('load'),
    () =>
      request(
        'chooseEncoding',
        { index: Number(sel.value) },
        { returnToInput: ctx.returnToInput, nextDraft: ctx.nextDraft },
      ),
    sel,
  );
}
function chooseDesktop(files, ctx, taskHint) {
  const matched = files.some((f) => f.matched);
  const task = make('input');
  task.maxLength = 1400;
  task.value = matched ? files[0].task || '' : ctx.spokenFile ? taskHint || '' : cmd.value;
  const note = t(
    !files.length
      ? 'noDesktopFiles'
      : ctx.spokenFile && !matched
        ? task.value
          ? 'deskKeep'
          : 'deskNone'
        : 'deskPick',
  );
  const opts = files.map((file, index) => {
    const entry = button(
      '',
      () =>
        request(
          'desktopRead',
          { index },
          { nextDraft: task.value, returnToInput: !!task.value.trim() && !online },
        ),
      'excelOption',
    );
    entry.addEventListener('click', () => {
      if (pending) dlg.close();
    });
    entry.append(icon('sheet'), make('span', '', file.name), icon('right'));
    return entry;
  });
  const manual = button(
    t('open'),
    () => {
      if (request('open', {}, { nextDraft: task.value, returnToInput: !!task.value.trim() && !online }))
        dlg.close();
    },
    'link',
  );
  pickerDialog(
    t('desktop'),
    [make('p', '', note), fieldLabel(t(online ? 'deskTask' : 'deskApply'), task), ...opts, manual],
    opts[0] || manual,
  );
}
function chooseExcel(titles, ctx) {
  const options = titles.map((title, index) => {
    const b = button(
      '',
      () => {
        dlg.close();
        request('excelRead', { index }, { returnToInput: ctx.returnToInput });
      },
      'excelOption',
    );
    b.append(icon('sheet'), make('span', '', title), icon('right'));
    return b;
  });
  pickerDialog(t('fromExcel'), [make('p', '', t('excelNote')), ...options], options[0]);
}
function pickLookup() {
  if (pending) return;
  if (dlg.open) dlg.close();
  request('lookupSources');
}
function setupLookup(sheets, preset) {
  const source = make('select');
  const key = make('select');
  const list = make('fieldset', 'lookupFields');
  const checkboxes = () => Array.from(list.querySelectorAll('input:checked'));
  const sourceField = fieldLabel(t('lookupSheet'), source);
  const keyField = fieldLabel(t('lookupMatch'), key);
  const checked = () => checkboxes().map((c) => c.value);
  const go = dialog(
    t('lookup'),
    [make('p', '', t('lookupIntro')), sourceField, keyField, list],
    t('lookupPreview'),
    () =>
      request('step', { step: { op: 'lookup', sheet: source.value, key: key.value, columns: checked() } }),
    source,
    true,
  );
  function update() {
    const n = checkboxes().length;
    go.disabled = !key.value || n < 1 || n > 8;
    for (const input of list.querySelectorAll('input')) input.disabled = !input.checked && n >= 8;
  }
  const fields = () => sheets.find((s) => s.name === source.value)?.fields || [];
  function updateFields() {
    list.replaceChildren(make('legend', '', t('lookupFields')));
    const available = fields().filter((f) => f.name !== key.value && f.blanks);
    keyField.hidden = !fields().length;
    list.hidden = !key.value;
    for (const f of available) {
      const label = make('label', 'lookupCheck');
      const box = make('input');
      box.type = 'checkbox';
      box.value = f.name;
      box.checked = preset
        ? preset.columns.some((c) => c.toLowerCase() === f.name.toLowerCase())
        : available.length <= 8;
      box.onchange = update;
      label.append(box, make('span', '', f.name), make('small', '', t('blanks', f.blanks)));
      list.append(label);
    }
    if (available.length > 8) list.append(make('small', '', t('lookupLimit')));
    update();
  }
  function updateKeys() {
    const choices = fields().filter((f) => fields().some((other) => other.name !== f.name && other.blanks));
    const candidates = choices.filter((f) =>
      /(?:^id$|^sku$|(?:\s|_)id$|code$|编号$|单号$|货号$|编码$|コード$|番号$|品番$|번호$|코드$)/iu.test(
        f.name,
      ),
    );
    const preferred =
      choices.find((f) => f.name.toLowerCase() === preset?.key?.toLowerCase()) ||
      (candidates.length === 1 ? candidates[0] : choices.find((f) => !f.blanks));
    key.replaceChildren();
    for (const f of choices) key.add(new Option(f.name, f.name, false, f === preferred));
    updateFields();
  }
  if (sheets.length > 1) source.add(new Option(t('lookupPick'), ''));
  for (const s of sheets) source.add(new Option(s.name, s.name));
  source.onchange = updateKeys;
  key.onchange = updateFields;
  updateKeys();
}
function reviewLookup(data, focus) {
  const path = t('lookupPath', data.sheet, data.field, data.target);
  const text =
    t('lookupKept', data.kept) + (data.recalculated ? ' ' + t('lookupCalculated', data.recalculated) : '');
  const bar = make('div', 'lookupBar');
  const tabs = make('div', 'lookupTabs');
  const page = (skipped, start, anchor) =>
    request('lookupPage', { skipped, start }, { restoreLookupFocus: anchor });
  for (const skipped of [false, true]) {
    const name = skipped ? 'skipped' : 'found';
    const count = skipped ? data.deferred : data.fill;
    const b = button(t(skipped ? 'lookupSkipped' : 'lookupFound', count), () => page(skipped, 0, name));
    b.dataset.target = name;
    b.setAttribute('aria-pressed', String(skipped === data.skipped));
    b.disabled = !count;
    tabs.append(b);
  }
  bar.append(tabs);
  if (data.total > data.size) {
    const turn = (forward) => {
      const name = forward ? 'next' : 'prev';
      const b = button(
        '',
        () => page(data.skipped, data.start + (forward ? 1 : -1) * data.size, name),
        'icon',
      );
      b.dataset.target = name;
      b.append(icon(forward ? 'right' : 'left'));
      tip(b, t(name));
      b.disabled = forward ? data.start + data.size >= data.total : data.start === 0;
      return b;
    };
    const count = make(
      'small',
      '',
      Math.floor(data.start / data.size + 1) + ' / ' + Math.ceil(data.total / data.size),
    );
    count.setAttribute('aria-live', 'polite');
    const group = make('div', 'lookupNav');
    group.append(turn(false), count, turn(true));
    bar.append(group);
  }
  const results = make('div', 'diffList lookupList' + (data.skipped ? ' skip' : ''));
  results.setAttribute('role', 'table');
  results.setAttribute('aria-label', path);
  const head = make('div', 'lookupLine diffHead');
  head.setAttribute('role', 'row');
  for (const title of [
    t('location'),
    data.field,
    ...(data.skipped ? [t('lookupWhy')] : [t('lookupValue'), t('lookupOrigin')]),
  ]) {
    const col = make('span', '', title);
    col.setAttribute('role', 'columnheader');
    head.append(col);
  }
  results.append(head);
  for (const line of data.lines) {
    const row = make('div', 'lookupLine');
    row.setAttribute('role', 'row');
    const loc = make('span', 'changeAt', line.cell);
    loc.append(make('small', '', line.field));
    loc.title = line.cell + ' · ' + line.field;
    row.append(loc, make('span', '', line.key ?? '—'));
    if (line.reason) row.append(make('span', 'lookupWhy', t(line.reason)));
    else row.append(make('span', 'newValue', line.value), make('span', 'origin', line.source));
    for (const cell of row.children) cell.setAttribute('role', 'cell');
    results.append(row);
  }
  const selected =
    bar.querySelector('[data-target="' + focus + '"]:enabled') ||
    (focus ? bar.querySelector('[aria-pressed="true"]') : null);
  dialog(
    t('lookupReview'),
    [make('strong', 'lookupTitle', path), make('p', 'lookupNote', text), bar, results],
    data.fill ? t('lookupCommit', data.fill) : null,
    data.fill ? () => request('confirmLookup') : null,
    selected,
  );
  dlg.classList.add('wide');
}
function columnReport() {
  const list = colSelect(false, active?.dataset?.col ? '@' + active.dataset.col : null);
  dialog(
    t('aggregate'),
    [fieldLabel(t('chooseColumn'), list)],
    t('aggregate'),
    () => request('local', { command: 'sum ' + list.value }, { keepInput: true }),
    list,
  );
}
function report(data) {
  const title = data.single
    ? t('statsTitle', data.items[0]?.name || data.items[0]?.key)
    : t('inspectTitle', data.rows);
  const nodes = [];
  let any = false;
  for (const col of data.items) {
    if (col.blanks || col.spaces) any = true;
    if (data.single && col.stats) {
      const dl = make('dl', 'summary');
      for (const field of ['sum', 'average', 'min', 'max']) {
        dl.append(make('dt', '', t(field)), make('dd', '', col.stats[field]));
      }
      nodes.push(dl);
    }
    const meta = [];
    if (data.single) meta.push(t('numericRows', col.count));
    for (const [k, code] of [
      ['blanks', 'blanks'],
      ['spaces', 'edges'],
      ['locked', 'skipped'],
      ['other', 'nonNumbers'],
    ]) {
      if (col[k]) meta.push(t(code, col[k]));
    }
    const row = make('div', 'issue');
    const detail = make('div');
    if (!data.single) detail.append(make('strong', '', col.key + '　' + col.name));
    detail.append(make('p', '', meta.join('   ·   ')));
    row.append(detail);
    if (!view.locked && !data.single && (col.spaces || col.blanks)) {
      const fix = make('div', 'fixes');
      for (const op of [...(col.spaces ? ['trim'] : []), ...(col.blanks ? ['fill'] : [])]) {
        const b = button(t(op), () => editStep(op, null, '@' + col.key), 'link');
        tip(b, t(op) + ' · ' + col.key + ' ' + col.name);
        fix.append(b);
      }
      detail.append(fix);
    }
    if (col.first) {
      const first = button(
        col.first.cell,
        () => {
          dlg.close();
          request('page', { start: col.first.index, changes: false }, { after: col.first.cell });
        },
        'link',
      );
      first.append(icon('right'));
      tip(first, t('goTo', col.first.cell));
      row.append(first);
    }
    nodes.push(row);
  }
  if (!view.locked && !data.single && doc.canMatch && data.items.some((c) => c.blanks)) {
    const fill = button('', pickLookup, 'lookupLink');
    fill.append(icon('lookup'), make('span', '', t('lookup')), icon('right'));
    nodes.unshift(fill);
  }
  if (data.single) nodes.push(make('small', '', t('statsNote')));
  else if (!any) nodes.unshift(make('p', '', t('clean')));
  if (view.hidden) nodes.push(make('small', '', t('hidden')));
  dialog(title, nodes);
}
function actions() {
  const items = doc
    ? [
        ['table', t('inspect'), () => request('local', { command: t('inspect') }, { keepInput: true })],
        ['formula', t('aggregate'), columnReport],
        null,
        ['trim', t('trim'), () => editStep('trim')],
        ['fill', t('fill'), () => editStep('fill')],
        doc.canMatch && !view.locked && ['lookup', t('lookup'), pickLookup],
        ['formula', t('calculate'), () => editStep('calculate')],
        ['change', t('substitute'), () => editStep('replace')],
        ['duplicates', t('duplicates'), () => editStep('duplicates')],
        ...state.plugins.map((p) => ['extension', p.title, () => runExtension(p)]),
        null,
      ]
    : [
        ['folder', t('open'), () => request('open')],
        ['paste', t('paste'), paste],
        ['play', t('demo'), () => request('demo')],
        ['lookup', t('lookupDemo'), () => request('lookupDemo')],
        null,
      ];
  menu(
    $('actions'),
    [...items, ['extension', t('extensions'), extensions], ['help', t('guide'), help]],
    true,
  );
}
function colSelect(all = false, choice = null) {
  const sel = make('select');
  if (all) sel.add(new Option(t('allColumns'), ''));
  for (const c of view.cols) {
    const selected = choice === c.name || choice === '@' + c.key;
    sel.add(new Option(c.key + '　' + c.name, '@' + c.key, false, selected));
  }
  return sel;
}
function editStep(op, plugin, selected = null) {
  const data = [],
    spec = plugin?.steps[0];
  const plain = (title, value = '') => {
    const q = make('input');
    q.value = value;
    q.maxLength = 160;
    data.push(fieldLabel(t(title), q));
    return q;
  };
  const col = colSelect(op === 'trim', selected);
  const v = { op };
  let focus = col,
    build = () => true;
  if (op === 'calculate' || op === 'extension') {
    const dst = plain('targetColumn', spec?.column || t('calcCol'));
    focus = dst;
    if (op === 'calculate') {
      const expression = plain('expression');
      expression.maxLength = 500;
      const picker = make('div', 'pickers');
      for (const c of view.cols) {
        const b = button(
          c.name || c.key,
          () => {
            expression.setRangeText(
              '[@' + c.key + ']',
              expression.selectionStart,
              expression.selectionEnd,
              'end',
            );
            expression.focus();
          },
          'border',
        );
        tip(b, c.name || c.key);
        picker.append(b);
      }
      data.push(picker, make('small', '', t('mathNote')));
      build = () => {
        v.column = dst.value.trim();
        v.expression = expression.value.trim();
        return v.column && v.expression;
      };
    } else {
      const inputs = spec.inputs.map((name) => {
        const s = colSelect(false, name);
        data.push(fieldLabel(name, s));
        return s;
      });
      build = () => {
        v.id = spec.id;
        v.column = dst.value.trim();
        v.inputs = inputs.map((i) => i.value);
        return v.column;
      };
    }
  } else {
    data.push(fieldLabel(t('chooseColumn'), col));
    if (op === 'trim')
      build = () => {
        if (col.value) v.column = col.value;
        return true;
      };
    if (op === 'fill') {
      const val = plain('value');
      const relevant = view.cols.find((c) => /^(?:运费|shipping|送料|배송비)$/i.test(c.name));
      if (relevant && !selected) col.value = '@' + relevant.key;
      if (selected) focus = val;
      build = () => {
        v.column = col.value;
        v.value = val.value;
        return v.value.trim();
      };
    }
    if (op === 'replace') {
      const from = plain('from'),
        to = plain('to');
      build = () => {
        v.column = col.value;
        v.from = from.value;
        v.to = to.value;
        return v.from;
      };
    }
    if (op === 'duplicates') {
      const out = plain('targetColumn', t('dupCol'));
      build = () => {
        v.column = out.value.trim();
        v.source = col.value;
        v.label = t('dupLabel');
        return v.column;
      };
    }
  }
  const go = dialog(
    plugin?.title || t(op === 'replace' ? 'substitute' : op),
    data,
    t('preview'),
    () => (build() ? request('step', { step: v }) : false),
    focus,
    !build(),
  );
  const update = () => (go.disabled = !build());
  data.forEach((el) => el.addEventListener('input', update));
  $('dlgBody')
    .querySelectorAll('.pickers button')
    .forEach((btn) => btn.addEventListener('click', update));
}
function resetSelection() {
  active?.classList.remove('current');
  active = null;
  $('grid').querySelector('.activeCol')?.classList.remove('activeCol');
}
function describeCell(td) {
  const c = td._value;
  if (c.cached) {
    activity();
    text('activityTitle', td.dataset.address + '   ·   ' + t('cachedHint'));
    tip($('activityText'), t('cachedHint'));
    $('activityIcon').replaceChildren(icon('formula'));
    return;
  }
  if (c.before != null) {
    text(
      'activityTitle',
      td.dataset.address + '   ·   ' + visibleValue(c.before) + '   →   ' + visibleValue(c.text),
    );
    $('activityIcon').replaceChildren(icon('compare'));
    return;
  }
  activity();
}
function focusCell(td) {
  if (!td) return;
  resetSelection();
  active = td;
  td.classList.add('current');
  $('grid').tHead.rows[0].cells[td.cellIndex].classList.add('activeCol');
  $('grid')
    .querySelectorAll('td[tabindex="0"]')
    .forEach((c) => (c.tabIndex = -1));
  td.tabIndex = 0;
  describeCell(td);
  if (state.insight?.type === 'query') reflectSelection();
}
function moveFrom(td, dx, dy, wrap = false) {
  let r = td.parentElement.sectionRowIndex + dy,
    c = td.cellIndex + dx;
  if (wrap && c > view.cols.length) {
    c = 1;
    r++;
  }
  if (wrap && c < 1) {
    c = view.cols.length;
    r--;
  }
  const dest = $('grid').tBodies[0]?.rows[r]?.cells[c];
  return dest?.tagName === 'TD' ? dest : null;
}
function editCell(td, initial) {
  if (pending || voice || currentCell) return;
  if (td._value.locked) {
    notify(
      t(td._value.cached ? 'cachedHint' : view.cols[td.cellIndex - 1].computed ? 'computed' : 'locked'),
      true,
    );
    return;
  }
  const input = make('input');
  input.type = 'text';
  input.maxLength = 4000;
  if (td._value.text.includes('\n') || td._value.text.includes('\r')) {
    notify(t('multiline'), true);
    return;
  }
  input.value = initial == null ? td._value.text : initial;
  input.setAttribute('aria-label', td.dataset.address);
  currentCell = td;
  td.replaceChildren(input);
  input.focus();
  if (initial == null) input.select();
  let saved = false;
  input.oninput = () => post({ kind: 'editing', dirty: input.value !== td._value.text });
  if (initial != null) input.oninput();
  input._complete = () => finish(false, null, true);
  function finish(cancel, next, blur = false) {
    if (saved) return;
    saved = true;
    currentCell = null;
    const v = input.value;
    td.textContent = td._value.text;
    post({ kind: 'editing', dirty: false });
    if (cancel || v === td._value.text) {
      if (!blur) (next || td).focus({ preventScroll: true });
      return;
    }
    const step = { op: 'set', column: '@' + td.dataset.col, row: Number(td.dataset.row), value: v };
    request(
      'step',
      { step },
      { after: blur ? null : next?.dataset.address || td.dataset.address, fromCell: true },
    );
  }
  input.onblur = () => {
    if (!saved) finish(false, null, true);
  };
  input.onkeydown = (e) => {
    if (e.isComposing || e.keyCode === 229) return;
    if (!['Escape', 'Enter', 'Tab'].includes(e.key)) return;
    e.preventDefault();
    e.stopPropagation();
    const delta = e.shiftKey ? -1 : 1;
    finish(
      e.key === 'Escape',
      e.key === 'Tab' ? moveFrom(td, delta, 0, true) : e.key === 'Enter' ? moveFrom(td, 0, delta) : null,
    );
  };
}
function commitThen(fn) {
  const input = currentCell?.querySelector('input');
  if (!input) return;
  input._complete();
  if (pending) afterEdit = fn;
  else fn();
}
function gridKey(e) {
  const td = e.target;
  if (td.tagName !== 'TD' || e.ctrlKey || e.altKey || e.metaKey || e.isComposing) return;
  const movement = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, -1],
    ArrowDown: [0, 1],
    Home: [1 - td.cellIndex, 0],
    End: [view.cols.length - td.cellIndex, 0],
  }[e.key];
  if (movement) {
    e.preventDefault();
    moveFrom(td, ...movement)?.focus();
    return;
  }
  if (['Enter', 'F2', 'Backspace', 'Delete'].includes(e.key) || e.key.length === 1) {
    e.preventDefault();
    editCell(td, e.key.length === 1 ? e.key : ['Delete', 'Backspace'].includes(e.key) ? '' : undefined);
  }
}
$('grid').addEventListener('keydown', gridKey);
$('grid').addEventListener('focusin', (e) => {
  if (e.target.tagName === 'TD') focusCell(e.target);
});
$('grid').addEventListener('dblclick', (e) => {
  if (e.target.tagName === 'TD') editCell(e.target);
});
function renderGrid(ctx) {
  const grid = $('grid'),
    scroll = $('scroll');
  const left = scroll.scrollLeft,
    top = scroll.scrollTop;
  const prev = new Map();
  if (
    ctx.kind === 'local' ||
    ctx.kind === 'answer' ||
    ctx.kind === 'step' ||
    ctx.kind === 'confirmPlan' ||
    ctx.kind === 'pluginStep'
  ) {
    for (const td of grid.querySelectorAll('td')) prev.set(td.dataset.address, td._value.text);
  }
  let first = true,
    after,
    changed;
  const head = make('thead'),
    hr = make('tr'),
    corner = make('th', 'rowNo');
  const setHeader = button('', changeHeader);
  tip(setHeader, t('header') + ' · ' + t('row', view.header));
  setHeader.append(icon('table'));
  corner.append(setHeader);
  hr.append(corner);
  for (const c of view.cols) {
    const th = make('th', c.added ? 'added' : ''),
      container = make('div');
    container.append(make('small', '', c.key), make('span', 'colName', c.name || '—'));
    if (c.computed) container.append(icon('formula'));
    th.title = c.name + (c.computed ? ' · ' + t('computedCell') : '');
    th.scope = 'col';
    if (ctx.highlight === c.key) {
      th.tabIndex = -1;
      th.classList.add('activeCol');
      after = th;
    }
    th.append(container);
    hr.append(th);
  }
  head.append(hr);
  const body = make('tbody');
  for (const row of view.rows) {
    const tr = make('tr'),
      num = make('th', 'rowNo', row.n);
    num.scope = 'row';
    tr.append(num);
    row.cells.forEach((v, i) => {
      const c = view.cols[i],
        address = c.key + row.n;
      const td = make('td', v.num ? 'numeric' : '');
      td.classList.toggle('changed', v.before != null);
      td.classList.toggle('readonly', v.locked);
      if (v.before != null && prev.size && prev.get(address) !== v.text) {
        td.classList.add('fresh');
        changed = td;
      }
      if (v.cached) td.append(icon('formula'));
      else if (v.locked && !c.computed) td.append(icon('locked'));
      td.append(document.createTextNode(v.text));
      td.tabIndex = first ? 0 : -1;
      first = false;
      td._value = v;
      td.dataset.address = address;
      td.dataset.col = c.key;
      td.dataset.row = String(row.n);
      td.setAttribute('aria-readonly', v.locked ? 'true' : 'false');
      const tooltip =
        v.before != null
          ? t('before') +
            '　' +
            (v.before || t('emptyCell')) +
            '\n' +
            t('after') +
            '　' +
            (v.text || t('emptyCell'))
          : v.text;
      td.title = v.cached ? tooltip + '  ·  ' + t('cachedHint') : tooltip || (v.locked ? t('locked') : '');
      td.setAttribute('aria-label', address + ' ' + td.title);
      if (ctx.after === address) after = td;
      tr.append(td);
    });
    body.append(tr);
  }
  currentCell = null;
  resetSelection();
  grid.replaceChildren(head, body);
  hide('noRows', view.rows.length > 0);
  tip($('sheetSelect'), t('chooseSheet'));
  text('sheetName', doc.sheets[doc.sheet].name);
  const pages = view.total > view.pageSize;
  text(
    'count',
    pages
      ? view.start + 1 + '–' + (view.start + view.rows.length) + ' / ' + view.total
      : t('rows', view.total),
  );
  hide('pages', !pages);
  $('previous').disabled = !view.start;
  $('next').disabled = view.start + view.pageSize >= view.total;
  const diff = $('diff');
  diff.hidden = !view.changed;
  diff.replaceChildren(
    icon('compare'),
    make('span', '', doc.changesOnly ? t('all') : labelCount(view.changed)),
  );
  tip(diff, t(doc.changesOnly ? 'all' : 'diffOn'));
  diff.setAttribute('aria-pressed', String(doc.changesOnly));
  const isNew = [
    'open',
    'paste',
    'drop',
    'demo',
    'lookupDemo',
    'sheet',
    'header',
    'chooseEncoding',
    'excelRead',
  ].includes(ctx.kind);
  scroll.scrollTop = isNew || ctx.kind === 'page' ? 0 : top;
  scroll.scrollLeft = isNew ? 0 : left;
  if (after) {
    after.focus({ preventScroll: true });
    after.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  } else if (changed && changed.cellIndex === view.cols.length && view.cols.at(-1).added)
    scroll.scrollLeft = scroll.scrollWidth;
}

// Keep the addressed cell in view when a narrow window or a scale change
// would hide it. Do not steal focus from the reply field.
const keepTargetVisible = new ResizeObserver(() => {
  if (active?.isConnected && (state.question || document.activeElement === active)) {
    active.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }
});
keepTargetVisible.observe($('scroll'));

function activity() {
  hide(
    'activity',
    !!state.question ||
      !view ||
      (!doc.copyOnly &&
        !view.cached &&
        !view.changed &&
        !view.hidden &&
        !view.locked &&
        !savedLabel &&
        !view.steps.length),
  );
  hide('activityAction');
  if (!view) return;
  const steps = view.steps;
  const title =
    savedLabel ||
    (view.correction ? t('corrected') + '   ·   ' : '') +
      (view.locked
        ? t('locked')
        : !steps.length
          ? doc.copyOnly
            ? t('excelSnapshot')
            : view.hidden
              ? t('hidden')
              : view.cached
                ? t('cachedHint')
                : t('changedHint')
          : steps.map(stepTitle).join('   ·   '));
  $('activityIcon').replaceChildren(
    icon(
      savedLabel
        ? 'check'
        : view.hidden || view.locked
          ? 'info'
          : view.cached && !steps.length
            ? 'formula'
            : 'clock',
    ),
  );
  text('activityTitle', title);
  tip($('activityText'), title);
  if (savedLabel) {
    hide('activityAction', false);
    text('activityAction', t('show'));
    $('activityAction').onclick = () => request('showFile');
  } else if (view.changed) {
    hide('activityAction', false);
    text('activityAction', t('review'));
    $('activityAction').onclick = review;
  }
}
function suggest() {
  const list = $('suggestions');
  list.replaceChildren();
  const matching = state.plugins.filter((p) => p.matches).slice(0, 2);
  const offerExamples = doc?.sample && !state.plugins.length;
  list.classList.toggle('hasTools', !!matching.length || !!offerExamples);
  hide(
    'suggestions',
    !!state.question ||
      !!state.insight ||
      !doc ||
      view.locked ||
      view.rows.length === 0 ||
      (!doc.suggestions.length && !matching.length && !offerExamples),
  );
  if (list.hidden) return;
  for (const p of matching) {
    const b = button('', () => runExtension(p), 'toolSuggestion');
    b.dataset.id = p.id;
    b.append(icon('extension'), make('span', '', p.title));
    tip(b, t('operateLocal') + ' · ' + p.title);
    list.append(b);
  }
  if (offerExamples) {
    const b = button('', extensions, 'tryTools');
    b.append(icon('extension'), make('span', '', t('tryTools')));
    list.append(b);
  }
  if (doc.canMatch && view.rows.some((row) => row.cells.some((c) => !c.locked && !c.text))) {
    const lookup = button('', pickLookup, 'lookupSuggestion');
    lookup.append(icon('lookup'), make('span', '', t('lookup')));
    tip(lookup, t('lookupIntro'));
    list.append(lookup);
  }
  if (doc.formulaColumns && doc.unsaved) {
    const b = button('', () => setDraft(t('copyLinked')), 'copyFormula');
    b.append(icon('formula'), make('span', '', t('copyLinked')));
    tip(b, t('formulaHint'));
    list.append(b);
  }
  for (const prompt of doc.suggestions) {
    const b = button('', () => setDraft(prompt));
    b.append(icon('add'), make('span', '', prompt));
    tip(b, prompt);
    list.append(b);
  }
  list.scrollLeft = 0;
}
function showQuestion(question) {
  const asking = !!question;
  hide('question', !asking);
  const original = question ? question.address + '   ·   ' + question.request : '';
  text('questionFor', original);
  $('questionFor').title = original;
  const questionText = question
    ? t(question.count === 1 ? 'questionSingle' : 'question', question.column, question.count)
    : '';
  text('questionText', questionText);
  $('questionText').title = questionText;
  if (asking) cmd.setAttribute('aria-describedby', 'prompt');
  else cmd.removeAttribute('aria-describedby');
  for (const id of ['model', 'actions', 'copy', 'saveMenu'])
    $(id).disabled = asking || (state.insight?.type === 'proposal' && ['copy', 'saveMenu'].includes(id));
}
function render(ctx, extra) {
  localize();
  if (
    extra?.loaded ||
    [
      'close',
      'sheet',
      'undo',
      'redo',
      'step',
      'pluginStep',
      'local',
      'confirmPlan',
      'applyProposal',
      'confirmLookup',
      'replace',
    ].includes(ctx.kind)
  )
    savedLabel = '';
  if (extra?.saved) savedLabel = t('saved', extra.saved);
  if (extra?.backup) savedLabel = t('backed', extra.backup);
  if (extra?.resume) {
    const snapshot = extra.resume;
    lastType = snapshot.lastType;
    savedLabel = snapshot.savedLabel;
    mcpPort = snapshot.mcpPort;
    online = snapshot.online;
    voiceChoice = snapshot.voiceChoice || '';
    ctx.after = snapshot.cell;
  } else if (extra?.demo || (ctx.kind === 'init' && doc && !doc.name)) lastType = 'sample';
  else if (extra?.loaded) lastType = 'pasted';
  text('filename', doc?.name || t(doc ? lastType || 'pasted' : 'new'));
  $('fileIcon').replaceChildren(icon(doc ? 'sheet' : 'folder'));
  tip($('fileMenu'), $('filename').textContent);
  hide('sheet', !doc);
  hide('home', !!doc);
  const composeSlot = doc ? $('desk') : $('composeHome');
  if ($('composer').parentElement !== composeSlot) composeSlot.append($('composer'));
  hide('desk', !doc);
  hide('history', !doc);
  if (view) {
    $('undo').disabled = !view.undo;
    $('redo').disabled = !view.redo;
    renderGrid(ctx);
  } else {
    currentCell = null;
    resetSelection();
    $('grid').replaceChildren();
    for (const name of ['sheetName', 'count', 'activityTitle', 'noticeText']) text(name, '');
    tip($('activityText'), '');
    $('activityAction').onclick = null;
    $('noticeAction').onclick = null;
  }
  showMode();
  showQuestion(state.question);
  activity();
  suggest();
  renderAnswer();
  if (active?.isConnected && !savedLabel) describeCell(active);
  if (extra?.answered || extra?.asked || extra?.clearCommand) setDraft('');
  else if (ctx.example && extra?.demo) setDraft(t(ctx.example));
  else if (extra?.restore != null) setDraft(extra.restore);
  else if (ctx.kind === 'init') setDraft(extra?.initial || (extra.demo ? doc.suggestions[0] || '' : ''));
  else if (extra?.applied && !ctx.fromCell) {
    setDraft('');
  } else if (extra?.loaded) {
    const keep = ctx.returnToInput || (!ctx.hadDoc && !ctx.fromCell && cmd.value.trim());
    setDraft(
      ctx.nextDraft ?? (keep ? cmd.value : extra.practice || (extra.demo ? doc.suggestions[0] || '' : '')),
    );
  } else if (ctx.kind === 'close') setDraft('');
  else if (ctx.kind === 'acceptPlugin') {
    notify(t('added'));
    cmd.focus();
    if (doc?.sample && cmd.value === doc.suggestions[0]) cmd.select();
  } else if (!ctx.fromCell && ctx.kind !== 'page') cmd.focus({ preventScroll: true });
  if (extra?.resume) {
    const saved = extra.resume;
    setDraft(saved.draft);
    cmd.setSelectionRange(saved.from, saved.to, saved.direction);
    headHint = saved.hint;
    if (saved.onGrid && active?.isConnected) active.focus({ preventScroll: true });
    $('scroll').scrollLeft = saved.left;
    $('scroll').scrollTop = saved.top;
  }
  if (extra?.practice && cmd.value === extra.practice) cmd.select();
  if (extra?.demo && !extra.initial && cmd.value === doc?.suggestions?.[0]) cmd.select();
  if (extra?.lookupDone) {
    const { filled, skipped, first } = extra.lookupDone;
    const next = first
      ? [
          t('goTo', first.cell),
          () => request('page', { start: first.index, changes: false }, { after: first.cell }),
        ]
      : null;
    notify(t('lookupDone', filled, skipped), false, next);
  }
  if (extra?.warning) notify(message(extra.warning), true);
  if (ctx.kind === 'applyProposal' && extra?.applied)
    notify(t('proposalSaved'), false, [t('undo'), () => request('undo')]);
  needsDismiss = !!(
    extra?.lookup ||
    extra?.examples ||
    extra?.desktop ||
    extra?.encodings ||
    extra?.windows ||
    extra?.share ||
    extra?.review
  );
  if (extra?.encodings) chooseEncoding(extra.encodings, ctx);
  if (extra?.desktop) chooseDesktop(extra.desktop, ctx, extra.desktopTask);
  if (extra?.windows) chooseExcel(extra.windows, ctx);
  if (extra?.share) openShare(extra);
  if (extra?.examples) showExtensions(extra.examples);
  if (extra?.review) approve(extra.review);
  if (extra?.lookupSources) setupLookup(extra.lookupSources, extra.lookupIntent);
  if (extra?.lookup) reviewLookup(extra.lookup, ctx.restoreLookupFocus);
  fit();
}
function reply(msg) {
  const ctx = pending || { kind: 'drop' };
  busy(null);
  if (msg.error) {
    afterEdit = null;
    if (
      ctx.kind === 'local' &&
      !online &&
      state.provider &&
      !ctx.example &&
      !msg.cell &&
      ['unknown', 'column', 'context', 'steps', 'expression'].includes(msg.error) &&
      cmd.value.trim()
    ) {
      // An explicit choice only opens the actual payload review. The user
      // still approves a single request before any network access.
      notify(
        t('localLimit'),
        false,
        [
          t('tryModel'),
          () => {
            setMode(true);
            submit();
          },
        ],
        true,
      );
      cmd.focus({ preventScroll: true });
      return;
    }
    if (msg.error !== 'cancelled') {
      const at = msg.cell ? msg.cell + '　' : '';
      const fix =
        msg.error === 'noDesktopFiles' || msg.error === 'excelNone'
          ? [t('open'), () => request('open')]
          : msg.error === 'formulaInput' || msg.error === 'manualCalc'
            ? [t('copy'), () => request('copy')]
            : msg.error === 'unknown'
              ? [t('actions'), actions]
              : msg.error === 'missingValue'
                ? [t('fill'), () => editStep('fill')]
                : null;
      notify(at + message(msg.error), true, fix);
      if (msg.cell)
        $('grid')
          .querySelector('[data-address="' + msg.cell + '"]')
          ?.focus();
    }
    if (!msg.cell) cmd.focus({ preventScroll: true });
    return;
  }
  if (msg.extra?.dismissed) return;
  if (ctx.kind === 'lookupPage') {
    if (dlg.open && msg.extra?.lookup) reviewLookup(msg.extra.lookup, ctx.restoreLookupFocus);
    else request('dismiss');
    return;
  }
  if (msg.extra?.headers) {
    headerPicker(msg.extra.headers);
    return;
  }
  if (msg.extra?.diff) {
    if (msg.extra.command) setDraft('', false);
    reviewPage(msg.extra.diff);
    return;
  }
  if (msg.extra?.report) {
    if (!ctx.keepInput) setDraft('', false);
    report(msg.extra.report);
    return;
  }
  state = msg.state;
  if (!state) return;
  const sameSheet = doc && state.doc && state.doc.sheet === doc.sheet && !msg.extra?.loaded;
  if (!ctx.after && !ctx.fromCell) {
    const targeted = msg.extra?.asked || msg.extra?.applied || msg.extra?.fromExcel;
    ctx.after =
      (targeted && state.target) || (sameSheet && active?.isConnected && active.dataset.address) || null;
  }
  lang = state.lang;
  doc = state.doc;
  view = doc?.view || null;
  render(ctx, msg.extra || {});
  if (ctx.review) review();
  if (ctx.example && msg.extra?.loaded && doc?.sample)
    request('local', { command: t(ctx.example) }, { example: ctx.example });
  else if (ctx.returnToInput && msg.extra?.loaded && cmd.value.trim()) submit();
  const follow = afterEdit;
  afterEdit = null;
  if (follow) follow();
}
function voiceModel() {
  const available = state.voices || [];
  if (available.includes(voiceChoice)) return voiceChoice;
  return available.includes('light') ? 'light' : 'multi';
}
function voiceName() {
  return voiceModel() === 'light' ? 'Paraformer' : 'SenseVoice';
}
function dictationMenu(el) {
  if (!state.voice || pending || voice) return;
  const pick = (id) => {
    voiceChoice = id;
    localize();
    notify(t('dictationModel', voiceName()));
    cmd.focus();
  };
  menu(el, [
    ...state.voices.map((id) => [
      'mic',
      t(id === 'light' ? 'dictationLight' : 'dictationMulti'),
      () => pick(id),
      id === 'light' ? 'Paraformer Small' : 'SenseVoice Small',
      id === voiceModel(),
    ]),
  ]);
}
$('mic').oncontextmenu = (e) => {
  e.preventDefault();
  dictationMenu($('mic'));
};
function startVoice() {
  if (!state.voice) {
    notify(t('speechModel'), true);
    return;
  }
  if (voice || pending || dlg.open) return;
  dictation = { from: cmd.selectionStart, to: cmd.selectionEnd, value: cmd.value };
  voice = 'starting';
  closeMenu(false);
  hide('notice');
  hide('audio', false);
  cmd.readOnly = true;
  text('audioHint', t('starting'));
  $('finishVoice').disabled = false;
  for (const i of bars) i.style.height = '4px';
  fit();
  post({ kind: 'listen', model: voiceModel() });
}
function stopVoice() {
  if (voice === 'listening' || voice === 'starting') {
    voice = 'decoding';
    text('audioHint', t('decoding'));
    $('finishVoice').disabled = true;
    post({ kind: 'finish' });
  }
}
function cancelVoice() {
  if (!voice) return;
  voice = 'cancelling';
  post({ kind: 'cancel' });
}
// Only standalone spoken requests for column statistics can use a
// sound-alike. An actual column name always wins. Never touch values,
// addresses, names inside edits, or anything the user typed.
function spokenSummary(input, columns) {
  const match = /^(汇总(?:一下)?|统计(?:一下)?|求和|查看合计)(十付|实付|邮费)([。？！]?)$/u.exec(input);
  if (!match || !columns || columns.some((c) => c.name === match[2])) return input;
  const options = match[2] === '邮费' ? ['邮费', '运费'] : ['实付', '实付金额'];
  const names = columns.filter((c) => options.includes(c.name));
  return names.length === 1 ? match[1] + names[0].name + match[3] : input;
}
function transcript(msg) {
  const prev = dictation;
  dictation = null;
  const cancelled = voice === 'cancelling';
  cmd.readOnly = false;
  voice = '';
  hide('audio');
  hide('partial');
  text('partial', '');
  if (msg.error || cancelled) {
    if (msg.error && msg.error !== 'cancelled') notify(message(msg.error), true);
    cmd.focus();
    fit();
    return;
  }
  if (!prev || prev.value !== cmd.value) {
    notify(t('stale'), true);
    return;
  }
  const space = lang === 1 && prev.from && /\w$/.test(prev.value.slice(0, prev.from)) ? ' ' : '';
  const heard =
    prev.from === 0 && prev.to === prev.value.length ? spokenSummary(msg.text, view?.cols) : msg.text;
  cmd.setRangeText(space + heard, prev.from, prev.to, 'end');
  headHint = t('voiceReview');
  cmd.focus();
  fit();
}
const bars = Array.from({ length: 48 }, () => make('i'));
document.querySelector('.meter').append(...bars);
let micAt = 0,
  keyboardMic = false;
$('mic').onpointerdown = (e) => {
  if (e.button !== 0 || voice || pending) return;
  e.currentTarget.setPointerCapture(e.pointerId);
  micAt = performance.now();
  startVoice();
};
$('mic').onpointerup = (e) => {
  if (!micAt) return;
  const duration = performance.now() - micAt;
  micAt = 0;
  if (duration > 400) stopVoice();
};
$('mic').onpointercancel = () => {
  micAt = 0;
  cancelVoice();
};
$('mic').onclick = (e) => {
  if (e.detail === 0) voice ? stopVoice() : startVoice();
};
$('finishVoice').onclick = stopVoice;
$('cancelVoice').onclick = cancelVoice;
window.receive = (msg) => {
  switch (msg.type) {
    case 'checkpoint':
      if (!pending && !voice && !dlg.open && !compositing && !currentCell && !needsDismiss) {
        post({
          kind: 'checkpoint',
          snapshot: {
            revision: state.revision,
            draft: cmd.value,
            from: cmd.selectionStart,
            to: cmd.selectionEnd,
            direction: cmd.selectionDirection,
            cell: active?.dataset.address,
            onGrid: active === document.activeElement,
            left: $('scroll').scrollLeft,
            top: $('scroll').scrollTop,
            lastType,
            voiceChoice,
            online,
            mcpPort,
            savedLabel,
            hint: headHint,
          },
        });
      }
      break;
    case 'reply':
      reply(msg);
      break;
    case 'pin':
      pinned = msg.on;
      $('pin').setAttribute('aria-pressed', String(pinned));
      tip($('pin'), t(pinned ? 'unpin' : 'pin'));
      break;
    case 'drag':
      hide('dropzone', !msg.over);
      break;
    case 'dropping':
      closeMenu(false);
      hide('notice');
      busy({ kind: 'drop', hadDoc: !!doc });
      break;
    case 'notice':
      notify(message(msg.error), true);
      break;
    case 'recording':
      if (voice === 'starting') {
        voice = 'listening';
        text('audioHint', t('listening'));
      }
      break;
    case 'decoding':
      if (voice !== 'cancelling') {
        voice = 'decoding';
        text('audioHint', t('decoding'));
        $('finishVoice').disabled = true;
      }
      break;
    case 'level':
      if (voice !== 'listening') break;
      bars.push(bars.shift());
      bars.at(-1).style.height = 4 + Math.min(1, Math.sqrt(msg.value) * 1.9) * 24 + 'px';
      document.querySelector('.meter').append(bars.at(-1));
      text('audioHint', t('listening') + '  0:' + String(msg.seconds).padStart(2, '0'));
      break;
    case 'partial':
      if (voice === 'listening' && msg.text) {
        text('partial', msg.text);
        hide('partial', false);
        $('partial').scrollLeft = $('partial').scrollWidth;
      }
      break;
    case 'voice':
      transcript(msg);
      break;
  }
};
document.addEventListener('paste', (e) => {
  if (dlg.open || pending || voice || currentCell) return;
  const raw = e.clipboardData?.getData('text/plain') || '';
  if (!raw.trim()) return;
  if (!doc && /[\t,;]/.test(raw) && /\r?\n/.test(raw.trim())) {
    e.preventDefault();
    request('paste', { table: raw });
    return;
  }
  if (e.target.tagName === 'TD' && !raw.trim().includes('\n') && !raw.includes('\t')) {
    e.preventDefault();
    editCell(e.target, raw.replace(/\r?\n$/, ''));
  }
});
document.addEventListener('keydown', (e) => {
  if (e.isComposing || compositing || dlg.open || e.keyCode === 229) return;
  const mod = e.metaKey || e.ctrlKey,
    k = e.key.toLowerCase();
  if (k === 'escape') {
    if (voice) cancelVoice();
    else if (pending) post({ kind: 'cancel' });
    else if (anchor) closeMenu();
    else if (!$('notice').hidden) hide('notice');
    else if (state.question) request('cancelQuestion');
    else if (state.insight) request('closeAnswer');
    else cmd.focus();
    e.preventDefault();
    return;
  }
  if (mod && k === 's' && state.insight?.type === 'proposal') {
    e.preventDefault();
    notify(t('proposalHint'));
    return;
  }
  if (mod && k === 's' && state.question) {
    e.preventDefault();
    notify(t('replyNumber'), true);
    return;
  }
  if (currentCell && mod && (k === 's' || k === 'o')) {
    e.preventDefault();
    commitThen(() => request(k === 's' ? 'copy' : 'open'));
    return;
  }
  if (e.altKey && k === 'm' && !currentCell) {
    e.preventDefault();
    if (!e.repeat) {
      keyboardMic = true;
      voice ? stopVoice() : startVoice();
    }
    return;
  }
  if (voice || pending || currentCell) return;
  if (mod && e.shiftKey && k === 'd') {
    e.preventDefault();
    request('desktopFiles', { command: '' });
  } else if (mod && k === 'o') {
    e.preventDefault();
    request(e.shiftKey && state.excel ? 'excelWindows' : 'open');
  } else if (mod && k === 's' && doc) {
    e.preventDefault();
    request('copy');
  } else if (mod && (k === 'y' || k === 'z') && view && !(e.target === cmd && cmd.value)) {
    const redo = k === 'y' || e.shiftKey;
    e.preventDefault();
    if (redo ? view.redo : view.undo) request(redo ? 'redo' : 'undo');
  } else if (k === 'f1') {
    e.preventDefault();
    help();
  } else if (k === '/' && !mod && e.target !== cmd) {
    e.preventDefault();
    cmd.focus();
  }
});
document.addEventListener('keyup', (e) => {
  if (keyboardMic && e.key.toLowerCase() === 'm') keyboardMic = false;
});
setup();
localize();
showMode();
fit();
request('init');
