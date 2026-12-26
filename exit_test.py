"""Integration checks for the two exit buttons and provider dialog. Use a test desktop."""
import ctypes, pathlib, sys, time, subprocess
import win32gui as gui, win32con as wm, win32process

ctypes.windll.user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
exe = pathlib.Path(sys.argv[1]).resolve()
assert exe.name == 'snapling.exe' and not gui.FindWindow('Snapling.Light.1','轻划')

def wait(test, timeout=8):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        value = test()
        if value:
            return value
        time.sleep(.02)
    raise TimeoutError(test)

def window(name, cls='Snapling.Light.1'):
    h = gui.FindWindow(cls, name)
    if h and win32process.GetWindowThreadProcessId(h)[1] == app.pid:
        return h

def footer(x):
    width=gui.GetClientRect(bar)[2]
    gui.PostMessage(bar,wm.WM_LBUTTONDOWN,1,(round(197*width/516)<<16)|round(x*width/516))

def test_panel():
    for x in (414,407):
        gui.PostMessage(host,0x800b,410,290)
        wait(lambda:gui.IsWindowVisible(bar))
        w=gui.GetClientRect(bar)[2]
        y=25 if x==414 else 197
        gui.PostMessage(bar,wm.WM_LBUTTONDOWN,1,(round(y*w/440)<<16)|round(x*w/440))
        if x==414:
            wait(lambda:not gui.IsWindowVisible(bar))
            assert app.poll() is None
            print('Close hides the panel and keeps the app alive')
    assert app.wait(4)==0
    print('Panel exit closed app')

def test_bar():
    gui.PostMessage(host,wm.WM_HOTKEY,4,0)
    wait(lambda:gui.IsWindowVisible(bar))
    footer(415)
    dlg=wait(lambda:window('轻划 · 翻译模型','#32770'))
    wait(lambda:gui.IsWindowVisible(dlg))
    time.sleep(.15)
    combo=gui.GetDlgItem(dlg,110)
    models=gui.GetDlgItem(dlg,111)
    secret=gui.GetDlgItem(dlg,112)
    ocr=gui.GetDlgItem(dlg,116)
    assert gui.SendMessage(ocr,wm.CB_GETCOUNT,0,0)==4
    if __import__("os").environ.get("SNAPLING_DESKTOP"):
        assert gui.SendMessage(ocr,wm.CB_GETCURSEL,0,0)==0
        print('Legacy config defaults to local OCR')
    for index,minimum in [(0,2),(1,3),(2,1)]:
        gui.SendMessage(combo,wm.CB_SETCURSEL,index,0)
        gui.SendMessage(dlg,wm.WM_COMMAND,(1<<16)|110,combo)
        count=gui.SendMessage(models,wm.CB_GETCOUNT,0,0)
        print('Provider',index,'models',count)
        assert count>=minimum
        assert bool(gui.IsWindowEnabled(secret))==(index!=2)
        assert gui.GetWindowLong(secret,wm.GWL_STYLE)&wm.ES_PASSWORD
        assert gui.SendMessage(secret,wm.WM_GETTEXTLENGTH,0,0)==0
    gui.PostMessage(dlg,wm.WM_COMMAND,2,0)
    wait(lambda:gui.IsWindowVisible(bar) and not gui.IsWindow(dlg))
    time.sleep(.15)
    assert gui.IsWindowVisible(bar)
    footer(483)
    assert app.wait(4)==0
    print('Bar exit closed app')

for test in (test_panel,test_bar):
    app=subprocess.Popen([str(exe),'--diagnose'],creationflags=0x08000000,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    try:
        host=wait(lambda:window('轻划'))
        bar=wait(lambda:window('轻划输入栏'))
        time.sleep(.2)
        test()
    finally:
        if window('轻划'):
            gui.PostMessage(window('轻划'),0x8006,0,0)
        try:
            print(app.communicate(timeout=3))
        except subprocess.TimeoutExpired:
            app.kill()
            app.wait()
