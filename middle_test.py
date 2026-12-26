"""Windows interactive smoke test. Run with Snapling open and the desktop idle.
A small test window under the stationary pointer receives the simulated middle clicks.
The script never moves the cursor. It sends panel actions only to the app under test.
"""
import ctypes
import os
import pathlib
import sys
import time
import psutil
import win32api as api
import win32con as wm
import win32gui as gui
import win32process
from PIL import ImageGrab

user = ctypes.windll.user32
user.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
root = pathlib.Path(__file__).resolve().parent
host = gui.FindWindow('Snapling.Light.1', '轻划')
assert host
pid = win32process.GetWindowThreadProcessId(host)[1]
app = psutil.Process(pid)
assert pathlib.Path(app.exe()).name.lower() == 'snapling.exe'

def handle(name):
    h = gui.FindWindow('Snapling.Light.1', name)
    assert h and win32process.GetWindowThreadProcessId(h)[1] == pid
    return h

pop, bar, overlay = map(handle, ['划词翻译', '轻划输入栏', '框选截图'])
assert not any(gui.IsWindowVisible(h) for h in (pop,bar,overlay))

def wait(check, timeout=1.2):
    start = time.monotonic()
    while not check():
        gui.PumpWaitingMessages()
        if time.monotonic()-start>timeout:
            raise RuntimeError('Timed out waiting for ' + repr(check))
        time.sleep(.004)

def middle():
    assert api.GetCursorPos()==point and gui.WindowFromPoint(point)==fixture, 'Pointer left test window'
    assert not any(api.GetAsyncKeyState(k)<0 for k in [1,2,4,16,17,18,91,92])
    api.mouse_event(wm.MOUSEEVENTF_MIDDLEDOWN,0,0,0,0)
    api.mouse_event(wm.MOUSEEVENTF_MIDDLEUP,0,0,0,0)

def button(y):
    a,b,c,d=gui.GetWindowRect(bar)
    assert gui.IsWindowVisible(bar)
    msg=(round(y*(c-a)/440)<<16)|round((c-a)/3)
    gui.PostMessage(bar,wm.WM_LBUTTONDOWN,1,msg)
    gui.PostMessage(bar,wm.WM_LBUTTONUP,0,msg)

wait(lambda: ((api.GetTickCount()-api.GetLastInputInfo())&0xffffffff)>1500, 30)
point=api.GetCursorPos()
fixture=gui.CreateWindowEx(wm.WS_EX_TOPMOST|wm.WS_EX_TOOLWINDOW|wm.WS_EX_NOACTIVATE,
    'BUTTON','Snapling',wm.WS_POPUP|wm.BS_PUSHBUTTON,point[0]-64,point[1]-24,
    128,48,0,0,api.GetModuleHandle(None),None)
try:
    gui.ShowWindow(fixture,wm.SW_SHOWNOACTIVATE)
    gui.UpdateWindow(fixture)
    time.sleep(.06)
    seq=user.GetClipboardSequenceNumber()
    before=gui.GetForegroundWindow()
    threads=app.num_threads()
    start=time.perf_counter()
    middle()
    if '--baseline' in sys.argv:
        time.sleep(.32)
        print('Original build, popup visible:',bool(gui.IsWindowVisible(pop)))
        assert not gui.IsWindowVisible(pop)
    else:
        wait(lambda:gui.IsWindowVisible(bar))
        print('Panel visible after',round((time.perf_counter()-start)*1000,1),'ms')
        time.sleep(.1)
        assert gui.GetForegroundWindow()==bar
        assert seq==user.GetClipboardSequenceNumber()
        assert not app.children()
        print('Search focused, clipboard retained, no model process. Threads:',threads,app.num_threads())
        a,b,c,d=gui.GetWindowRect(bar)
        assert a-4<=point[0]<=c+4 and min(abs(point[1]-b),abs(point[1]-d))<100
        if all(gui.GetAncestor(gui.WindowFromPoint(p),2)==bar for p in [(a+12,b+12),(c-12,d-12)]):
            (root/'target').mkdir(exist_ok=True)
            ImageGrab.grab((a,b,c,d),all_screens=True).save(root/'target/middle-test.png')
        middle()
        wait(lambda:not gui.IsWindowVisible(bar))
        assert gui.GetForegroundWindow()==before
        print("Second click dismissed panel and restored focus")
        if '--actions' in sys.argv:
            middle()
            wait(lambda:gui.IsWindowVisible(bar))
            button(92)
            wait(lambda:gui.GetClientRect(bar)[3]<(d-b)*.6)
            print('Translation input visible')
            middle()
            wait(lambda:not gui.IsWindowVisible(bar))
            middle()
            wait(lambda:gui.IsWindowVisible(bar))
            button(141)
            wait(lambda:gui.IsWindowVisible(overlay))
            print('Screenshot overlay visible',gui.GetWindowRect(overlay))
            gui.PostMessage(overlay,wm.WM_KEYDOWN,27,0)
            wait(lambda:not gui.IsWindowVisible(overlay))
finally:
    gui.DestroyWindow(fixture)
    if any(gui.IsWindowVisible(h) for h in (pop,bar,overlay)):
        gui.PostMessage(host,0x8004,0,0)
