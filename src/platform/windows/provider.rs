use super::*;
use snapling::provider::OcrMode;
use snapling::provider::{Choice, KERNEL_ERROR, KEY_ERROR};
use std::path::PathBuf;
use windows_sys::Win32::Security::Credentials::*;
pub const SETUP_TIP: &str = "请在「模型设置」中选择在线服务商和模型，填写 API 密钥后保存。";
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
    // The interactive smoke test must not read or replace the user's keys.
    #[cfg(test)]
    let namespace = "SnaplingUiTestOnly";
    #[cfg(not(test))]
    let namespace = "Snapling";
    wide(&format!("{namespace}/{provider}"))
}
pub fn key(provider: &str) -> Option<String> {
    read_credential(provider, str::to_owned)
}

fn read_credential<T>(provider: &str, read: impl FnOnce(&str) -> T) -> Option<T> {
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
            let bytes = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
            std::str::from_utf8(bytes).ok().map(read)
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
unsafe fn save(h: HWND, choice: Choice) -> Result<(), &'static str> {
    let provider = choice.provider.as_str();
    let ocr = choice.ocr;
    if !snapling::provider::models(&base(), provider).contains(&choice.model) {
        return Err(KERNEL_ERROR);
    }
    if ocr == OcrMode::Vision && !choice.supports_image(&base()) {
        return Err(t(
            "当前模型不支持图片，请改用本机识别或选择支持图片的模型。",
        ));
    }
    if ocr == OcrMode::Tesseract && snapling::tesseract::Tesseract::find().is_none() {
        return Err(t(
            "未找到 Tesseract，请安装到 Program Files 或选择本机自动识别。",
        ));
    }
    let secret = value(h, 112);
    if secret.is_empty() {
        if key(provider).is_none() {
            return Err(KEY_ERROR);
        }
    } else if !secret.bytes().all(|b| b.is_ascii_graphic()) || !save_key(provider, &secret) {
        return Err(t("密钥格式错误或 Windows 无法保存凭据。"));
    }
    choice.save(&config()).map_err(|_| t("无法保存模型选择。"))
}

#[path = "settings.rs"]
mod ui;
pub unsafe fn settings(parent: HWND) {
    let _modal = input::Modal::begin();
    ui::settings(parent);
}
