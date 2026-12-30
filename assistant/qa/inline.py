"""Test the real launcher protocol with a disposable profile and no network or microphone."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading

EXE = Path(__file__).resolve().parents[1] / 'target/debug' / (
    'snapling-hub.exe' if os.name == 'nt' else 'snapling-hub')


def turn(env, lang, text):
    with subprocess.Popen([EXE, '--lang', lang, '--return-tool', '--inline'],
                          env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
        timeout = threading.Timer(20, child.kill)
        timeout.start()
        try:
            child.stdin.write((json.dumps(text) + '\n').encode())
            child.stdin.flush()
            reply = json.loads(child.stdout.readline())
            # Closing the launcher during review is never an approval.
            child.stdin.close()
            assert child.wait(10) == 0 and child.stdout.read() == b''
            return reply
        finally:
            timeout.cancel()
            if child.poll() is None:
                child.kill()


with tempfile.TemporaryDirectory() as root:
    env = dict(os.environ, LOCALAPPDATA=root, HOME=root, XDG_CONFIG_HOME=root, XDG_DATA_HOME=root)
    folder = Path(root) / {'win32': 'Programs/Snapling', 'darwin': 'Library/Application Support/Snapling',
                           'linux': 'snapling'}[sys.platform]
    folder.mkdir(parents=True)
    plugin = dict(schema=1, id='custom.upper', name='大写', version='1.0.0', description='Test',
                  aliases=['uppercase'], icon='text', steps=['trim', 'upper'])
    (folder / 'plugins.json').write_text(json.dumps(dict(schema=1, home=[], plugins=[plugin])), 'utf8')
    for language in ['zh-CN', 'en-US', 'ja-JP', 'ko-KR']:
        assert turn(env, language, '6*7')['output'] == '42'
        assert turn(env, language, 'capture') == {'handoff': 'capture'}
    assert turn(env, 'zh-CN', '帮我算一下一百二十八乘以零点八五')['output'] == '108.8'
    assert turn(env, 'zh-CN', '帮我大写snapling')['output'] == 'SNAPLING'
    review = turn(env, 'zh-CN', '文件列表')
    assert review['ticket'] == 1 and 'system.files' in review['review']
    print('Inline protocol passed in four locales, including plugin dispatch and cancellation.')
