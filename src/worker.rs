use super::{GEN, READY, engine, provider};
use std::{
    io::{self, BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{atomic::Ordering, mpsc::*},
    time::Duration,
};
use windows::Win32::{Foundation::POINT, System::Com::*, UI::Accessibility::*};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, PostMessageW};

pub struct Job {
    pub id: usize,
    pub x: i32,
    pub y: i32,
    pub owner: usize,
    pub given: Option<String>,
    pub allow_copy: bool,
}
pub struct Reply {
    pub id: usize,
    pub src: String,
    pub result: Result<String, String>,
    pub dict: bool,
}

// Some classic Edit controls expose no UIA TextPattern. Use only the
// documented selection and text messages on this control type.
unsafe fn classic_edit(elem: &IUIAutomationElement) -> Option<String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let h = elem.CurrentNativeWindowHandle().ok()?.0;
    if h.is_null() {
        return None;
    }
    let mut name = [0u16; 32];
    let n = GetClassNameW(h, name.as_mut_ptr(), 32);
    if n != 4
        || !String::from_utf16_lossy(&name[..4]).eq_ignore_ascii_case("Edit")
        || GetWindowLongW(h, GWL_STYLE) & ES_PASSWORD != 0
    {
        return None;
    }
    let send = |msg, w, l| {
        let mut value = 0usize;
        (SendMessageTimeoutW(h, msg, w, l, SMTO_ABORTIFHUNG | SMTO_BLOCK, 120, &mut value) != 0)
            .then_some(value)
    };
    if send(0xd2, 0, 0)? != 0 {
        return None;
    } // EM_GETPASSWORDCHAR
    let sel = send(0xb0, 0, 0)?;
    if sel as u32 == u32::MAX {
        return None;
    }
    let (start, end) = (sel & 65535, (sel >> 16) & 65535);
    if end <= start {
        return None;
    }
    let mut buf = vec![0u16; end + 1];
    if send(WM_GETTEXT, buf.len(), buf.as_mut_ptr() as isize)? < end || send(0xb0, 0, 0)? != sel {
        return None;
    }
    let value = String::from_utf16_lossy(&buf[start..end]).trim().to_owned();
    (!value.is_empty()).then_some(value)
}

unsafe fn read_range(elem: &IUIAutomationElement) -> Option<String> {
    unsafe {
        if elem.CurrentIsPassword().ok()?.as_bool() {
            return None;
        }
        let Ok(p) = elem.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId) else {
            return classic_edit(elem);
        };
        let ranges = p.GetSelection().ok()?;
        if ranges.Length().ok()? < 1 {
            return None;
        }
        let s = ranges.GetElement(0).ok()?.GetText(4097).ok()?.to_string();
        let s = s.trim();
        (!s.is_empty()).then(|| s.to_string())
    }
}
unsafe fn wake_browser(h: windows_sys::Win32::Foundation::HWND) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let render = FindWindowExW(
        h,
        std::ptr::null_mut(),
        crate::draw::wide("Chrome_RenderWidgetHostHWND").as_ptr(),
        std::ptr::null(),
    );
    if render.is_null() {
        return false;
    }
    let mut result = 0usize;
    SendMessageTimeoutW(
        render,
        WM_GETOBJECT,
        0,
        -4,
        SMTO_ABORTIFHUNG | SMTO_BLOCK,
        120,
        &mut result,
    );
    true
}
unsafe fn selection(u: &IUIAutomation, pt: POINT) -> Option<String> {
    unsafe {
        let focus = u.GetFocusedElement().ok();
        if let Some(f) = &focus {
            if f.CurrentIsPassword().is_ok_and(|b| b.as_bool()) {
                return Some(String::new());
            }
            if let Some(s) = read_range(f) {
                return Some(s);
            }
        }
        let mut cur = u.ElementFromPoint(pt).ok()?;
        let walker = u.ControlViewWalker().ok()?;
        for _ in 0..8 {
            if cur.CurrentIsPassword().is_ok_and(|b| b.as_bool()) {
                return Some(String::new());
            }
            if let Some(s) = read_range(&cur) {
                return Some(s);
            }
            cur = walker.GetParentElement(&cur).ok()?;
        }
        None
    }
}

// Each instance owns exactly one direction. Closing its stdin also ends it
// if the desktop app exits, even during a translation.
pub fn model_process() -> Result<(), Box<dyn std::error::Error>> {
    let exe = std::env::current_exe()?;
    let base = exe.parent().ok_or("目录异常")?;
    engine::init(base)?;
    let mut model: Option<engine::Engine> = None;
    for row in io::stdin().lock().lines() {
        let s: String = serde_json::from_str(&row?)?;
        let pair = engine::direction(&s);
        if model.as_ref().is_none_or(|m| m.pair != pair) {
            drop(model.take());
            model = Some(engine::Engine::load(base, pair)?);
        }
        let result = model
            .as_mut()
            .unwrap()
            .translate(&s, || false)
            .map_err(|e| e.to_string());
        println!("{}", serde_json::to_string(&result)?);
        io::stdout().flush()?;
    }
    Ok(())
}
struct Server {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Server {
    fn new() -> io::Result<Self> {
        let mut child = Command::new(std::env::current_exe()?)
            .arg("--model")
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Self {
            input: child.stdin.take().unwrap(),
            output: BufReader::new(child.stdout.take().unwrap()),
            child,
        })
    }
    fn run(&mut self, s: &str) -> io::Result<Result<String, String>> {
        writeln!(self.input, "{}", serde_json::to_string(s)?)?;
        let mut line = String::new();
        self.output.read_line(&mut line)?;
        Ok(serde_json::from_str(&line)?)
    }
}
pub fn start(hwnd: usize, low_memory: bool) -> (Sender<Job>, Receiver<Reply>) {
    let (tx, rx) = channel::<Job>();
    let (back, out) = channel::<Reply>();
    std::thread::spawn(move || {
        let base = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_owned();
        let mut server: Option<Server> = None;
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let mut uia: Option<IUIAutomation> = None;
        loop {
            let incoming = if server.is_none() && uia.is_none() {
                rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else {
                rx.recv_timeout(Duration::from_secs(45))
            };
            let job = match incoming {
                Ok(j) => j,
                Err(RecvTimeoutError::Timeout) => {
                    server = None;
                    uia = None;
                    continue;
                }
                Err(_) => break,
            };
            let id = job.id;
            let stale = || GEN.load(Ordering::Acquire) != id;
            if stale() {
                continue;
            }
            let src = job.given.unwrap_or_else(|| unsafe {
                if GetForegroundWindow() as usize != job.owner {
                    return String::new();
                }
                if uia.is_none() {
                    uia = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()
                }
                let chromium = wake_browser(job.owner as _);
                let mut s = uia
                    .as_ref()
                    .and_then(|u| selection(u, POINT { x: job.x, y: job.y }));
                if chromium && s.is_none() && job.allow_copy && !stale() {
                    std::thread::sleep(Duration::from_millis(80));
                    if GetForegroundWindow() as usize == job.owner {
                        s = uia
                            .as_ref()
                            .and_then(|u| selection(u, POINT { x: job.x, y: job.y }));
                    }
                }
                if GetForegroundWindow() as usize != job.owner {
                    return String::new();
                }
                s.or_else(|| {
                    if job.allow_copy {
                        crate::compat::selected(job.owner, hwnd, stale)
                    } else {
                        None
                    }
                })
                .unwrap_or_default()
            });
            if stale() {
                continue;
            }
            let mut dict = false;
            let choice = provider::Choice::read();
            let result = if src.is_empty() {
                Err("未读到选区。请按 Ctrl + C 复制原文，再点上方「粘贴翻译」。".to_string())
            } else if src.chars().count() > 4096 {
                Err("选区过长，请分段划选".to_string())
            } else if choice.is_none() {
                Err(provider::SETUP_TIP.into())
            } else if let Some(online) = choice.filter(|c| !c.offline()) {
                server = None;
                provider::translate(&base, &online, &src, stale)
            } else if let Some(s) = engine::lookup(&base, &src) {
                dict = true;
                Ok(s)
            } else {
                if server.is_none() {
                    server = Server::new().ok()
                }
                match server.as_mut().map(|m| m.run(&src)) {
                    Some(Ok(v)) => v,
                    _ => {
                        server = None;
                        Err("模型启动失败，请检查 models 文件夹和运行库。".into())
                    }
                }
            };
            if low_memory {
                server = None;
            }
            if stale() {
                continue;
            }
            let _ = back.send(Reply {
                id,
                src,
                result,
                dict,
            });
            unsafe {
                PostMessageW(hwnd as _, READY, 0, 0);
            }
        }
        drop(uia);
        unsafe { CoUninitialize() }
    });
    (tx, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::wide;
    use std::ptr::null_mut;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    #[test]
    fn native_selection() {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let ui: IUIAutomation =
                CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).unwrap();
            for pass in [false, true] {
                let h = CreateWindowExW(
                    0,
                    wide("EDIT").as_ptr(),
                    wide("Copy Settings").as_ptr(),
                    WS_POPUP | ES_NOHIDESEL as u32 | if pass { ES_PASSWORD as u32 } else { 0 },
                    0,
                    0,
                    300,
                    40,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                );
                assert!(!h.is_null());
                SendMessageW(h, 0xb1, 5, 13);
                let elem = ui
                    .ElementFromHandle(windows::Win32::Foundation::HWND(h))
                    .unwrap();
                assert_eq!(
                    read_range(&elem).as_deref(),
                    if pass { None } else { Some("Settings") }
                );
                SendMessageW(h, 0xb1, 0, 0);
                assert!(read_range(&elem).is_none());
                DestroyWindow(h);
            }
            drop(ui);
            CoUninitialize();
        }
    }
}

#[cfg(test)]
#[test]
#[ignore = "optional browser UIA diagnostic with a dedicated fixture window"]
fn browser_selection() {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        let h = std::env::var("SNAPLING_FIXTURE")
            .unwrap()
            .parse::<usize>()
            .unwrap() as *mut std::ffi::c_void;
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
        let u: IUIAutomation =
            CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).unwrap();
        let mut title = [0u16; 256];
        let len = GetWindowTextW(h, title.as_mut_ptr(), 256);
        assert!(String::from_utf16_lossy(&title[..len as usize]).contains("SnaplingFixture"));
        wake_browser(h);
        std::thread::sleep(Duration::from_millis(300));
        let elem = u
            .ElementFromHandle(windows::Win32::Foundation::HWND(h))
            .unwrap();
        let mut result = None;
        for _ in 0..5 {
            let items = elem
                .FindAll(TreeScope_Descendants, &u.CreateTrueCondition().unwrap())
                .unwrap();

            for i in 0..items.Length().unwrap() {
                let item = items.GetElement(i).unwrap();
                if item.CurrentControlType().ok() == Some(UIA_DocumentControlTypeId) {
                    result = read_range(&item);
                    if result.is_some() {
                        break;
                    }
                }
            }
            if result.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(130));
        }
        if result.as_deref() == Some("Selected sample text") {
            std::fs::write("target/edge-selection-ok", "passed").unwrap();
        } else {
            assert!(crate::compat::is_browser(h));
            eprintln!("UIA unavailable, desktop application uses browser compatibility mode");
        }
        drop(elem);
        drop(u);
        CoUninitialize()
    }
}
