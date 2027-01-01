"""Isolated Windows UI checks. Uses a private desktop and synthetic files.

Run with Python 3.11+, pywin32 and Pillow. No real keyboard or clipboard
input, no model request. Run npm --prefix kernel run build first.
Set SNAPLING_QA_CYCLES=1000 with psutil installed for the launcher benchmark.
"""
import ctypes as ct
import ctypes.wintypes as wt
import json
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parent.parent
# Only the isolated Rust test binary honors this flag. No app registration,
# Store session, trust settings, or real package identity is involved.
STORE = os.environ.get('SNAPLING_QA_STORE') == '1'
OUT = ROOT / 'target' / ('store-smoke' if STORE else 'ui-smoke')
LOCALES = ['zh-CN', 'en-US', 'ja-JP', 'ko-KR']
PROBE = not STORE and os.environ.get('SNAPLING_QA_ASSISTANT_PROBE') == '1'
CYCLES = int(os.environ.get("SNAPLING_QA_CYCLES", "0"))
PROBE_EXE = ROOT / 'target' / 'studio-qa' / 'assistant-probe.exe'


def build():
    if PROBE:
        PROBE_EXE.parent.mkdir(exist_ok=True, parents=True)
        subprocess.run(['rustc', '--edition=2024', str(ROOT/'assistant/qa/launcher.rs'),
                        '-o', str(PROBE_EXE)], check=True, cwd=ROOT)
        os.environ['SNAPLING_ASSISTANT_SHA256'] = hashlib.sha256(PROBE_EXE.read_bytes()).hexdigest()
    cmd = ['cargo', 'test', '--locked', '--release', '--bin', 'snapling',
           '--no-run', '--message-format=json']
    out = subprocess.check_output(cmd, cwd=ROOT)
    for line in out.splitlines():
        obj = json.loads(line)
        if obj.get('executable') and obj['target']['name'] == 'snapling':
            return obj['executable']
    raise RuntimeError("test executable not found")


def launch(artifact, language):
    assert language in LOCALES
    name = f'snapling_qa_{os.getpid()}_{language}'
    folder = OUT / name
    kernel = folder / 'kernel'
    kernel.mkdir(parents=True)
    for item in ['models.json', 'node.exe', 'pdf.cjs']:
        shutil.copyfile(ROOT / 'target' / 'pi' / item, kernel / item)
    # This helper only reports a fictitious network. It cannot open a listener.
    (kernel / 'lan.cjs').write_text("""
const iface = [{name: 'Wi-Fi',ip:'192.0.2.10'}]
console.log(JSON.stringify({type:'state',active:false,interfaces:iface,files:[]}))
process.stdin.on('data', chunk => {
    if (chunk.toString().includes('"close"')) process.exit(0)
})
""", encoding='utf-8')
    lan_test = language == 'zh-CN' and os.environ.get('SNAPLING_TEST_LAN') == '1'
    if lan_test:
        fixture = (ROOT / 'scripts/lan-smoke.mjs').as_uri()
        (kernel / 'lan.cjs').write_text(f'import("{fixture}")', encoding='utf8')
    exe = folder / 'snapling-test.exe'
    shutil.copyfile(artifact, exe)
    if PROBE:
        assert hashlib.sha256(PROBE_EXE.read_bytes()).hexdigest() == os.environ['SNAPLING_ASSISTANT_SHA256']
        shutil.copyfile(PROBE_EXE, folder / 'snapling-hub.exe')
    settings_dir = folder / 'LocalState' if STORE else folder
    settings_dir.mkdir(exist_ok=True)
    (settings_dir / 'preferences.json').write_text(json.dumps({'language': language}))
    # Retired provider must never be promoted to a live account.
    (settings_dir / 'provider.json').write_text('{"provider":"offline","model":"old"}')
    plugins = [json.loads(p.read_text('utf8')) for p in sorted(
        (ROOT / 'skills/snapling-plugin/assets').glob('*.snapling'))]
    # CI uses fixtures. Opt in to exercise the real HTTPS client in a disposable profile.
    live = os.environ.get('SNAPLING_QA_LIVE_STORE') == '1'
    library = folder / 'fixture'
    slug = next(p for p in plugins if p['id'] == 'example.slug')
    plugins.remove(slug)
    def publish(version):
        rows = []
        for item in [dict(slug, version=version), *(p for p in plugins if p != slug)]:
            key = item['id']
            path = f'plugins/official/{key}/{key}.snapling'
            dest = library / path
            dest.parent.mkdir(exist_ok=True, parents=True)
            data = json.dumps(item).encode()
            dest.write_bytes(data)
            row = {k: item[k] for k in ('id','name','version','description','icon','aliases','locales')}
            mode = item.get('capability', 'prompt' if 'prompt' in item else 'steps')
            rows.append(dict(row, file=path, group='official', minVersion='0.11.0', author='Test',
                             mode=mode, license='MIT', bytes=len(data), sha256=hashlib.sha256(data).hexdigest()))
        (library / 'catalog.json').write_text(json.dumps(dict(schema=1,plugins=rows)))
    if live:
        # One fresh install and one older local plugin for upgrade.
        plugins = [dict(next(p for p in plugins if p['id']=='example.json'),version='1.0.0')]
    else:
        publish('1.0.0')
    if PROBE:
        plugins.append(json.loads((ROOT/'examples/inspections/order-check.snapling').read_text('utf8')))
        code_plugin = json.loads((ROOT/'examples/actions/codes.snapling').read_text('utf8'))
        plugins.append(code_plugin)
    (settings_dir / 'plugins.json').write_text(json.dumps({'schema': 1, 'home': [], 'plugins': plugins}))
    u = ct.windll.user32
    u.CreateDesktopW.restype = wt.HANDLE

    class Security(ct.Structure):
        _fields_ = [('size', wt.DWORD), ('descriptor', ct.c_void_p), ('inherit', wt.BOOL)]
    attr = Security(ct.sizeof(Security), None, 1)
    desktop = u.CreateDesktopW(name, None, None, 0, 0x1ff, ct.byref(attr))
    assert desktop and u.SetThreadDesktop(wt.HANDLE(desktop)), ct.WinError()
    u.SetProcessDpiAwarenessContext(ct.c_void_p(-4))
    import win32gui as g
    import win32process as process
    import win32event
    import win32ui
    from PIL import Image

    args = [str(exe), '--exact', 'platform::desktop_test::isolated', '--ignored', '--nocapture']
    env = dict(os.environ, SNAPLING_QA_LIBRARY=str(library), SNAPLING_QA_DESKTOP=name, SNAPLING_QA_HANDLE=str(desktop),
               TEMP=str(folder), TMP=str(folder))
    if live:
        env.pop('SNAPLING_QA_LIBRARY')
    info = process.STARTUPINFO()
    proc, _, pid, _ = process.CreateProcess(str(exe), subprocess.list2cmdline(args),
        None, None, True, subprocess.CREATE_NO_WINDOW, env, str(folder), info)

    def ours(h):
        return h and g.IsWindow(h) and process.GetWindowThreadProcessId(h)[1] == pid

    def locate(cls, title=None):
        h = g.FindWindow(cls, title)
        return h if ours(h) else 0

    def wait(test):
        until = time.monotonic() + (25 if live else 8)
        while time.monotonic() < until:
            if result := test():
                return result
            time.sleep(.035)
        windows = []
        g.EnumWindows(lambda w, _: windows.append([g.GetClassName(w), g.GetWindowText(w),
            g.IsWindowVisible(w)]) if ours(w) else None, None)
        raise RuntimeError('UI timeout', language, process.GetExitCodeProcess(proc), windows)

    def post(h, msg, w=0, l=0):
        assert ours(h)
        g.PostMessage(h, msg, w, l)
        time.sleep(.10)

    def shot(h, tag):
        assert ours(h) and g.IsWindowVisible(h)
        time.sleep(.14)
        _, _, w, height = g.GetClientRect(h)
        assert w and height
        dc = g.GetWindowDC(h)
        screen = win32ui.CreateDCFromHandle(dc)
        mem = screen.CreateCompatibleDC()
        bmp = win32ui.CreateBitmap()
        bmp.CreateCompatibleBitmap(screen, w, height)
        mem.SelectObject(bmp)
        assert u.PrintWindow(h, mem.GetSafeHdc(), 2)
        image = Image.frombuffer('RGB', (w, height), bmp.GetBitmapBits(True), 'raw', 'BGRX', 0, 1)
        mem.DeleteDC()
        screen.DeleteDC()
        g.ReleaseDC(h, dc)
        g.DeleteObject(bmp.GetHandle())
        assert image.getextrema()[0][1] > 170
        if tag:
            image.save(OUT / f'{language}-{tag}.png')
        return image

    host = None
    try:
        host = wait(lambda: locate('Snapling.Light.1', '轻划 · Microsoft Store' if STORE else '轻划'))
        bar = wait(lambda: locate('Snapling.Light.1', '轻划输入栏'))
        edit = wait(lambda: g.FindWindowEx(bar, 0, 'Edit', None))
        assert ours(edit)

        def home():
            post(host, 0x8008)
            wait(lambda: g.IsWindowVisible(bar))

        def switch(index):
            # Only the test binary understands this private message.
            post(host, 0x80bf, 101 + index)
            wait(lambda: json.loads((settings_dir / 'preferences.json').read_text())['language'] == LOCALES[index])

        def enter(text):
            assert g.IsWindowVisible(bar) and ours(edit)
            assert u.SendMessageW(edit, 12, 0, text)
            time.sleep(.10)
            post(edit, 0x100, 13)

        def dialog_body(dialog):
            lines = []

            def read_control(h, _):
                if ours(h) and g.GetClassName(h) == 'Static':
                    buf = ct.create_unicode_buffer(4096)
                    if u.SendMessageW(h, 13, len(buf), buf):
                        lines.append(buf.value)
                return True

            g.EnumChildWindows(dialog, read_control, None)
            return '\n'.join(lines)

        def dismiss(code, part):
            dialog = wait(lambda: locate('#32770'))
            wait(lambda: part in dialog_body(dialog))
            if part == 'Tesseract':
                print(language, dialog_body(dialog).splitlines()[0], flush=True)
            if code in (6, 7):
                assert g.GetDlgItem(dialog, code)
                post(dialog, 0x111, code)
            else:
                post(dialog, 0x10)
            wait(lambda: not g.IsWindow(dialog))

        # The app opens its own first panel. A second queued OPEN could
        # clear the first query after WM_SETTEXT while the app starts up.
        wait(lambda: g.IsWindowVisible(bar))
        if CYCLES:
            import psutil
            instance = psutil.Process(pid)
            def resources(step):
                handle = wt.HANDLE(int(proc))
                print(step, "private MiB", round(instance.memory_info().private / 2**20, 2),
                      "handles", instance.num_handles(), "threads", instance.num_threads(),
                      "GDI", u.GetGuiResources(handle, 0), "USER", u.GetGuiResources(handle, 1),
                      "children", len(instance.children()), flush=True)

            def visible(expected):
                deadline = time.monotonic() + 3
                while bool(g.IsWindowVisible(bar)) != expected:
                    if time.monotonic() >= deadline:
                        raise TimeoutError("Launcher visibility", expected)
                    time.sleep(.001)

            post(edit, 0x100, 27)
            visible(False)
            samples = []
            for i in range(CYCLES + 5):
                if i == 5:
                    resources("warm")
                start = time.perf_counter()
                g.PostMessage(host, 0x800b, 450, 260)
                visible(True)
                # Synchronous WM_GETTEXTLENGTH waits for the native edit thread.
                assert u.SendMessageTimeoutW(edit, 14, 0, 0, 2, 2000, None)
                elapsed = (time.perf_counter() - start) * 1000
                if i >= 5:
                    samples.append(elapsed)
                g.PostMessage(edit, 0x100, 27, 0)
                visible(False)
                if len(samples) and len(samples) % 250 == 0:
                    resources(len(samples))
            samples.sort()
            time.sleep(3)
            resources("idle")
            print(CYCLES, "menu opens ms median, p95, max",
                  *[round(samples[i], 2) for i in ((CYCLES-1)//2, (CYCLES*95-1)//100, -1)])
            assert not instance.children()
            return
        if PROBE:
            aliases = dict(zip(LOCALES, ['助手', 'assistant', 'アシスタント', '도우미']))
            # Enter can arrive before the queued EN_CHANGE on the first query.
            assert u.SendMessageW(edit, 12, 0, 'codetidy')
            g.PostMessage(edit, 0x100, 13, 0)
            popup = wait(lambda: locate('#32768'))
            post(popup, 0x100, 0x28)
            post(popup, 0x100, 13)
            title = code_plugin['actions'][0]
            def prefix():
                buf = ct.create_unicode_buffer(128)
                u.SendMessageW(edit, 13, len(buf), buf)
                return buf.value
            wait(lambda: prefix() == '/ ' + title['locales'].get(language, title['name']) + ' ')
            enter('ordercheck')
            popup = wait(lambda: locate('#32768'))
            hmenu = u.SendMessageW(popup, 0x01e1, 0, 0)  # MN_GETHMENU
            assert u.GetMenuItemCount(hmenu) == 3
            post(popup, 0x100, 0x28)  # Down
            post(popup, 0x100, 13)
            wait(lambda: (folder/'inspection-received').is_file())
            wait(lambda: not g.IsWindow(popup))
            shot(bar, 'workflow-result')
            time.sleep(.15)
            post(edit, 0x100, 27)
            time.sleep(.15)
            if not g.IsWindowVisible(bar):
                home()
            shot(bar, 'assistant')
            enter(aliases[language])
            marker = folder / 'assistant-started'
            wait(lambda: not g.IsWindowVisible(bar) and marker.is_file()
                 and marker.read_text('utf8') == language)
            home()
            enter('/ (128+32)*0.85')
            wait(lambda: g.IsWindowVisible(bar) and (folder / 'draft-received').is_file())
            post(edit, 0x100, 13)
            assert not (folder / 'approved').exists()
            def click_bar(right, top, bottom=False):
                _,_,w,h = g.GetClientRect(bar)
                zoom = u.GetDpiForWindow(bar)/96
                x,y = w-round(right*zoom),round(top*zoom)
                post(bar, 0x201, 1, x|((h-y if bottom else y)<<16))
            click_bar(66,21,True)
            wait(lambda: (folder / 'approved').is_file())
            shot(bar, 'inline-result')
            def draft():
                buf = ct.create_unicode_buffer(128)
                u.SendMessageW(edit, 13, len(buf), buf)
                return buf.value
            w = g.GetClientRect(bar)[2] / (u.GetDpiForWindow(bar)/96)
            click_bar(w-132,21,True)
            wait(lambda: draft()=='136')
            assert u.SendMessageW(edit,12,0,'')
            time.sleep(.16)
            click_bar(131,30)
            time.sleep(.22)
            click_bar(66,21,True)
            wait(lambda: draft()=='6*7')
            assert g.IsWindowVisible(bar)
            # A partial must never edit the field. Cancel, retry and replace
            # only the original selection, even if the caret subsequently moved.
            assert u.SendMessageW(edit,12,0,'A-ab-B')
            time.sleep(.16)
            u.SendMessageW(edit,0xb1,2,4)
            click_bar(96,30)
            time.sleep(.22)
            shot(bar,'inline-preview')
            assert draft()=='A-ab-B'
            post(edit,0x100,27)
            assert draft()=='A-ab-B'
            # Leading whitespace shifts the replacement range. An in-flight
            # recording must be abandoned even though search trims its input.
            click_bar(96,30)
            assert u.SendMessageW(edit,12,0,' A-ab-B')
            time.sleep(.2)
            assert draft()==' A-ab-B'
            assert u.SendMessageW(edit,12,0,'A-ab-B')
            time.sleep(.16)
            u.SendMessageW(edit,0xb1,2,4)
            flag=folder/'fail-mic'
            flag.touch()
            click_bar(96,30)
            time.sleep(.22)
            click_bar(66,21,True)
            time.sleep(.22)
            shot(bar,'inline-retry')
            flag.unlink()
            click_bar(66,21,True)
            time.sleep(.22)
            u.SendMessageW(edit,0xb1,0,0)
            post(edit,0x100,13)
            wait(lambda: draft()=='A-6*7-B')
            assert u.SendMessageW(edit,0xc7,0,0)
            wait(lambda: draft()=='A-ab-B')
            enter('/ capture')
            overlay = wait(lambda: locate('Snapling.Light.1', '框选截图'))
            wait(lambda: g.IsWindowVisible(overlay))
            post(overlay, 0x100, 27)
            wait(lambda: not g.IsWindowVisible(overlay))
            print(language, 'assistant, draft handoff, synthetic capture, pinned launcher and UI locale passed', flush=True)
            home()
        pref = settings_dir / 'preferences.json'
        initial = pref.read_bytes()
        assert ours(host)
        g.PostMessage(host, 0x80bf, 125, 0)
        time.sleep(.02)
        assert u.SendMessageTimeoutW(host, 0, 0, 0, 2, 1000, None)
        dismiss(7, 'Tesseract')  # No. Never open system settings.
        assert pref.read_bytes() == initial
        for command in (114, 123, 156):
            post(host, 0x80bf, command)
        assert json.loads(pref.read_text('utf8')) == {
            'language': language, 'translateTo': 'ko-KR', 'recognize': 'ja-JP', 'fontSize': 26}
        for command in (110, 120, 148):
            post(host, 0x80bf, command)
        assert json.loads(pref.read_text('utf8')) == {
            'language': language, 'translateTo': None, 'recognize': None, 'fontSize': 18}
        home()
        shutil.copyfile(folder / 'reading.png', OUT / f'{language}-reading.png')
        shot(bar, 'home')
        # Exercise real grid hit zones, dragging, persisted view choice and store lifecycle.
        scale = u.GetDpiForWindow(bar) / 96
        def mouse(x,y,message=0x201):
            post(bar, message, int(message != 0x202), round(x*scale) | (round(y*scale)<<16))
        def tile(x):
            mouse(x,103)
            mouse(x,103,0x202)
        def query(text):
            assert u.SendMessageW(edit,12,0,text)
            time.sleep(.15)
        menu = settings_dir / 'menu.json'
        mouse(65,103)
        mouse(195,103,0x200)
        mouse(195,103,0x202)
        wait(lambda: menu.exists() and json.loads(menu.read_text())[1][0] == 'capture')
        mouse(195,103)
        mouse(65,103,0x200)
        mouse(65,103,0x202)
        mouse(420,30)
        wait(lambda: json.loads(menu.read_text())[0])
        home()
        shot(bar,'list')
        mouse(420,30)
        wait(lambda: not json.loads(menu.read_text())[0])
        tile(442)
        cache = settings_dir / 'plugin-index.json'
        wait(cache.exists)
        shot(bar, 'store-live' if live else 'market')
        installed = settings_dir / 'plugins.json'
        if live:
            entries = {p['id']:p for p in json.loads(cache.read_text('utf8'))['plugins']}
            for key in ['example.slug','example.json']:
                query(key)
                post(edit,0x100,13)
                dismiss(6,key)
                wait(lambda:g.IsWindowVisible(bar))
                saved = json.loads(installed.read_text('utf8'))
                current = next(p for p in saved['plugins'] if p['id']==key)
                assert current['version']==entries[key]['version'] and 'steps' in current
                assert not saved['home']
                print(language, 'live',key,current['version'],flush=True)
            query('example.slug')
            post(edit,0x100,13)
            enter('Hello From Snapling')
            shot(bar,'store-live-result')
            return
        baseline = installed.read_bytes()
        query('slug')
        shot(bar,'store-install')
        mouse(458,132)
        dismiss(7,'example.slug')
        wait(lambda:g.IsWindowVisible(bar))
        assert installed.read_bytes() == baseline
        mouse(458,132)
        dismiss(6,'example.slug')
        wait(lambda:g.IsWindowVisible(bar))
        assert json.loads(installed.read_text('utf8'))['plugins'][-1]['version']=='1.0.0'
        def footer(x):
            mouse(x,g.GetClientRect(bar)[3]/scale-21)
        footer(105)
        assert json.loads(installed.read_text('utf8'))['home']==['example.slug']
        mouse(458,132)
        enter('Test My Slug')
        shot(bar,'store-run')
        post(edit,0x100,27)
        publish(slug['version'])
        post(edit,0x100,0x74)
        wait(lambda:json.loads(cache.read_text())['plugins'][0]['version']==slug['version'])
        mouse(354,80)
        shot(bar,'store-update')
        mouse(458,132)
        dismiss(6,'example.slug')
        wait(lambda:g.IsWindowVisible(bar))
        plugins.append(slug)
        assert json.loads(installed.read_text('utf8'))==dict(schema=1,home=['example.slug'],plugins=plugins)
        mouse(60,80)
        footer(105)
        assert not json.loads(installed.read_text('utf8'))['home']
        # A corrupted download is rejected before confirmation.
        publish('1.2.0')
        post(edit,0x100,0x74)
        wait(lambda:json.loads(cache.read_text())['plugins'][0]['version']=='1.2.0')
        package = library / 'plugins/official/example.slug/example.slug.snapling'
        package.write_bytes(package.read_bytes().replace(b'1.2.0',b'1.3.0'))
        post(edit,0x100,13)
        dismiss(1,['校验失败','verification failed','検証に失敗','검증에 실패'][LOCALES.index(language)])
        wait(lambda:g.IsWindowVisible(bar))
        assert json.loads(installed.read_text('utf8'))['plugins']==plugins
        (library/'catalog.json').unlink()
        post(edit,0x100,0x74)
        mouse(60,80)
        query('')
        shot(bar,'store-offline')
        home()
        title = ['关于轻划', 'About Snapling', 'Snapling について', 'Snapling 정보'][LOCALES.index(language)]
        enter(title)
        about_title = title
        if STORE:
            label = ['打开商店更新', 'Store updates', 'ストアで更新', '스토어 업데이트'][LOCALES.index(language)]
            about_title += f' · Microsoft Store · {label}'
        about = wait(lambda: locate('Snapling.Light.1', about_title))
        initial = shot(about, 'about')
        post(about, 0x100, 9)  # Tab focuses Check for updates without contacting the site.
        assert shot(about, 'about-focus').tobytes() != initial.tobytes()
        post(about, 0x100, 27)
        wait(lambda: not g.IsWindow(about) and g.IsWindowVisible(bar))
        restored = ct.create_unicode_buffer(128)
        assert u.SendMessageW(edit, 13, len(restored), restored) and restored.value == title
        home()
        # The logo stays within the first 45 logical pixels on every display.
        offset = round(30 * u.GetDpiForWindow(bar) / 96)
        post(bar, 0x201, 1, offset | (offset << 16))
        about = wait(lambda: locate('Snapling.Light.1', about_title))
        post(about, 0x100, 38)  # From no focus, Up selects Close.
        post(about, 0x100, 13)
        wait(lambda: not g.IsWindow(about) and g.IsWindowVisible(bar))
        enter('plugins')
        first = shot(bar, 'plugins')
        post(edit, 0x100, 0x22)
        second = shot(bar, 'more')
        assert first.size == second.size and first.tobytes() != second.tobytes()
        post(edit, 0x100, 0x21)
        post(edit, 0x100, 9)
        assert shot(bar, 'pinned').height < first.height
        post(edit, 0x100, 9)
        post(edit, 0x100, 9)
        shot(bar, 'imported')
        post(edit, 0x100, 0x70)
        details = wait(lambda: locate('#32770'))
        post(details, 0x10)
        wait(lambda: not g.IsWindow(details))
        enter('slug')
        enter('New  Year 2027')
        before = shot(bar, 'result')
        original = LOCALES.index(language)
        switch((original + 1) % 4)
        changed = shot(bar, 'switch')
        assert before.size == changed.size and changed.tobytes() != before.tobytes()
        query = ct.create_unicode_buffer(128)
        assert u.SendMessageW(edit, 13, len(query), query) and query.value == 'New  Year 2027'
        line = (0, int(before.height * .44), before.width, int(before.height * .69))
        assert before.crop(line).tobytes() == changed.crop(line).tobytes()
        switch(original)
        assert shot(bar, 'back').size == before.size
        post(edit, 0x100, 27)
        assert shot(bar, 'restored').height != before.height
        home()
        enter('model')
        form = wait(lambda: locate('#32770'))
        time.sleep(.45)
        shot(form, 'model')
        if STORE:
            post(form, 0x111, 119)  # Test connection with an empty key. Deny consent.
            consent = ['在线处理授权', 'Online processing consent', 'オンライン処理への同意', '온라인 처리 동의'][LOCALES.index(language)]
            dialog = wait(lambda: locate('#32770', consent))
            post(dialog, 0x111, 7)
            wait(lambda: not g.IsWindow(dialog))
            assert not (settings_dir / 'online-consent-v1').exists()
        post(form, 0x111, 2)
        wait(lambda: not g.IsWindow(form))
        assert json.loads((settings_dir / 'provider.json').read_text())['provider'] == 'offline'
        home()
        enter('hotkey')
        title = ['轻划 · 唤醒与快捷键', 'Snapling · Shortcuts', 'Snapling · 起動とキー設定', 'Snapling · 호출 및 단축키'][LOCALES.index(language)]
        wake = wait(lambda: locate('Snapling.Light.1', title))
        shot(wake, 'shortcuts')
        post(wake, 0x100, 27)
        wait(lambda: not g.IsWindow(wake))
        home()
        enter('lan')
        lan = wait(lambda: locate('Snapling.Transfer.1'))
        time.sleep(.4)
        shot(lan, 'transfer')
        initial_title = g.GetWindowText(lan)
        switch((original + 1) % 4)
        wait(lambda: g.GetWindowText(lan) != initial_title)
        switch(original)
        wait(lambda: g.GetWindowText(lan) == initial_title)
        if lan_test:
            from lan_smoke import transfer
            transfer(host, lan, folder, pid, (wait, post, locate, shot))
        post(lan, 0x100, 27)
        wait(lambda: not g.IsWindow(lan))
        time.sleep(.2)

        # Use a genuine DROPFILES handle scoped to our private desktop.
        # The last group must be confirmed before any change reaches disk.
        catalog = settings_dir / 'plugins.json'
        baseline = catalog.read_bytes()
        drop = folder / 'drop'
        drop.mkdir()
        # Synthetic files and a private test desktop. No real clipboard or user data.
        for capability, term in [('qr-code','qr'), ('text-diff','diff'), ('batch-rename','batchrename'),
                                 ('batch-images','resize'), ('pdf-tools','pdf'), ('clip-shelf','jiantieban'),
                                 ('file-search','wenjiansousuo'), ('recent-shots','jietuhuikan')]:
            home()
            enter(term)
            plugin = next(p for p in plugins if p.get('capability') == capability)
            title = plugin['locales'].get(language, plugin)['name']
            hwnd = wait(lambda: locate('Snapling.Light.1', title))
            wait(lambda: g.IsWindowVisible(hwnd))
            _, _, width, height = g.GetClientRect(hwnd)
            def press(x, y):
                post(hwnd, 0x201, 1, round(x*width/732) | round(y*height/518) << 16)
            inputs = []
            g.EnumChildWindows(hwnd, lambda c, _: inputs.append(c) if g.GetClassName(c)=='Edit' else None, None)
            inputs.sort(key=lambda c: g.GetWindowRect(c)[1::-1])
            def put(i, text):
                u.SendMessageW(inputs[i], 0xb1, 0, -1)  # EM_SETSEL
                u.SendMessageW(inputs[i], 0xc2, 1, text)  # EM_REPLACESEL triggers real edit notifications
                time.sleep(.16)
            def output():
                buf = ct.create_unicode_buffer(2000)
                u.SendMessageW(inputs[-1], 13, len(buf), buf)
                return buf.value
            if term=='jiantieban':
                put(0,'Snapling 中文 · 테스트')
                press(248,180)
                wait(lambda:not output())
                shot(hwnd,'clip-shelf')
            elif term in ('wenjiansousuo','jietuhuikan'):
                Image.new('RGB',(36,24),'green').save(drop/'sample.png')
                put(0,'sample')
                press(110,181)
                time.sleep(.38)
                shot(hwnd,capability)
                if term=='jietuhuikan':
                    press(315,475)
                    def preview_visible():
                        frame = shot(hwnd, None)
                        return frame.getpixel((frame.width//2, frame.height//2)) == (0,128,0)
                    wait(preview_visible)
                    shot(hwnd,'shots-preview')
                    press(315,475)
                (drop/'sample.png').unlink()
            elif term == 'qr':
                put(0, 'https://snapling.net/zh/?q=轻划')
                shot(hwnd, 'qr-preview')
                press(622,476)
                saved = folder/'qa.png'
                wait(lambda: saved.exists() and saved.stat().st_size>0)
                with Image.open(saved) as code:
                    assert code.width == code.height and code.width > 800
                shutil.copyfile(saved, OUT/f'{language}-code.png')
                put(0,'')
                press(234,476)
                wait(lambda: output()=='https://snapling.net/zh/?q=轻划')
            elif term == 'diff':
                put(0,'Snapling\r\nRelease 0.10\r\nBeta')
                put(1,'Snapling\r\nRelease 0.11\r\nReady')
                press(620,475)
                wait(lambda: '−' in output() and '+ ' in output() and 'Ready' in output())
            elif term == 'batchrename':
                item = drop/'Sample.txt'
                item.write_text('safe')
                post(hwnd,0x80c0)
                wait(lambda: '001-Sample.txt' in output())
                shot(hwnd, 'rename-preview')
                press(620,476)
                dismiss(6,'')
                wait(lambda: (drop/'001-Sample.txt').is_file())
                press(480,476)
                dismiss(6,'')
                wait(item.exists)
                assert item.read_text()=='safe'
                item.unlink()
            elif term == 'resize':
                src = drop/'Test.png'
                Image.new('RGB',(1100,550),'orange').save(src)
                post(hwnd,0x80c0)
                put(0,'480')
                press(620,476)
                wait(lambda: '✓' in output())
                dst = drop/'Test-snapling.jpg'
                with Image.open(dst) as converted:
                    assert converted.size==(480,240)
                dst.unlink()
                src.unlink()
            else:
                for n in (1,2):
                    Image.new('RGB',(50*n,50),'navy').save(drop/f'{n}.pdf')
                post(hwnd,0x80c0)
                put(0,'2,1')
                press(620,476)
                dest = folder/'qa.pdf'
                wait(lambda: dest.exists() and dest.stat().st_size>0)
                shutil.copyfile(dest, OUT/f'{language}-merged.pdf')
                for n in (1,2):
                    (drop/f'{n}.pdf').unlink()
            shot(hwnd, capability)
            post(hwnd,0x100,27)
            wait(lambda: not g.IsWindow(hwnd))
        print(language,'eight local tools passed',flush=True)
        # Same drag/drop route as Explorer. Only the native Save As dialog is
        # replaced by a fixed scratch path in the private test binary.
        home()
        enter('SKU')
        title = ['库存核对', 'Inventory check', '在庫照合', '재고 대조'][original]
        stock = wait(lambda: locate('Snapling.Light.1', title))
        search = wait(lambda: g.FindWindowEx(stock, 0, 'Edit', None))
        empty = shot(stock, 'inventory-empty')
        assert not g.IsWindowVisible(search)

        def click(x, y):
            _, _, w, height = g.GetClientRect(stock)
            post(stock, 0x201, 1, round(x*w/880) | round(y*height/618) << 16)

        click(630, 32)
        wait(lambda: g.IsWindowVisible(search))
        example = shot(stock, 'inventory')
        assert empty.tobytes() != example.tobytes()
        click(493, 242)
        assert shot(stock, 'inventory-review').tobytes() != example.tobytes()
        click(155, 319)
        dismiss(1, 'SOCK-2')
        click(70, 242)
        assert u.SendMessageW(search, 12, 0, 'TS-')
        assert shot(stock, 'inventory-filter').tobytes() != example.tobytes()

        def export():
            import zipfile
            from xml.etree import ElementTree
            out = folder / 'report.xlsx'
            click(776, 584)
            wait(lambda: out.exists() and out.stat().st_size and g.IsWindowVisible(search))
            with zipfile.ZipFile(out) as archive:
                assert archive.testzip() is None
                xml = ElementTree.fromstring(archive.read('xl/worksheets/sheet1.xml'))
                assert not xml.findall('.//{*}f')
                data = [[''.join(c.itertext()) for c in row] for row in xml.findall('.//{*}row')]
            out.unlink()
            assert data[0][0] == 'SKU'
            return data[1:]

        filtered = export()
        assert len(filtered) == 1 and filtered[0][:4] == ['TS-001', '48', '45', '-3'], filtered
        click(504, 32)
        wait(lambda: g.IsWindowVisible(search))
        swapped = export()
        assert len(swapped) == 1 and swapped[0][:4] == ['TS-001', '45', '48', '3'], swapped
        click(760, 30)
        wait(lambda: not g.IsWindowVisible(search))
        a, b = drop / 'A 盘点.csv', drop / 'B 재고.tsv'
        a.write_text('SKU,Quantity\n' + ''.join(
            f'{i:05d},5\n' for i in range(4225)), encoding='utf-8-sig')
        b.write_text('Qty\tSKU\n' + ''.join(
            f'{6 if i % 100 == 0 else 5}\t{i:05d}\n' for i in reversed(range(4225))), encoding='utf8')
        post(stock, 0x80c0)
        wait(lambda: g.IsWindowVisible(search))
        assert shot(stock, 'inventory-import').tobytes() != example.tobytes()
        post(stock, 0x100, 0x22)
        shot(stock, 'inventory-page')
        data = export()
        assert len(data) == 43 and all(row[1:4] == ['5', '6', '1'] for row in data), data[:1]
        assert {row[0] for row in data} == {f'{i:05d}' for i in range(0, 4225, 100)}
        a.unlink()
        b.unlink()
        if language == 'zh-CN' and os.environ.get('SNAPLING_TEST_XLSX') == '1':
            from inventory_smoke import workbooks
            workbooks(folder, stock, search, (wait, post, click, shot, dismiss))
        post(stock, 0x100, 27)
        wait(lambda: not g.IsWindow(stock))
        assert catalog.read_bytes() == baseline
        additions = []
        for i in range(5):
            sample = dict(next(p for p in plugins if p['id'] == 'example.slug'),
                          id=f'fixture.number-{i}', name=f'工具 {i}', aliases=[f'fixture{i}'])
            sample.pop('locales')
            additions.append(sample)
            (drop / f'テスト {i} 한글.snapling').write_text(json.dumps(sample), encoding='utf8')
        home()
        enter('plugins')
        bad = drop / 'z.snapling'
        bad.write_text('{}')
        post(host, 0x80c0)
        dismiss(1, bad.name)
        wait(lambda: g.IsWindowVisible(bar))
        assert catalog.read_bytes() == baseline
        bad.unlink()
        for decision in (7, 6):
            post(host, 0x80c0)
            dismiss(6, additions[0]['id'])
            assert catalog.read_bytes() == baseline
            dismiss(decision, additions[-1]['id'])
            wait(lambda: g.IsWindowVisible(bar))
            if decision == 7:
                assert catalog.read_bytes() == baseline
        plugins.extend(additions)
        assert json.loads(catalog.read_text('utf8'))['plugins'] == plugins
        after = catalog.read_bytes()
        post(host, 0x80c0)
        unchanged = ['无需重复导入', 'Already installed', '同じ内容', '같은 내용']
        dismiss(1, unchanged[original])
        wait(lambda: g.IsWindowVisible(bar))
        assert catalog.read_bytes() == after

        home()
        enter('lan')
        again = wait(lambda: locate('Snapling.Transfer.1'))
        if lan_test:
            post(host, 0x8006)
            wait(lambda: not g.IsWindow(again) and not g.IsWindow(host))
        else:
            post(again, 0x10)
            wait(lambda: not g.IsWindow(again))
        time.sleep(.2)
        assert json.loads((settings_dir / 'plugins.json').read_text('utf8'))['plugins'] == plugins
        if STORE:
            assert not list(folder.glob('*.json'))
    finally:
        if ours(host):
            if dialog := locate('#32770'):
                post(dialog, 0x10)
            post(host, 0x8006)
        # Wait for the actual event loop to return and destroy every window,
        # then dispose of the dedicated libtest worker on its private desktop.
        # Windows can block a test worker migrating back to its old desktop.
        import win32api
        try:
            marker = folder / 'ui-closed'
            wait(lambda: marker.exists() and marker.read_bytes() == b'ok')
            assert not ours(host)
            if win32event.WaitForSingleObject(proc, 300) == 0:
                assert process.GetExitCodeProcess(proc) == 0
        finally:
            if win32event.WaitForSingleObject(proc, 0) != 0:
                win32api.TerminateProcess(proc, 0)
                assert win32event.WaitForSingleObject(proc, 3000) == 0
        # This generated directory is private to the current test process.
        assert folder.resolve().parent == OUT.resolve() and folder.name == name
        for attempt in range(30):
            try:
                shutil.rmtree(folder)
                break
            except PermissionError:
                if attempt == 29:
                    raise
                time.sleep(.1)
    print(language, "passed", flush=True)


if __name__ == '__main__':
    if len(sys.argv) == 3:
        launch(sys.argv[1], sys.argv[2])
    else:
        test_app = sys.argv[1] if len(sys.argv) == 2 else build()
        if not 0 <= CYCLES <= 10000:
            raise ValueError("SNAPLING_QA_CYCLES must be in 0..10000")
        for tag in LOCALES[:1] if CYCLES else LOCALES:
            subprocess.run([sys.executable, '-X', 'utf8', __file__, test_app, tag],
                           check=True, timeout=90+CYCLES//10)
