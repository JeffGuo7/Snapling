"""Drive only the Snapling windows. Never move the pointer or write to the clipboard."""
import pathlib, os, time, ctypes, subprocess as sp
import win32gui as gui, win32process, win32con as wm, psutil
from PIL import ImageGrab
u=ctypes.windll.user32
u.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
root=pathlib.Path(__file__).resolve().parent
app=pathlib.Path(os.environ['LOCALAPPDATA'])/'Programs/Snapling/snapling.exe'
def wait(check,n=5):
    deadline=time.monotonic()+n
    while time.monotonic()<deadline:
        v=check()
        if v:return v
        time.sleep(.025)
    raise RuntimeError('timeout '+str(check))
def own(name):
    h=gui.FindWindow('Snapling.Light.1',name)
    return h if h and win32process.GetWindowThreadProcessId(h)[1]==p.pid else None
def grab(name):
    time.sleep(.18)
    assert gui.IsWindowVisible(bar)
    a,b,c,d=gui.GetWindowRect(bar)
    assert all(gui.GetAncestor(gui.WindowFromPoint(pt),2)==bar for pt in [(a+10,b+10),(c-10,d-10)])
    ImageGrab.grab((a,b,c,d),all_screens=True).save(root/'target'/name)
def send(h,msg,w=0,l=0):gui.PostMessage(h,msg,w,l)
def height():
    a,b,c,d=gui.GetWindowRect(bar)
    return d-b
def run():
    global bar
    wait(lambda:own('轻划'))
    host=own('轻划')
    bar=wait(lambda:own('轻划输入栏'))
    edit=wait(lambda:gui.FindWindowEx(bar,0,'EDIT',None))
    time.sleep(.25)
    proc=psutil.Process(p.pid)
    print('idle MiB',round(proc.memory_info().rss/1048576,2))
    seq=u.GetClipboardSequenceNumber()
    send(host,wm.WM_HOTKEY,4)
    wait(lambda:gui.IsWindowVisible(bar))
    grab("bar-empty.png")
    print('bar',gui.GetWindowRect(bar),'foreground',gui.GetForegroundWindow()==bar)
    initial=height()
    for word,name in [('Settings','bar-word.png'),('Please send me the file.','bar-result.png')]:
        gui.SendMessage(edit,wm.WM_SETTEXT,0,word)
        wait(lambda:height()==initial)
        time.sleep(.08)
        send(edit,wm.WM_KEYDOWN,13)
        wait(lambda:height()>initial)
        grab(name)
        print('result',name,height())
    send(edit,wm.WM_KEYDOWN,27)
    wait(lambda:not gui.IsWindowVisible(bar))
    assert gui.SendMessage(edit,wm.WM_GETTEXTLENGTH,0,0)==0
    sp.run([str(app)],creationflags=0x08000000,timeout=4,check=True)
    wait(lambda:gui.IsWindowVisible(bar))
    a,b,c,d=gui.GetWindowRect(bar)
    send(bar,wm.WM_LBUTTONDOWN,1, ((d-b)//2<<16)|int((c-a)*.735))
    overlay=own('框选截图')
    wait(lambda:gui.IsWindowVisible(overlay))
    try:
        assert not gui.IsWindowVisible(bar)
        print('screenshot',gui.GetWindowRect(overlay))
    finally:send(overlay,wm.WM_KEYDOWN,27)
    wait(lambda:not gui.IsWindowVisible(overlay))
    print('clipboard unchanged',u.GetClipboardSequenceNumber()==seq)
if __name__=='__main__':
    import json
    assert json.loads((app.parent/'provider.json').read_text(encoding='utf8'))['provider']=='offline', 'Select the optional offline component for this test'
    assert not gui.FindWindow('Snapling.Light.1','轻划')
    p=sp.Popen([str(app),'--diagnose'],stdout=sp.PIPE,stderr=sp.PIPE,creationflags=0x08000000)
    try:run()
    finally:
        if own('轻划'):send(own('轻划'),0x8006)
        print(p.communicate(timeout=4))
