"""Optional loopback test for windows-smoke.py. Use synthetic files only."""
import ctypes as ct
import os
from pathlib import Path
import time


def transfer(host, hwnd, folder, pid, helpers):
    import cv2
    import numpy as np
    import psutil
    import win32gui as gui
    from playwright.sync_api import sync_playwright

    wait, post, locate, shot = helpers
    scale = gui.GetClientRect(hwnd)[2] / 424

    def click(x, y):
        value = round(x * scale) + (round(y * scale) << 16)
        # Queue down + up together before the private desktop emits a leave.
        assert gui.IsWindow(hwnd)
        gui.PostMessage(hwnd, 0x201, 1, value)
        post(hwnd, 0x202, 0, value)

    def choose(title, path):
        dialog = wait(lambda: locate('#32770', title))

        def ready():
            edits = []

            def find_edit(handle, _):
                if gui.GetClassName(handle) == 'Edit' and gui.IsWindowVisible(handle):
                    edits.append(handle)

            gui.EnumChildWindows(dialog, find_edit, None)
            return edits[-1] if edits else None

        edit = wait(ready)
        time.sleep(.3)
        assert ct.windll.user32.SendMessageW(edit, 12, 0, str(path))
        time.sleep(.13)
        post(gui.GetDlgItem(dialog, 1), 0xf5)
        wait(lambda: not gui.IsWindow(dialog))

    def worker():
        return next((p for p in psutil.Process(pid).children()
                     if p.name().lower() == 'node.exe'), None)

    def minimize():
        post(hwnd, 0x112, 0xf020)
        wait(lambda: gui.IsIconic(hwnd))

    def restore():
        post(hwnd, 0x112, 0xf120)
        wait(lambda: not gui.IsIconic(hwnd))

    child = wait(worker)

    def listeners():
        return [s.laddr.ip for s in child.net_connections(kind='tcp') if s.status == 'LISTEN']

    assert not listeners()
    minimize()
    wait(lambda: not worker())
    restore()
    child = wait(worker)
    time.sleep(.45)
    assert not listeners()
    post(hwnd, 0x100, 13)
    wait(lambda: gui.GetClientRect(hwnd)[3] == round(456 * scale))
    assert listeners() == ['127.0.0.1']
    image = shot(hwnd, None)
    crop = image.crop(tuple(round(n * scale) for n in (18, 62, 170, 214)))
    enlarged = cv2.resize(np.array(crop), None, fx=4, fy=4, interpolation=cv2.INTER_NEAREST)
    url, _, _ = cv2.QRCodeDetector().detectAndDecode(enlarged)
    assert url.startswith('http://127.0.0.1:')
    guest_data = '轻划 · 手机发送 · 日本語 · 한국어'.encode()
    local_data = b'Local example content\n' * 4096
    sample = folder / '来自电脑.txt'
    sample.write_bytes(local_data)
    with sync_playwright() as pw:
        browser = pw.chromium.launch(executable_path=os.getenv("SNAPLING_CHROMIUM"))
        peer = browser.new_page(viewport={'width': 390, 'height': 840}, is_mobile=True,
                                has_touch=True, locale='ko-KR')
        errors = []
        peer.on("pageerror", lambda e: errors.append(str(e)))
        peer.set_default_timeout(8500)
        minimize()
        assert listeners() == ['127.0.0.1']
        peer.goto(url)
        peer.locator('#choose').wait_for()
        assert peer.locator('html').get_attribute('lang') == 'ko'
        peer.locator('#pick').set_input_files({'name': '来自手机.txt',
                                               'mimeType': 'text/plain', 'buffer': guest_data})
        peer.get_by_text('来自手机.txt', exact=True).wait_for()
        time.sleep(.25)
        restore()
        assert worker() == child and listeners() == ['127.0.0.1']
        saved = folder / 'saved.txt'
        click(309, 283)
        choose('另存为新文件', saved)
        wait(lambda: saved.is_file() and saved.read_bytes() == guest_data)
        time.sleep(.25)
        click(340, 229)
        choose('选择要发送的文件', sample)
        peer.get_by_text('来自电脑.txt', exact=True).wait_for()
        with peer.expect_download() as download:
            peer.locator('#files .file').filter(has_text='来自电脑.txt').locator('a').click()
        assert Path(download.value.path()).read_bytes() == local_data
        for lang in ['en', 'ja', 'ko', 'zh']:
            peer.select_option('#locale', lang)
            assert peer.locator('html').get_attribute('lang') == lang
            assert not peer.locator('#toast').is_visible()
            assert peer.locator('#files .file').count() == 2
            assert (peer.locator('#choose').inner_text() == '选择文件') == (lang == 'zh')
            for width in [320, 390, 740]:
                peer.set_viewport_size({'width': width, 'height': 840})
                assert peer.evaluate("document.body.scrollWidth <= innerWidth")
                if width == 390:
                    peer.screenshot(path=folder.parent / ('mobile-' + lang + '.png'), full_page=True)
        # An app-level quit must ask about unsaved files too. Declining
        # leaves the same live connection, link and files untouched.
        minimize()
        post(host, 0x8006)
        confirm = wait(lambda: locate('#32770', '轻划 · 局域网传文件'))
        post(gui.GetDlgItem(confirm, 7), 0xf5)
        wait(lambda: not gui.IsWindow(confirm) and not gui.IsIconic(hwnd))
        assert gui.IsWindow(host) and child.is_running() and listeners() == ['127.0.0.1']
        peer.reload()
        peer.get_by_text('来自电脑.txt', exact=True).wait_for()
        assert peer.locator('#files .file').count() == 2
        for _ in range(3):
            click(350, 176)
            time.sleep(.4)
            if dlg := locate('#32770', '轻划 · 局域网传文件'):
                break
        assert dlg
        post(gui.GetDlgItem(dlg, 6), 0xf5)
        wait(lambda: gui.GetClientRect(hwnd)[3] == round(304 * scale))
        assert not listeners()
        minimize()
        wait(lambda: not worker())
        wait(lambda: not list(folder.glob('snapling-lan-*')))
        peer.locator('#closed').wait_for(timeout=12000)
        assert not errors, errors
        browser.close()
    print("Idle suspend/resume, active minimize, quit cancellation, private loopback QR, two-way bytes, mobile languages, disconnect and cleanup passed", flush=True)
