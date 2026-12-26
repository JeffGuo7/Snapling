use super::*;
use snapling::provider::OcrMode;
use snapling::provider::{Choice, KERNEL_ERROR, KEY_ERROR, PROVIDERS};
use std::path::PathBuf;
use windows_sys::Win32::Security::Credentials::*;
pub const SETUP_TIP: &str = "请按 Alt + Q，点「模型设置」选择翻译服务并保存。";
const OFFLINE_MISSING: &str = "请从轻划 GitHub 发布页安装 Snapling-Offline-x64.exe。";
fn base() -> PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned()
}
pub fn config() -> PathBuf {
    base().join("provider.json")
}
fn credential_name(provider: &str) -> Vec<u16> {
    wide(&format!("Snapling/{provider}"))
}
pub fn key(provider: &str) -> Option<String> {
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
    let old = Choice::read(&config());
    let models = snapling::provider::models(&base(), provider);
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
        "offline" if snapling::provider::offline_ready(&base()) => {
            "已安装离线组件。文字在本机翻译，无需联网。"
        }
        "offline" => OFFLINE_MISSING,
        "opencode-go" => {
            "OpenCode Go 可能限制翻译。默认只发送文字。选择视觉模型并确认后会发送截图选区，可能产生费用。"
        }
        _ => {
            "通过 Pi 连接 DeepSeek。默认只发送文字。视觉模型需确认后才会发送截图选区，可能产生费用。"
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
    let ocr = OcrMode::ALL
        .get(SendDlgItemMessageW(h, 116, CB_GETCURSEL, 0, 0) as usize)
        .copied()
        .unwrap_or_default();
    let choice = Choice {
        provider: provider.to_owned(),
        model,
        ocr,
    };
    if ocr == OcrMode::Vision && !choice.supports_image(&base()) {
        return Err("当前模型不支持图片，请改用本机识别或选择支持图片的模型。");
    }
    if ocr == OcrMode::Tesseract && snapling::tesseract::Tesseract::find().is_none() {
        return Err("未找到 Tesseract，请安装到 Program Files 或选择本机自动识别。");
    }
    if provider == "offline" {
        if !snapling::provider::offline_ready(&base()) {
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
    choice.save(&config()).map_err(|_| "无法保存模型选择。")
}
unsafe extern "system" fn dialog(h: HWND, m: u32, w: usize, _: isize) -> isize {
    match m {
        WM_INITDIALOG => {
            for name in ["DeepSeek", "OpenCode Go", "本地离线（可选组件）"] {
                SendDlgItemMessageW(h, 110, CB_ADDSTRING, 0, wide(name).as_ptr() as _);
            }
            let choice = Choice::read(&config());
            for title in [
                "自动（仅本机）",
                "Windows 文字识别（本机）",
                "Tesseract（本机，可选安装）",
                "视觉模型（每次上传前询问）",
            ] {
                SendDlgItemMessageW(h, 116, CB_ADDSTRING, 0, wide(title).as_ptr() as _);
            }
            let mode = choice.as_ref().map(|c| c.ocr).unwrap_or_default();
            SendDlgItemMessageW(
                h,
                116,
                CB_SETCURSEL,
                OcrMode::ALL.iter().position(|m| *m == mode).unwrap_or(0),
                0,
            );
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
