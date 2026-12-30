// The desktop renders Rust's checked result. No model HTML, formulas or URLs.
// Actions carry a revision and refer to a draft held in the Rust session.
function answerButton(label, glyph, go, style = 'link') {
  const b = button('', go, style);
  if (glyph) b.append(icon(glyph));
  if (label) b.append(make('span', '', label));
  return b;
}
function goEvidence(first) {
  if (first) request('page', { start: first.index, changes: false }, { after: first.cell });
}
function evidenceButton(first) {
  const b = button(first.cell, () => goEvidence(first), 'where');
  tip(b, t('goTo', first.cell));
  return b;
}
function formatAnswer(value, money = false) {
  // Group the integer as text to preserve exact decimal results of large sums.
  const [n, fraction = ''] = String(value).split('.');
  const grouped = n.replace(/\B(?=(\d{3})+(?!\d))/g, ',');
  const tail = money ? fraction.padEnd(2, '0') : fraction;
  return grouped + (tail ? '.' + tail : '');
}
function visibleFilter(f) {
  if (!f) return '';
  const op = {
    gt: '>',
    lt: '<',
    eq: '=',
    ne: '≠',
    ge: '≥',
    le: '≤',
    blank: t('filterBlank'),
    present: t('filterPresent'),
  }[f.op];
  return [colName(f.column), op, f.value].join(' ').trim();
}
async function copyAnswer(value) {
  let ok = false;
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(value);
      ok = true;
    }
  } catch {}
  if (!ok) {
    const copy = make('textarea', 'copyText');
    copy.readOnly = true;
    copy.value = value;
    const focus = document.activeElement;
    document.body.append(copy);
    try {
      copy.select();
      ok = document.execCommand('copy');
    } catch {
    } finally {
      copy.remove();
      focus?.focus({ preventScroll: true });
    }
  }
  if (ok) notify(t('answerCopied'));
  else dialog(t('readAnswer'), [make('div', 'review selectable', value)]);
}
function renderQuery(a, body, tools) {
  const spec = a.spec;
  const title = { sum: t('querySum'), count: t('queryCount') }[spec.stat] || t(spec.stat);
  const expr = expressionTitle(spec.expression);
  const tag = spec.groupBy ? t('queryBy', colName(spec.groupBy)) : '';
  const money =
    !!a.unit ||
    /\*|价格|单价|实收|实付|运费|额|price|total|revenue|shipping|amount|単価|金額|단가|매출/i.test(
      spec.expression,
    );
  const number = (n) => (a.unit || '') + formatAnswer(n, money);
  const line = [expr, title].filter(Boolean).join(' · ');
  const amount = number(a.value);
  const meta = [t('queryScope', a.rows), visibleFilter(spec.filter)].filter(Boolean).join(' · ');
  const summary = make('div', 'answerSummary selectable');
  const titleNode = make('strong', 'queryLabel', line);
  titleNode.title = line;
  summary.append(titleNode, make('div', 'totalValue', amount), make('div', 'queryMeta', meta));
  const copy = [line + '  ' + amount, meta];
  if (a.noDate) {
    summary.append(make('p', 'scopeNote', t('queryNoDate')));
    copy.push(t('queryNoDate'));
  }
  if (a.omitted) {
    const omitted = t('queryExcluded', a.omitted);
    const skip = answerButton(
      omitted + (a.first ? ' · ' + a.first.cell : ''),
      'info',
      () => goEvidence(a.first),
      'link skipRows',
    );
    tip(skip, t('queryReason'));
    summary.append(skip);
    copy.push(omitted);
  }
  body.append(summary);
  if (a.items.length) {
    const rank = make('div', 'ranking');
    const order = t(spec.order === 'asc' ? 'queryLow' : 'queryHigh');
    const rankHead = make('div', 'rankHead');
    rankHead.append(make('strong', '', tag), make('span', '', order));
    rank.append(rankHead);
    copy.push(tag + ' · ' + order);
    const largest = Math.max(...a.items.map((i) => Math.abs(+i.value)), 0.0000001);
    a.items.forEach((i) => {
      const shown = number(i.value),
        name = make('span', 'rankName', i.name);
      const row = button('', () => goEvidence(i.first), 'rankItem');
      row.dataset.evidence = i.first.cell;
      const rankNo = a.items.findIndex((v) => v.value === i.value) + 1;
      const track = make('span', 'rankTrack'),
        bar = make('i');
      bar.style.width = (Math.abs(+i.value) / largest) * 100 + '%';
      bar.classList.toggle('negative', +i.value < 0);
      track.append(bar);
      row.append(make('span', 'rankNo', rankNo), name, track, make('strong', '', shown));
      tip(row, i.name + '  ' + shown + ' · ' + t('rows', i.rows) + ' · ' + t('goTo', i.first.cell));
      rank.append(row);
      copy.push(rankNo + '. ' + i.name + '  ' + shown);
    });
    if (a.tied) {
      rank.append(make('small', 'queryMeta', t('queryTie')));
      copy.push(t('queryTie'));
    }
    body.append(rank);
    const follow = (k) => request('local', { command: t(k) });
    if (a.switchMetric && spec.stat === 'sum') {
      const key = a.switchMetric;
      tools.append(answerButton(t(key), 'ranking', () => follow(key)));
    }
    if (a.groups > 1) {
      const toggle = spec.order === 'asc' ? 'lookHigh' : 'lookLow';
      tools.append(answerButton(t(toggle), null, () => follow(toggle)));
    }
    if (a.groups > spec.limit && spec.limit < 10 && spec.order === 'desc') {
      const cmd = t('showMoreRanks', Math.min(10, a.groups));
      tools.append(answerButton(cmd, null, () => request('local', { command: cmd })));
    }
  }
  if (spec.filter)
    tools.append(
      answerButton(t('clearFilter'), null, () => request('local', { command: t('clearFilter') })),
    );
  const copyButton = answerButton(
    t('copyAnswer'),
    'clip',
    () => copyAnswer(copy.join('\n')),
    'link copyAnswer',
  );
  tools.append(copyButton);
}

function amountPrompt(item, tidy) {
  const field = make('input');
  field.inputMode = 'decimal';
  field.maxLength = 32;
  const inputs = [
    fieldLabel(t('dispatchAsk', item.blanks, item.name), field),
    make('p', '', t('dispatchHelp')),
  ];
  const trim = make('input');
  trim.type = 'checkbox';
  if (tidy) {
    const label = make('label', 'trimOption');
    label.append(trim, document.createTextNode(t('trimNames')));
    inputs.push(label);
  }
  const ok = dialog(
    t('previewFill'),
    inputs,
    t('repairPreview'),
    () => request('auditAction', { tidy: trim.checked, fill: field.value.trim() }),
    field,
    true,
  );
  field.oninput = () => {
    ok.disabled = !field.value.trim();
  };
  field.onkeydown = (e) => {
    if (e.key === 'Enter' && !e.isComposing) {
      e.preventDefault();
      ok.click();
    }
  };
}
function renderAudit(a, body, tools) {
  const fee = a.askFee && a.items.find((i) => i.name === a.shippingColumn && i.blanks > 0);
  const tidy = a.items.some((i) => i.name === a.productColumn && i.spaces > 0);
  const summary = make('div', 'auditSummary selectable');
  const title = a.shipping ? t('dispatchTitle') + ' · ' + t('rows', a.rows) : t('inspectTitle', a.rows);
  summary.append(make('strong', 'queryLabel', title));
  if (fee && !a.protected) {
    summary.append(
      make('div', 'askAmount', t('dispatchAsk', fee.blanks, fee.name)),
      make('p', 'queryMeta', t('dispatchHelp')),
    );
    tools.append(answerButton(t('previewFill'), 'fill', () => amountPrompt(fee, tidy), 'primary'));
  }
  if (a.missingAddress) summary.append(make('p', 'scopeNote', t('dispatchNote')));
  if (a.protected) summary.append(make('p', 'scopeNote', t('locked')));
  if (!a.items.length) summary.append(make('div', 'askAmount', t('reviewReady')));
  body.append(summary);
  if (a.items.length) {
    const list = make('div', 'auditItems');
    for (const item of a.items.slice(0, 6)) {
      const issue = make('div', 'issueRow');
      const meta = [];
      if (item.spaces) meta.push(t('edges', item.spaces));
      if (item.blanks) meta.push(t('blanks', item.blanks));
      if (item.locked) meta.push(t('skipped', item.locked));
      issue.append(make('strong', '', item.name || item.key), make('span', '', meta.join(' · ')));
      if (item.first) issue.append(evidenceButton(item.first));
      list.append(issue);
    }
    body.append(list);
  }
  if (tidy && !a.protected)
    tools.append(answerButton(t('trimNames'), 'trim', () => request('auditAction', { tidy: true })));
  tools.append(answerButton(t('allFindings'), 'expand', () => report(a)));
  $('answer').dataset.askFee = String(!!fee && !a.protected);
}

function renderProposal(a, body, tools) {
  const title = t('proposalTitle', a.count);
  const preview = make('div', 'proposed');
  preview.append(make('strong', 'askAmount', title), make('span', 'queryMeta', t('proposalHint')));
  const steps = make('div', 'proposedSteps');
  for (const step of a.steps) {
    const task = stepItem(step);
    task.title = stepTitle(step);
    steps.append(task);
  }
  body.append(preview, steps);
  const apply = answerButton(t('applyDraft'), 'check', () => request('applyProposal'), 'primary');
  apply.id = 'applyProposal';
  tools.append(
    apply,
    answerButton(t('inspectPlan'), 'compare', () => {
      const nodes = [...a.steps.map(stepItem), make('p', '', t('proposalExplain'))];
      for (const i of a.items) {
        const m = i.first;
        const change = make('div', 'planExample selectable');
        change.append(
          make('strong', '', i.name || i.key),
          make('span', '', labelCount(i.count)),
          make(
            'div',
            '',
            m.cell +
              '  ' +
              visibleValue(m.before) +
              '  →  ' +
              visibleValue(m.after) +
              (m.truncated ? '…' : ''),
          ),
        );
        nodes.push(change);
      }
      dialog(title, nodes, t('applyDraft'), () => request('applyProposal'));
    }),
    answerButton(t('discardPlan'), null, () => request('closeAnswer')),
  );
}
function renderAnswer() {
  const container = $('answer');
  const a = state.insight;
  container.replaceChildren();
  delete container.dataset.askFee;
  hide('answer', !a || !doc);
  document.getElementById('desk').classList.toggle('hasAnswer', !container.hidden);
  if (container.hidden) return;
  container.dataset.type = a.type;
  const body = make('div', 'answerBody'),
    tools = make('div', 'answerTools');
  const close = answerButton('', 'x', () => request('closeAnswer'), 'icon closeAnswer');
  tip(close, t('dismiss'));
  if (a.type === 'query') renderQuery(a, body, tools);
  else if (a.type === 'audit') renderAudit(a, body, tools);
  else if (a.type === 'proposal') renderProposal(a, body, tools);
  else if (a.type === 'clarify') {
    body.append(make('strong', 'askAmount selectable', a.prompt));
  }
  container.append(body);
  if (tools.childElementCount) container.append(tools);
  container.append(close);
  reflectSelection();
}
function reflectSelection() {
  const cell = active?.isConnected ? active.dataset.address : '';
  for (const row of $('answer').querySelectorAll('.rankItem')) {
    if (row.dataset.evidence === cell) row.setAttribute('aria-current', 'true');
    else row.removeAttribute('aria-current');
  }
  if (!state.question && state.insight?.type === 'query') cmd.placeholder = t(answerPlaceholder());
}
function answerPlaceholder() {
  if (state.insight?.type === 'clarify' && online && !mcpPort) return 'answerFill';
  if ($('answer').dataset.askFee === 'true') return 'dispatchPrompt';
  const a = state.insight;
  if (
    lang === 0 &&
    a?.productRanking &&
    !a.spec.filter &&
    a.switchMetric &&
    $('answer').querySelector('.rankItem[aria-current]')
  ) {
    return a.switchMetric === 'metricUnits' ? 'pointUnits' : 'pointSales';
  }
  return 'answerHint';
}
