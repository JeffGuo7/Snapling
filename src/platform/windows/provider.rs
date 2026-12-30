use super::*;
use snapling::provider::OcrMode;
use snapling::provider::{Choice, KERNEL_ERROR, KEY_ERROR};
use std::path::PathBuf;
use windows_sys::Win32::Security::Credentials::*;
pub const SETUP_TIP: &str = "请在「模型设置」中选择在线服务商和模型，填写 API 密钥后保存。";
pub(super) fn base() -> PathBuf {
    if menu_preview()
        && let Some(dir) = std::env::var_os("LOCALAPPDATA")
    {
        return PathBuf::from(dir).join("Programs/Snapling");
    }
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned()
}
pub fn config() -> PathBuf {
    store::local_folder()
        .unwrap_or_else(base)
        .join("provider.json")
}
fn credential_name(provider: &str) -> Vec<u16> {
    // The interactive smoke test must not read or replace the user's keys.
    #[cfg(test)]
    let namespace = "SnaplingUiTestOnly";
    #[cfg(not(test))]
    let namespace = if store::packaged() {
        "SnaplingStore"
    } else {
        "Snapling"
    };
    wide(&format!("{namespace}/{provider}"))
}
pub fn current() -> Option<Choice> {
    Choice::read(&config()).filter(|c| allowed(&c.provider))
}

// Revoke without deleting keys, preferences or local tools. A consent for
// one service cannot silently authorize the next one.
fn consent_path() -> Option<PathBuf> {
    store::local_folder().map(|folder| folder.join("online-consent-v1"))
}

fn allowed(provider: &str) -> bool {
    consent_path().is_none_or(|path| std::fs::read(path).is_ok_and(|id| id == provider.as_bytes()))
}

#[cfg(test)]
pub(super) fn check_consent() {
    let path = consent_path().unwrap();
    assert!(!allowed("deepseek"));
    std::fs::write(&path, "deepseek").unwrap();
    assert!(allowed("deepseek"));
    assert!(!allowed("openai"));
    revoke();
    assert!(!allowed("deepseek") && !path.exists());
}

pub fn revoke() {
    if let Some(path) = consent_path()
        && let Err(e) = std::fs::remove_file(path)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        notice("无法撤回授权，请检查应用数据目录权限。");
    }
}

unsafe fn consent(h: HWND, provider: &str, test: bool) -> bool {
    if allowed(provider) {
        return true;
    }
    let key = if test {
        "仅本次向 {} 发送 Hello 和 API 密钥测试连接？服务商可能收费。"
    } else {
        "允许轻划将你的选中文字、输入或识别结果直接发送给 {} 用于 AI 处理吗？服务商使用你的 API 密钥验证身份，可能留存内容并收费。密钥保存在 Windows 凭据管理器。图片和 AI 插件会另行确认。可在托盘菜单撤回授权。"
    };
    MessageBoxW(
        h,
        wide(&locale::render(key, &[provider])).as_ptr(),
        wide(t("在线处理授权")).as_ptr(),
        MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
    ) == IDYES
}

pub fn key(provider: &str) -> Option<String> {
    if !allowed(provider) {
        return None;
    }
    saved_key(provider)
}

fn saved_key(provider: &str) -> Option<String> {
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
unsafe fn save(h: HWND, choice: Choice) -> Result<bool, &'static str> {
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
    if secret.is_empty() && saved_key(provider).is_none() {
        return Err(KEY_ERROR);
    }
    if !secret.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(t("密钥格式错误或 Windows 无法保存凭据。"));
    }
    if !consent(h, provider, false) {
        return Ok(false);
    }
    if !secret.is_empty() && !save_key(provider, &secret) {
        return Err(t("密钥格式错误或 Windows 无法保存凭据。"));
    }
    choice
        .save(&config())
        .map_err(|_| t("无法保存模型选择。"))?;
    if let Some(path) = consent_path() {
        std::fs::write(path, provider).map_err(|_| t("无法保存模型选择。"))?;
    }
    Ok(true)
}

#[path = "settings.rs"]
mod ui;
pub unsafe fn settings(parent: HWND) {
    let _modal = input::Modal::begin();
    ui::settings(parent);
}
