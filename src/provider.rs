use super::*;
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use windows_sys::Win32::Security::Credentials::*;

const PROVIDERS: [&str; 3] = ["deepseek", "opencode-go", "offline"];
const MISSING: &str = "请按 Alt + Q，点「模型」选择翻译服务并保存。";
const OFFLINE_MISSING: &str = "请从轻划 GitHub 发布页安装 Snapling-Offline-x64.exe。";
const KEY_ERROR: &str = "请在「模型」中填写此服务的 API 密钥。";
const KERNEL_ERROR: &str = "无法启动内置 Pi，请重新安装轻划。";

fn base() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned()
}
fn config() -> PathBuf {
    base().join("provider.json")
}
pub fn offline_ready() -> bool {
    let b = base();
    b.join("onnxruntime.dll").is_file()
        && ["en-zh", "zh-en"].iter().all(|pair| {
            let dir = b.join("models").join(pair);
            [
                "shared.bin",
                "encoder_model_quantized.onnx",
                "decoder_model_merged_quantized.onnx",
                "source.spm",
                "vocab.json",
            ]
            .iter()
            .all(|f| dir.join(f).is_file())
        })
}

pub struct Choice {
    pub provider: String,
    pub model: String,
}
impl Choice {
    pub fn read() -> Option<Self> {
        let v: Value = serde_json::from_slice(&fs::read(config()).ok()?).ok()?;
        let provider = v["provider"].as_str()?;
        let model = v["model"].as_str()?;
        PROVIDERS.contains(&provider).then(|| Self {
            provider: provider.into(),
            model: model.into(),
        })
    }
    pub fn offline(&self) -> bool {
        self.provider == "offline"
    }
}
fn credential_name(provider: &str) -> Vec<u16> {
    wide(&format!("Snapling/{provider}"))
}
fn key(provider: &str) -> Option<String> {
    unsafe {
        let mut p = null_mut();
        if CredReadW(
            credential_name(provider).as_ptr(),
            CRED_TYPE_GENERIC,
            0,
            &mut p,
        ) == 0
        {
            return None;
        }
        let c = &*p;
        let value = if c.CredentialBlob.is_null() || c.CredentialBlobSize == 0 {
            None
        } else {
            String::from_utf8(
                std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize)
                    .to_vec(),
            )
            .ok()
        };
        CredFree(p.cast());
        value
    }
}
fn save_key(provider: &str, value: &str) -> bool {
    let mut name = credential_name(provider);
    let mut user = wide(provider);
    let c = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: name.as_mut_ptr(),
        UserName: user.as_mut_ptr(),
        CredentialBlob: value.as_ptr() as _,
        CredentialBlobSize: value.len() as u32,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    unsafe { CredWriteW(&c, 0) != 0 }
}
unsafe fn value(h: HWND, id: i32) -> String {
    let mut buf = [0; 1025];
    let len = GetDlgItemTextW(h, id, buf.as_mut_ptr(), buf.len() as _);
    String::from_utf16_lossy(&buf[..len as usize])
        .trim()
        .to_string()
}
unsafe fn current(h: HWND) -> &'static str {
    let i = SendDlgItemMessageW(h, 110, CB_GETCURSEL, 0, 0);
    PROVIDERS.get(i as usize).copied().unwrap_or("deepseek")
}
unsafe fn refresh(h: HWND) {
    let provider = current(h);
    let offline = provider == "offline";
    let saved = !offline && key(provider).is_some();
    let old = Choice::read();
    let mut models: Vec<String> = if offline {
        vec!["OPUS-MT  ·  中英双向".into()]
    } else {
        let data = fs::read(base().join("kernel/models.json")).unwrap_or_default();
        let catalog: Value = serde_json::from_slice(&data).unwrap_or_default();
        serde_json::from_value(catalog[provider].clone()).unwrap_or_default()
    };
    if provider == "opencode-go" {
        models.sort_by_key(|s| s != "deepseek-v4.1-flash");
    }
    SendDlgItemMessageW(h, 111, CB_RESETCONTENT, 0, 0);
    let mut selected = 0;
    for (i, m) in models.iter().enumerate() {
        SendDlgItemMessageW(h, 111, CB_ADDSTRING, 0, wide(m).as_ptr() as _);
        if old
            .as_ref()
            .is_some_and(|s| s.provider == provider && s.model == *m)
        {
            selected = i;
        }
    }
    SendDlgItemMessageW(h, 111, CB_SETCURSEL, selected, 0);
    SetDlgItemTextW(h, 112, wide("").as_ptr());
    EnableWindow(GetDlgItem(h, 112), (!offline) as _);
    EnableWindow(GetDlgItem(h, 115), saved as _);
    let status = if offline {
        "无需密钥"
    } else if saved {
        "密钥已保存，留空沿用原密钥"
    } else {
        "密钥仅保存到本机 Windows 凭据管理器"
    };
    SetDlgItemTextW(h, 113, wide(status).as_ptr());
    let tip = match provider {
        "offline" if offline_ready() => "已安装离线组件。文字在本机翻译，无需联网。",
        "offline" => OFFLINE_MISSING,
        "opencode-go" => {
            "仅发送你主动翻译的文字。OpenCode Go 主要面向编程助手，翻译请求可能受限。需使用 OpenCode 密钥，受账号额度限制。"
        }
        _ => {
            "使用内置 Pi 连接 DeepSeek。主动翻译的文字会发给该服务并可能产生费用。截图仅保留在本机。"
        }
    };
    SetDlgItemTextW(h, 114, wide(tip).as_ptr());
}
unsafe fn save(h: HWND) -> Result<(), &'static str> {
    let provider = current(h);
    let model = value(h, 111);
    if model.is_empty() {
        return Err(KERNEL_ERROR);
    }
    if provider == "offline" {
        if !offline_ready() {
            return Err(OFFLINE_MISSING);
        }
    } else {
        let secret = value(h, 112);
        if secret.is_empty() {
            if key(provider).is_none() {
                return Err(KEY_ERROR);
            }
        } else if !secret.bytes().all(|b| b.is_ascii_graphic()) || !save_key(provider, &secret) {
            return Err("密钥格式错误或 Windows 无法保存凭据。");
        }
    }
    fs::write(
        config(),
        json!({"provider":provider,"model":model}).to_string(),
    )
    .map_err(|_| "无法保存模型选择。")
}
unsafe extern "system" fn dialog(h: HWND, m: u32, w: usize, _: isize) -> isize {
    match m {
        WM_INITDIALOG => {
            for name in ["DeepSeek", "OpenCode Go", "本地离线（可选组件）"] {
                SendDlgItemMessageW(h, 110, CB_ADDSTRING, 0, wide(name).as_ptr() as _);
            }
            let choice = Choice::read();
            let i = PROVIDERS
                .iter()
                .position(|p| choice.as_ref().is_some_and(|c| c.provider == *p))
                .unwrap_or(0);
            SendDlgItemMessageW(h, 110, CB_SETCURSEL, i, 0);
            SendDlgItemMessageW(
                h,
                112,
                windows_sys::Win32::UI::Controls::EM_SETLIMITTEXT,
                1024,
                0,
            );
            refresh(h);
        }
        WM_COMMAND => match (w & 65535) as i32 {
            110 if (w >> 16) as u32 == CBN_SELCHANGE => refresh(h),
            115 => {
                let p = current(h);
                if p != "offline"
                    && MessageBoxW(
                        h,
                        wide("从 Windows 凭据管理器清除此服务的轻划密钥？").as_ptr(),
                        wide("轻划").as_ptr(),
                        MB_YESNO | MB_DEFBUTTON2,
                    ) == IDYES
                {
                    if CredDeleteW(credential_name(p).as_ptr(), CRED_TYPE_GENERIC, 0) == 0 {
                        notice("清除失败，请检查系统凭据。")
                    }
                    refresh(h);
                }
            }
            IDOK => match save(h) {
                Ok(()) => {
                    EndDialog(h, 1);
                }
                Err(msg) => notice(msg),
            },
            IDCANCEL => {
                EndDialog(h, 0);
            }
            _ => return 0,
        },
        WM_CLOSE => {
            EndDialog(h, 0);
        }
        _ => return 0,
    }
    1
}
pub unsafe fn settings(parent: HWND) {
    if DialogBoxParamW(GetModuleHandleW(null()), 101 as _, parent, Some(dialog), 0) < 0 {
        notice("无法打开模型设置。")
    }
}

fn response(line: &str) -> Result<String, String> {
    let v: Value = serde_json::from_str(line).map_err(|_| KERNEL_ERROR)?;
    if let Some(text) = v["result"].as_str().filter(|t| !t.trim().is_empty()) {
        return Ok(text.to_owned());
    }
    Err(match v["error"].as_str() {
        Some("401" | "403") => "密钥无效或无权限，请检查模型设置和服务商权限。",
        Some("402" | "429") => "服务额度不足或请求频繁，请检查余额或稍后再试。",
        Some("model" | "404" | "400") => "该模型不可用，请点「模型」切换。",
        Some("timeout") => "请求超时，请重试。",
        Some("length") => "译文过长，请分段翻译。",
        _ => "翻译失败，请检查网络、模型和服务状态。",
    }
    .into())
}

pub fn translate(
    base: &Path,
    choice: &Choice,
    text: &str,
    stale: impl Fn() -> bool,
) -> Result<String, String> {
    let secret = key(&choice.provider).ok_or(KEY_ERROR)?;
    let folder = base.join("kernel");
    let request = json!({"provider":choice.provider,"model":choice.model,"key":secret,"text":text,
        "target":if engine::direction(text)=="zh-en"{"English"}else{"Chinese"}});
    let mut process = Command::new(folder.join("node.exe"))
        .arg("--no-addons")
        .arg(folder.join("pi.cjs"))
        .current_dir(&folder)
        .env_remove("NODE_OPTIONS")
        .env_remove("NODE_PATH")
        .env_remove("NODE_TLS_REJECT_UNAUTHORIZED")
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| KERNEL_ERROR)?;
    if stale() {
        let _ = process.kill();
        let _ = process.wait();
        return Err("已取消".into());
    }
    let mut input = process.stdin.take().unwrap();
    let output = process.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut line = String::new();
        if writeln!(input, "{request}").is_ok() {
            let _ = BufReader::new(output).read_line(&mut line);
        }
        let _ = tx.send(line);
    });
    let t = Instant::now();
    let result = loop {
        if stale() || t.elapsed() > Duration::from_secs(31) {
            break Err("翻译已取消或超时。".into());
        }
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(s) => break response(&s),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break Err(KERNEL_ERROR.into()),
            Err(_) => (),
        }
    };
    let _ = process.kill();
    let _ = process.wait();
    result
}
pub const SETUP_TIP: &str = MISSING;
