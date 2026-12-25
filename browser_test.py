"""Optional Windows integration test. Runs a blank Edge profile to report whether Edge exposes TextPattern."""
import pathlib, subprocess, time, sys, os, win32process, win32event, win32gui
base=pathlib.Path(__file__).resolve().parent
os.chdir(base)
def start(args):
    s=win32process.STARTUPINFO()
    s.dwFlags=1
    s.wShowWindow=4
    return win32process.CreateProcess(None,subprocess.list2cmdline([str(x) for x in args]),None,None,False,0,None,str(base),s)[0]
def windows():
    result=[]
    def visit(hwnd,_):
        if win32process.GetWindowThreadProcessId(hwnd)[1]==win32process.GetProcessId(edge) and 'SnaplingFixture' in win32gui.GetWindowText(hwnd):
            result.append(hwnd)
        return True
    win32gui.EnumWindows(visit,None)
    return result
page=base/'target/fixture.html'
page.write_text('''<!DOCTYPE html><meta charset="utf-8"><title>SnaplingFixture</title>
<style>body{margin:0;padding:45px;font:32px Arial;height:700px}p{margin:0}</style>
<p id="src">Selected sample text</p>
<script>function select(){window.getSelection().selectAllChildren(document.querySelector('p'))}select();setInterval(select,350)</script>''',encoding='utf8')
flag=base/'target/edge-selection-ok'
flag.unlink(missing_ok=True)
profile=base/'target/fixture-profile-main'
exe=pathlib.Path(os.environ['ProgramFiles(x86)'])/'Microsoft/Edge/Application/msedge.exe'
edge=start([exe,'--user-data-dir='+str(profile),'--no-first-run','--no-default-browser-check','--disable-background-networking','--disable-sync','--disable-extensions','--disable-background-mode','--disable-backgrounding-occluded-windows','--window-position=-29000,-29000','--window-size=880,620','--app='+page.as_uri()])
try:
    for _ in range(40):
        time.sleep(.25)
        if any('SnaplingFixture' in win32gui.GetWindowText(h) for h in windows()):break
    print('fixture ready',any('SnaplingFixture' in win32gui.GetWindowText(h) for h in windows()))
    time.sleep(1)
    binary=max((p for p in (base/'target/release/deps').glob('snapling-*.exe') if b'browser_selection' in p.read_bytes()),key=lambda p:p.stat().st_mtime)
    fixture=next(h for h in windows() if 'SnaplingFixture' in win32gui.GetWindowText(h))
    win32gui.SetWindowPos(fixture,1,200,200,880,620,0x10)
    win32gui.ShowWindow(fixture,4)
    win32gui.SetWindowPos(fixture,1,200,200,880,620,0x10)
    time.sleep(2)
    win32gui.EnumChildWindows(fixture,lambda h,a:print(win32gui.GetClassName(h)),None)
    print(win32gui.GetWindowRect(fixture),win32gui.IsIconic(fixture))
    r=subprocess.run([binary,'--ignored','browser_selection','--nocapture'],env=dict(os.environ,SNAPLING_FIXTURE=str(int(fixture))),timeout=12,capture_output=True)
    print(r.stderr.decode('utf-8','replace'))
    r.check_returncode()
finally:
    for h in windows():
        win32gui.PostMessage(h,16,0,0)
    win32event.WaitForSingleObject(edge,3000)

print("Direct UIA selection:",flag.exists())
