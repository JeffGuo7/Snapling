"""Drive only the Snapling windows. Never move the pointer or write to the clipboard."""
import sys, win32ui, pathlib, os, time, ctypes, subprocess as sp
import win32gui as gui, win32process, win32con as wm, psutil
from PIL import Image
u=ctypes.windll.user32
u.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
root=pathlib.Path(__file__).resolve().parent
app=pathlib.Path(sys.argv[1]).resolve() if len(sys.argv)>1 else pathlib.Path(os.environ['LOCALAPPDATA'])/'Programs/Snapling/snapling.exe'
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
    _,_,w,h=gui.GetClientRect(bar)
    dc=gui.GetDC(bar)
    src=win32ui.CreateDCFromHandle(dc)
    dest=src.CreateCompatibleDC()
    bmp=win32ui.CreateBitmap()
    bmp.CreateCompatibleBitmap(src,w,h)
    old=dest.SelectObject(bmp)
    try:
        assert u.PrintWindow(bar,dest.GetSafeHdc(),3)
        shot=Image.frombuffer("RGB",(w,h),bmp.GetBitmapBits(True),"raw","BGRX",0,1)
        assert shot.getbbox()
        shot.save(root/'target'/name)
    finally:
        dest.SelectObject(old)
        gui.DeleteObject(bmp.GetHandle())
        dest.DeleteDC()
        src.DeleteDC()
        gui.ReleaseDC(bar,dc)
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
    if os.environ.get("SNAPLING_DESKTOP"):
        assert not gui.IsWindowVisible(bar)
        duplicate=sp.Popen([str(app),'--background'],creationflags=0x08000000)
        assert duplicate.wait(timeout=4)==0
        time.sleep(.2)
        assert not gui.IsWindowVisible(bar)
        assert not gui.IsWindowVisible(own('划词翻译'))
        assert not proc.children()
        print('background start and duplicate launch stayed silent')
    send(host,wm.WM_HOTKEY,4)
    wait(lambda:gui.IsWindowVisible(bar))
    grab("bar-empty.png")
    print('bar',gui.GetWindowRect(bar),'foreground',gui.GetForegroundWindow()==bar)
    initial=height()
    width=gui.GetClientRect(bar)[2]
    def key(k):
        send(edit,wm.WM_KEYDOWN,k)
        time.sleep(.1)
    def query(text):
        gui.SendMessage(edit,wm.WM_SETTEXT,0,text)
        time.sleep(.12)
    def click(x,y):
        send(bar,wm.WM_LBUTTONDOWN,1,(round(y*width/516)<<16)|round(x*width/516))
    overlay=own('框选截图')
    key(wm.VK_DOWN)
    grab('bar-down.png')
    if not os.environ.get("SNAPLING_DESKTOP"):
        key(wm.VK_RETURN)
        wait(lambda:gui.IsWindowVisible(overlay))
        send(overlay,wm.WM_KEYDOWN,27)
        wait(lambda:not gui.IsWindowVisible(overlay))
    else:
        key(27)
    send(host,wm.WM_HOTKEY,4)
    wait(lambda:gui.IsWindowVisible(bar))
    query('JT')
    grab('bar-filter.png')
    assert not proc.children()
    key(27)
    wait(lambda:not gui.IsWindowVisible(bar))
    send(host,wm.WM_HOTKEY,4)
    wait(lambda:gui.IsWindowVisible(bar))
    query('fy')
    key(wm.VK_RETURN)
    wait(lambda:height()<initial*.55)
    assert not gui.SendMessage(edit,wm.WM_GETTEXTLENGTH,0,0)
    key(27)
    wait(lambda:height()==initial)
    assert gui.SendMessage(edit,wm.WM_GETTEXTLENGTH,0,0)==2
    query('Please send me the file.')
    wait(lambda:height()<initial)
    assert not proc.children()
    key(wm.VK_RETURN)
    wait(lambda:height()>initial*.55)
    time.sleep(.9)
    grab('bar-result.png')
    key(27)
    wait(lambda:gui.IsWindowVisible(bar) and height()<initial)
    key(27)
    wait(lambda:not gui.IsWindowVisible(bar))
    assert gui.SendMessage(edit,wm.WM_GETTEXTLENGTH,0,0)==0
    send(host,wm.WM_HOTKEY,4)
    wait(lambda:gui.IsWindowVisible(bar))
    if not os.environ.get("SNAPLING_DESKTOP"):
        click(126,140)
        wait(lambda:gui.IsWindowVisible(overlay))
        print('Screenshot overlay',gui.GetWindowRect(overlay))
        send(overlay,wm.WM_KEYDOWN,27)
        wait(lambda:not gui.IsWindowVisible(overlay))
    else:
        key(27)
    assert u.GetClipboardSequenceNumber()==seq
    print('navigation, search, aliases, text fallback, Esc, clipboard passed')
if __name__=='__main__':
    import json
    config=app.parent/'provider.json'
    assert not config.exists() or json.loads(config.read_text(encoding='utf8'))['provider']=='offline', 'Use a test copy without online credentials'
    assert not gui.FindWindow('Snapling.Light.1','轻划')
    mode='--background' if os.environ.get('SNAPLING_DESKTOP') else '--diagnose'
    p=sp.Popen([str(app),mode],stdout=sp.PIPE,stderr=sp.PIPE,creationflags=0x08000000)
    try:run()
    finally:
        if own('轻划'):send(own('轻划'),0x8006)
        print(p.communicate(timeout=4))
