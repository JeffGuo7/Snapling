
"""Interactive verification on a dedicated browser profile. The mouse is moved only
on our fixture or this app's windows, and the original pointer is restored."""
import ctypes as C, json, os, sys, time, subprocess as sp, pathlib, re
from contextlib import contextmanager
import win32gui as gui, win32process as proc, win32api as api, win32con as con
from PIL import ImageGrab
u=C.WinDLL('user32',use_last_error=True)
u.SetProcessDpiAwarenessContext(C.c_void_p(-4))
base=pathlib.Path(__file__).resolve().parent
target=base/'target'
target.mkdir(exist_ok=True)
appfile=base/'target/release/snapling.exe'
apps={'edge':pathlib.Path(os.environ['ProgramFiles(x86)'])/'Microsoft/Edge/Application/msedge.exe','chrome':pathlib.Path(os.environ['ProgramFiles'])/'Google/Chrome/Application/chrome.exe'}
def wait(f,timeout=4):
    t=time.monotonic()+timeout
    while time.monotonic()<t:
        val=f()
        if val:return val
        time.sleep(.025)
    raise RuntimeError('condition not reached: '+str(f))
def pid(h):return proc.GetWindowThreadProcessId(h)[1] if h else 0
def appwin(name):
    h=gui.FindWindow('Snapling.Light.1',name)
    return h if h and pid(h)==app.pid else 0
def under():
    return gui.GetAncestor(gui.WindowFromPoint(api.GetCursorPos()),2)
def move(p,h):
    api.SetCursorPos(p);time.sleep(.033)
    if api.GetCursorPos()!=p or under()!=h:raise RuntimeError(f'Unexpected target at {p}, {gui.GetClassName(under())} same PID={pid(h)==pid(under())} foreground={gui.GetForegroundWindow()==h} cursor={api.GetCursorPos()}, stopping')
def click(p,h,mid=False):
    move(p,h)
    api.mouse_event(32 if mid else 2,0,0,0,0)
    time.sleep(.043)
    api.mouse_event(64 if mid else 4,0,0,0,0)
def drag(a,b,h):
    move(a,h)
    api.mouse_event(2,0,0,0,0)
    try:
        last=a
        for i in range(1,16):
            assert api.GetCursorPos()==last and gui.GetForegroundWindow()==h,"Mouse or focus changed"
            x,y=(int(a[k]+(b[k]-a[k])*i/15) for k in [0,1])
            last=(x,y);api.SetCursorPos(last); time.sleep(.012)
    finally:api.mouse_event(4,0,0,0,0)
    time.sleep(.085)
def snap(h,name):
    assert pid(h) in (bp.pid,app.pid) and gui.IsWindowVisible(h)
    a,b,c,d=gui.GetWindowRect(h)
    if h==browser:
        a,b,c,d=frame
    assert all(gui.GetAncestor(gui.WindowFromPoint(pt),2)==h for pt in [(a+12,b+12),(c-12,d-12)])
    ImageGrab.grab((a,b,c,d),all_screens=True).save(target/(kind+'-'+name+'.png'))
def findbrowser():
    result=[]
    def visit(h,_):
        if pid(h)==bp.pid and gui.IsWindowVisible(h) and 'SnaplingFixture' in gui.GetWindowText(h):
            result.append(h)
    gui.EnumWindows(visit,None)
    return result[0] if result else None
def script():
    global browser, bp, frame
    url=target/'qa.html'
    url.write_text("""<!DOCTYPE html><meta charset="utf-8"><title>SnaplingFixture</title>
    <style>body{margin:0;font:22px Arial;background:#fff;color:#152031}p{margin:0;padding:0;position:absolute;left:60px;line-height:48px;white-space:nowrap}#a{top:100px}#b{top:192px}#c{top:284px}</style>
    <p id="a">Select text and click the middle mouse button.</p><p id="b">Settings</p><p id="c">请把文件发给我。</p>
    <script>function info(){let p=[...document.querySelectorAll("p")];document.title="SnaplingFixture "+JSON.stringify([innerWidth,innerHeight,devicePixelRatio,p.map(e=>e.offsetWidth),String(getSelection())])+" #"}
    onresize=info;document.onselectionchange=info;setInterval(info,170);info()</script>""",encoding="utf-8")
    params=[str(apps[kind]),'--user-data-dir='+str(target/('qa-'+kind)),'--no-first-run','--no-default-browser-check','--disable-background-networking','--disable-sync','--disable-extensions','--disable-background-mode','--window-size=970,750','--window-position=180,70',url.as_uri()]
    if '--app-window' in sys.argv:params[-1]='--app='+params[-1]
    bp=sp.Popen(params,stdout=sp.DEVNULL,stderr=sp.DEVNULL)
    browser=wait(findbrowser,10)
    gui.ShowWindow(browser,con.SW_RESTORE)
    gui.SetWindowPos(browser,con.HWND_TOP,170,80,1040,790,0)
    try:gui.SetForegroundWindow(browser)
    except Exception:pass
    time.sleep(.75)
    def meta():
        return json.loads(gui.GetWindowText(browser).split('SnaplingFixture ')[1].split(' #')[0])
    print('fixture geometry',gui.GetWindowRect(browser),meta()[:3],flush=True)
    wait(lambda:abs(1040-meta()[0]*meta()[2])<55)
    iw,ih,s,widths,_=meta()
    r=gui.GetWindowRect(browser)
    x=int((r[0]+r[2]-iw*s)/2);y=r[3]-int(ih*s)-8
    def at(a,b):return (x+round(s*a),y+round(s*b))
    frame=(*at(15,30),*at(570,363))
    print('browser',kind,'scale',s,'size',iw,ih,'origin',x,y,flush=True)
    if api.GetCursorPos()!=pos:raise RuntimeError("User busy")
    click(at(25,45),browser)
    assert gui.GetForegroundWindow()==browser
    pop=appwin('划词翻译')
    seq=u.GetClipboardSequenceNumber()
    for i,expected in enumerate(['Select text and click the middle mouse button.','Settings','请把文件发给我。']):
        end=at(59+widths[i],124+92*i)
        drag(at(63,124+92*i),end,browser)
        print('browser selection',repr(meta()[-1]),flush=True)
        if meta()[-1].strip()!=expected:
            snap(browser,'selection-error')
            raise RuntimeError('selection mismatch')
        if i==0:snap(browser,'selection')
        start=time.monotonic()
        click(end,browser,True)
        wait(lambda:gui.IsWindowVisible(pop))
        print('popup ms',int((time.monotonic()-start)*1000),flush=True)
        time.sleep(1.65 if i!=1 else .55)
        snap(pop,'result'+str(i))
        print('focus retained',gui.GetForegroundWindow()==browser,'clipboard unchanged',u.GetClipboardSequenceNumber()==seq,flush=True)
        click(at(25,45),browser)
        wait(lambda:not gui.IsWindowVisible(pop))
        if '--once' in sys.argv:return
    if '--shot' not in sys.argv:return
    assert gui.GetForegroundWindow()==browser and meta()[-1].strip()==''
    gui.PostMessage(appwin('轻划'),0x312,1,0)
    over=appwin('框选截图')
    wait(lambda:gui.IsWindowVisible(over))
    time.sleep(.2)
    drag(at(40,90),at(553,250),over)
    time.sleep(.12)
    crop=(*at(25,54),*at(570,316))
    assert gui.GetForegroundWindow()==over and under()==over
    ImageGrab.grab(crop,all_screens=True).save(target/(kind+'-crop.png'))
    print('overlay',gui.GetWindowRect(over),flush=True)
    api.keybd_event(27,0,0,0);api.keybd_event(27,0,2,0)
    wait(lambda:not gui.IsWindowVisible(over))
    print('escape OK, clipboard unchanged',seq==u.GetClipboardSequenceNumber(),flush=True)
if __name__=='__main__':
    kind=sys.argv[1]
    if appfile.with_name('provider.json').exists():
        raise RuntimeError('Use a build without provider.json to avoid actual translation requests')
    assert not gui.FindWindow('Snapling.Light.1','轻划')
    wait(lambda:((api.GetTickCount()-api.GetLastInputInfo())&0xffffffff)>4000,timeout=65)
    before=gui.GetForegroundWindow(); pos=api.GetCursorPos()
    bp=browser=None
    app=sp.Popen([str(appfile),'--diagnose'],creationflags=0x08000000,stdout=sp.PIPE,stderr=sp.PIPE)
    try:
        host=wait(lambda:appwin('轻划'))
        time.sleep(.4)
        script()
    finally:
        if appwin('轻划'):gui.PostMessage(appwin('轻划'),0x8006,0,0)
        if browser and gui.IsWindow(browser) and pid(browser)==bp.pid:
            gui.PostMessage(browser,16,0,0)
        print(app.communicate(timeout=6),flush=True)
        if bp:
            try:bp.wait(timeout=3)
            except sp.TimeoutExpired:pass
        if sys.exc_info()[0] is None and gui.IsWindow(before):
            try:gui.SetForegroundWindow(before)
            except Exception:pass
        if sys.exc_info()[0] is None:api.SetCursorPos(pos)
