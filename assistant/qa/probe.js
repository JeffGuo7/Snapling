// A fixed in-process smoke test for native CI. Only debug --demo launches
// can opt in. No inspector, remote server, real workbook or microphone.
(async () => {
  let phase = 'init';
  const assert = (ok) => {
    if (!ok) throw new Error(phase);
  };
  const settle = async () => {
    const until = Date.now() + 8000;
    while (pending && Date.now() < until) await new Promise((resolve) => setTimeout(resolve, 30));
    assert(!pending);
  };
  const typed = async (input) => {
    setDraft(input);
    cmd.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
    await settle();
  };
  const value = (address) => document.querySelector('[data-address="' + address + '"]')?.textContent;
  await settle();
  assert(doc && view.rows.length === 7 && !doc.unsaved && value('C2') === '2');
  assert(document.documentElement.lang === tags[lang]);
  phase = 'ask';
  await typed(['计算实付', 'Calculate total.', '支払額', '결제액'][lang]);
  assert(state.question?.count === 3 && !doc.unsaved && document.activeElement === cmd);
  phase = 'reply';
  await typed(['统一填八元。', 'Use eight.', '8円', '8원'][lang]);
  assert(!state.question && doc.unsaved && value('F2') === '87.8');
  phase = 'change';
  const cell = document.querySelector('[data-address="C2"]');
  cell.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }));
  const input = document.querySelector('#grid input');
  assert(input);
  input.value = '3';
  input.dispatchEvent(new Event('input', { bubbles: true }));
  input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
  await settle();
  assert(value('F2') === '127.7');
  phase = 'review';
  $('activityAction').click();
  await settle();
  assert(dlg.open && dlg.querySelector('.changeLine'));
  dlg.close();
  phase = 'history';
  for (const expected of ['87.8', undefined]) {
    $('undo').click();
    await settle();
    assert(value('F2') === expected);
  }
  assert(!doc.unsaved && view.redo);
  phase = 'match example';
  $('lookupDemo').click();
  await settle();
  assert(doc.canMatch && !doc.unsaved && cmd.value && value('A2') === '001');
  const prompt = cmd.value;
  await typed(prompt);
  phase = 'review sources';
  assert(dlg.open && !doc.unsaved && value('B2') === '');
  assert(dlg.querySelectorAll('.lookupLine .origin').length === 7);
  assert(dlg.querySelector('.lookupLine .origin').textContent === 'B4');
  dlg.querySelector('.lookupTabs [data-target="skipped"]').click();
  await settle();
  assert(dlg.querySelectorAll('.lookupWhy').length === 5);
  $('closeDialog').click();
  await settle();
  assert(!dlg.open && !doc.unsaved && value('C2') === '');
  phase = 'approve match';
  await typed(prompt);
  $('dlgActions').querySelector('.primary').click();
  await settle();
  assert(doc.unsaved && value('B2') && value('C2') === '39.9');
  assert(value('C4') === '32' && value('B5') === '' && value('C5') === '');
  $('noticeAction').click();
  await settle();
  assert(active?.dataset.address === 'B5');
  phase = 'undo match';
  $('undo').click();
  await settle();
  assert(!doc.unsaved && value('B2') === '' && value('C2') === '');
  post({ kind: 'qaPass', lang });
})().catch((error) => post({ kind: 'qaFail', phase: String(error.message).slice(0, 45) }));
