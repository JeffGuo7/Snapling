use super::*;
use snapling::{
    ocr::{self, Recognizer},
    tesseract::Tesseract,
};
use std::ffi::{CStr, CString, c_char, c_int};

// Each returned string is allocated by the native bridge and freed once here.
unsafe extern "C" {
    fn snap_preferred_language() -> *mut c_char;
    fn snap_language(json: *const c_char, font: c_int, ocr: *const c_char);
    fn snap_choose(title: *const c_char, names: *const c_char) -> c_int;
    fn snap_key(provider: *const c_char) -> *mut c_char;
    fn snap_store(provider: *const c_char) -> c_int;
    fn snap_prompt(title: *const c_char, hint: *const c_char, action: *const c_char)
    -> *mut c_char;
    fn snap_plugin_file() -> *mut c_char;
    fn snap_show(text: *const c_char);
    fn snap_vision(data: *const u8, width: i32, height: i32) -> *mut c_char;
    fn snap_webview();
    fn snap_files(save: *const c_char, many: c_int) -> *mut c_char;
    fn snap_selection() -> *mut c_char;
    fn snap_copy(bytes: *const u8, n: usize, png: c_int);
    fn snap_watch(exe: *const c_char);
    fn snap_confirm(message: *const c_char, action: *const c_char) -> c_int;
    fn snap_clear_key(provider: *const c_char) -> c_int;
    fn snap_free(text: *mut c_char);
}
pub(super) fn system_language() -> Option<snapling::locale::Language> {
    let tag = unsafe { take(snap_preferred_language()) }?;
    snapling::locale::Language::from_tag(&tag)
}
pub(super) fn language() {
    use snapling::locale::prefs;
    let labels = [
        "保存",
        "保存到钥匙串",
        "全选",
        "剪切",
        "取消",
        "复制",
        "完成",
        "确定",
        "粘贴",
        "编辑",
        "退出轻划",
        "打开轻划",
        "截图翻译",
        "轻划",
        "输入 API 密钥，留空沿用已保存的密钥",
        "选择要导入的 .snapling 插件文件",
    ];
    let values: std::collections::BTreeMap<_, _> =
        labels.into_iter().map(|key| (key, t(key))).collect();
    let dict = CString::new(serde_json::to_string(&values).unwrap()).unwrap();
    let prefs = prefs();
    let mut languages = Vec::new();
    for prefix in prefs.ocr_priority() {
        let tag = match *prefix {
            "zh-hans" | "zh" => "zh-Hans",
            "ja" => "ja-JP",
            "ko" => "ko-KR",
            _ => "en-US",
        };
        if !languages.contains(&tag) {
            languages.push(tag);
        }
    }
    let ocr = CString::new(serde_json::to_string(&languages).unwrap()).unwrap();
    unsafe { snap_language(dict.as_ptr(), prefs.font, ocr.as_ptr()) };
}

unsafe fn take(text: *mut c_char) -> Option<String> {
    if text.is_null() {
        return None;
    }
    let value = unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned();
    unsafe { snap_free(text) };
    Some(value)
}
struct Vision;
impl Recognizer for Vision {
    fn read(&self, image: &GrayImage) -> std::result::Result<String, &'static str> {
        Ok(self.layout(image)?.text)
    }
    fn layout(&self, image: &GrayImage) -> std::result::Result<ocr::Layout, &'static str> {
        let data = unsafe {
            take(snap_vision(
                image.pixels.as_ptr(),
                image.width,
                image.height,
            ))
        }
        .ok_or("Apple Vision 无法识别选区，请检查系统版本或安装本地 Tesseract。")?;
        let mut out = ocr::Layout::default();
        for (s, left, top, right, bottom) in
            serde_json::from_str::<Vec<(String, i32, i32, i32, i32)>>(&data)
                .map_err(|_| ocr::FAILED)?
        {
            out.push(
                &s,
                Some(ocr::Bounds {
                    left,
                    top,
                    right,
                    bottom,
                }),
            );
        }
        Ok(out)
    }
}
pub(super) fn recognize(image: &GrayImage) -> Result<String> {
    ocr::recognize(image, &Vision, Tesseract::find).map_err(str::to_owned)
}
pub(super) fn capture() -> Result<Option<Vec<u8>>> {
    capture_file("/usr/sbin/screencapture", &["-i", "-x", "-t", "png"])
}
pub(super) fn key(provider: &str) -> Option<String> {
    let name = CString::new(provider).ok()?;
    unsafe { take(snap_key(name.as_ptr())) }
}

pub(super) fn store_key(provider: &str) -> Result<bool> {
    let name = CString::new(provider).map_err(|_| "无效服务")?;
    match unsafe { snap_store(name.as_ptr()) } {
        1 => Ok(true),
        0 => Ok(false),
        _ => Err("无法保存到 macOS 钥匙串。".into()),
    }
}
pub(super) fn choose(title: &str, names: &[&str]) -> Result<Option<usize>> {
    let title = CString::new(title).map_err(|_| "无效标题")?;
    let values = CString::new(serde_json::to_string(names).unwrap()).unwrap();
    let index = unsafe { snap_choose(title.as_ptr(), values.as_ptr()) } as usize;
    Ok((index < names.len()).then_some(index))
}
pub(super) fn prompt(title: &str, hint: &str, action: &str) -> Result<Option<String>> {
    let title = CString::new(title).map_err(|_| "无效标题")?;
    let hint = CString::new(hint).map_err(|_| "无效提示")?;
    let action = CString::new(action).map_err(|_| "无效操作")?;
    Ok(unsafe { take(snap_prompt(title.as_ptr(), hint.as_ptr(), action.as_ptr())) })
}
pub(super) fn plugin_file() -> Result<Option<PathBuf>> {
    Ok(unsafe { take(snap_plugin_file()) }.map(PathBuf::from))
}
pub(super) fn show(text: &str) -> Result<()> {
    let text = CString::new(text).map_err(|_| "文字格式错误")?;
    unsafe {
        snap_show(text.as_ptr());
    }
    Ok(())
}

pub(super) fn layout(image: &GrayImage) -> Result<ocr::Layout> {
    ocr::recognize_layout(image, &Vision, Tesseract::find).map_err(str::to_owned)
}
pub(super) fn view() -> Result<Command> {
    let mut cmd = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    cmd.arg("--internal-view");
    Ok(cmd)
}
pub(super) fn webview() {
    unsafe { snap_webview() }
}
pub(super) fn folder() -> Result<Option<PathBuf>> {
    let Some(data) = (unsafe { take(snap_files(c"".as_ptr(), -1)) }) else {
        return Ok(None);
    };
    let mut paths: Vec<PathBuf> = serde_json::from_str(&data).map_err(|_| ocr::FAILED)?;
    Ok(paths.pop())
}
pub(super) fn files(save: &str, many: bool) -> Result<Vec<PathBuf>> {
    let name = CString::new(save).map_err(|_| ocr::FAILED)?;
    let Some(data) = (unsafe { take(snap_files(name.as_ptr(), many.into())) }) else {
        return Ok(vec![]);
    };
    serde_json::from_str(&data).map_err(|e| e.to_string())
}
pub(super) fn selection() -> Option<String> {
    unsafe { take(snap_selection()) }
}
pub(super) fn copy(bytes: &[u8], png: bool) -> Result<()> {
    unsafe { snap_copy(bytes.as_ptr(), bytes.len(), png.into()) }
    Ok(())
}
pub(super) fn watch() -> Result<()> {
    let exe = CString::new(
        std::env::current_exe()
            .map_err(|e| e.to_string())?
            .as_os_str()
            .as_encoded_bytes(),
    )
    .map_err(|_| ocr::FAILED)?;
    unsafe { snap_watch(exe.as_ptr()) }
    Ok(())
}

pub(super) fn confirm(message: &str, action: &str) -> Result<bool> {
    let msg = CString::new(message).map_err(|_| "文字格式错误")?;
    let label = CString::new(action).map_err(|_| "文字格式错误")?;
    Ok(unsafe { snap_confirm(msg.as_ptr(), label.as_ptr()) == 1 })
}
pub(super) fn clear_key(id: &str) -> Result<()> {
    let name = CString::new(id).map_err(|_| "无效服务")?;
    if unsafe { snap_clear_key(name.as_ptr()) == 1 } {
        Ok(())
    } else {
        Err("无法保存到 macOS 钥匙串。".into())
    }
}
