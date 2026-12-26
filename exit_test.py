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
    dlg=wait(lambda:window('轻划 · 模型设置','#32770'))
    wait(lambda:gui.IsWindowVisible(dlg))
    time.sleep(.15)
    services=gui.GetDlgItem(dlg,110)
    search=gui.GetDlgItem(dlg,117)
    model=gui.GetDlgItem(dlg,111)
    secret=gui.GetDlgItem(dlg,112)
    ocr=gui.GetDlgItem(dlg,116)
    def caption(control):
        buf=ctypes.create_unicode_buffer(1025)
        ctypes.windll.user32.SendMessageW(control,wm.WM_GETTEXT,1025,buf)
        return buf.value
    def set_text(control,text):
        ctypes.windll.user32.SendMessageW(control,wm.WM_SETTEXT,0,text)
    def choose(row):
        gui.SendMessage(services,wm.LB_SETCURSEL,row,0)
        gui.SendMessage(dlg,wm.WM_COMMAND,(1<<16)|110,services)
    catalog=__import__('json').loads((exe.parent/'kernel'/'models.json').read_text(encoding='utf8'))
    ids=[item['id'] for item in __import__('json').loads(pathlib.Path('kernel/providers.json').read_text(encoding='utf8'))]
    assert gui.SendMessage(services,wm.LB_GETCOUNT,0,0)==len(ids)
    if __import__("os").environ.get("SNAPLING_DESKTOP"):
        assert caption(ocr)=='自动（仅本机）',caption(ocr)
        print('Legacy config defaults to local OCR')
    for i,provider in enumerate(ids):
        choose(i)
        current=caption(model)
        assert current in catalog.get(provider,['OPUS-MT  ·  中英双向']),(i,current)
        assert bool(gui.IsWindowVisible(secret))==(provider!='offline')
        assert gui.GetWindowLong(secret,wm.GWL_STYLE)&wm.ES_PASSWORD
        assert gui.SendMessage(secret,wm.WM_GETTEXTLENGTH,0,0)==0
        if provider!='offline': set_text(secret,'test-placeholder')
    print('Provider switching and secret isolation passed',len(ids))
    for text in ('not-a-provider', 'still-not-a-provider'):
        set_text(search,text)
        assert not gui.IsWindowVisible(services)
    set_text(search,'谷歌')
    assert gui.IsWindowVisible(services)
    assert gui.SendMessage(services,wm.LB_GETCOUNT,0,0)==1
    choose(0)
    assert caption(model) in catalog['google']
    set_text(search,'')
    choose(0)
    time.sleep(.12)
    gui.PostMessage(dlg,wm.WM_COMMAND,111,model)
    picker=wait(lambda:gui.FindWindowEx(dlg,0,'#32770','选择模型'))
    wait(lambda:gui.IsWindowVisible(picker))
    time.sleep(.12)
    assert gui.IsWindowEnabled(dlg)
    names=gui.GetDlgItem(picker,110)
    query=gui.GetDlgItem(picker,117)
    set_text(query,'NOT-A-MODEL')
    assert gui.SendMessage(names,wm.LB_GETCOUNT,0,0)==0
    assert not gui.IsWindowVisible(names)
    set_text(query,'PRO')
    assert gui.IsWindowVisible(names)
    assert gui.SendMessage(names,wm.LB_GETCOUNT,0,0)==1
    gui.PostMessage(query,wm.WM_KEYDOWN,wm.VK_RETURN,0)
    wait(lambda:not gui.IsWindowVisible(picker))
    wait(lambda:caption(model)=='deepseek-v4-pro',timeout=1)
    print('Search, model selection and Enter passed')
    choose(ids.index('openrouter'))
    gui.PostMessage(model,wm.BM_CLICK,0,0)
    picker=wait(lambda:gui.FindWindowEx(dlg,0,'#32770','选择模型'))
    wait(lambda:gui.IsWindowVisible(picker))
    query=gui.GetDlgItem(picker,117)
    assert gui.IsWindowEnabled(dlg)
    names=gui.GetDlgItem(picker,110)
    assert gui.SendMessage(names,wm.LB_GETCOUNT,0,0)==len(catalog['openrouter'])
    target=catalog['openrouter'][-1]
    set_text(query,target)
    time.sleep(.15)
    row=next(i for i in range(gui.SendMessage(names,wm.LB_GETCOUNT,0,0)) if gui.SendMessage(names,wm.LB_GETITEMDATA,i,0)==len(catalog['openrouter'])-1)
    location=16|((row*gui.SendMessage(names,wm.LB_GETITEMHEIGHT,0,0)+10)<<16)
    gui.PostMessage(names,wm.WM_LBUTTONDOWN,1,location)
    gui.PostMessage(names,wm.WM_LBUTTONUP,0,location)
    wait(lambda:not gui.IsWindowVisible(picker),timeout=2)
    wait(lambda:caption(model)==target,timeout=1)
    print('Filtered mouse selection passed',len(catalog['openrouter']))
    def reopen():
        gui.PostMessage(model,wm.BM_CLICK,0,0)
        wait(lambda:gui.IsWindowVisible(picker))
        assert caption(query)==''
        assert gui.SendMessage(names,wm.LB_GETCOUNT,0,0)==len(catalog['openrouter'])
        assert gui.SendMessage(names,wm.LB_GETCURSEL,0,0)==len(catalog['openrouter'])-1
    reopen()
    gui.PostMessage(query,wm.WM_KEYDOWN,wm.VK_ESCAPE,0)
    wait(lambda:not gui.IsWindowVisible(picker))
    assert gui.IsWindowVisible(dlg)
    reopen()
    gui.PostMessage(model,wm.BM_CLICK,0,0)
    wait(lambda:not gui.IsWindowVisible(picker))
    reopen()
    gui.SendMessage(services,wm.LB_SETTOPINDEX,0,0)
    gui.PostMessage(services,wm.WM_LBUTTONDOWN,1,20|(12<<16))
    gui.PostMessage(services,wm.WM_LBUTTONUP,0,20|(12<<16))
    wait(lambda:not gui.IsWindowVisible(picker) and caption(model)=='deepseek-v4-pro')
    print('Picker reuse, Esc, toggle and direct provider switch passed')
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
