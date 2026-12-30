// Debug-only native smoke. No network, user files or microphone.
(async () => {
  let ok = false;
  try {
    const until = async (fn) => {
      const end = Date.now() + 8000;
      while (!fn() && Date.now() < end) await new Promise((done) => setTimeout(done, 30));
      if (!fn()) throw new Error('Timeout');
    };
    await until(() => !busy && $('result').textContent === '136');
    $('next').click();
    if (draft.value !== '136') throw new Error('handoff');
    draft.value = '36 km/h to m/s';
    document.querySelector('[data-id="system.units"]').click();
    await until(() => !busy && $('result').textContent === '10 m/s');
    ok = true;
  } finally {
    post({ op: 'qaDone', ok, language: document.documentElement.lang });
  }
})();
