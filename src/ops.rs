//! Local jobs. Paths never originate in the plugin file.
use std::path::{Path, PathBuf};
type Result<T> = std::result::Result<T, &'static str>;
#[cfg(windows)]
use std::os::windows::fs::MetadataExt;
fn local(path: &Path) -> Result<()> {
    if !path.is_absolute() {
        return Err(BAD);
    }
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        if !matches!(path.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(),Prefix::Disk(_)))
            || path.to_string_lossy().matches(':').count() != 1
        {
            return Err("请先将文件保存到本机。");
        }
    }
    Ok(())
}
pub mod shelf;
#[cfg(test)]
mod tests;
use image::{GenericImageView, ImageDecoder, ImageFormat, ImageReader};
use std::{collections::HashSet, fs, io::Write, time::Duration};
#[cfg(windows)]
use windows_sys::Win32::Storage::FileSystem::MoveFileW;

const BAD: &str = "请选择有效的本机文件。";
const COLLIDE: &str = "目标已存在或重名，请更换名称。";
const INVALID: &str = "文件名无效，请检查模板或序号。";
const MODIFIED: &str = "文件已更改或无法访问，请重新检查。";
const IMAGE: &str = "图片无效或过大，请选择 PNG 或 JPEG。";
const PDF: &str = "无法处理 PDF，请检查页数、大小或加密状态。";
const SAVE: &str = "无法导出结果，请检查文件和磁盘空间。";

fn source(p: &Path) -> Result<fs::Metadata> {
    local(p)?;
    let meta = p.symlink_metadata().map_err(|_| BAD)?;
    if !meta.is_file() {
        return Err(BAD);
    }
    #[cfg(windows)]
    if meta.file_attributes() & 0x400 != 0 {
        return Err(BAD);
    }
    Ok(meta)
}
pub fn save(p: &Path, bytes: &[u8]) -> Result<()> {
    local(p)?;
    let mut out = fs::File::create_new(p).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            COLLIDE
        } else {
            SAVE
        }
    })?;
    if out.write_all(bytes).and_then(|_| out.sync_all()).is_err() {
        drop(out);
        let _ = fs::remove_file(p);
        return Err(SAVE);
    }
    Ok(())
}

pub fn diff(a: &str, b: &str) -> Result<(String, usize, usize)> {
    use similar::{ChangeTag, TextDiff};
    let a = a.replace("\r\n", "\n");
    let b = b.replace("\r\n", "\n");
    if a.len() + b.len() > 512_000 || a.lines().count() + b.lines().count() > 10000 {
        return Err("文本过长，请分段对比。");
    }
    let doc = TextDiff::configure()
        .timeout(Duration::from_millis(600))
        .diff_lines(&a, &b);
    let (mut plus, mut minus) = (0, 0);
    let mut s = String::new();
    for c in doc.iter_all_changes() {
        let prefix = match c.tag() {
            ChangeTag::Delete => {
                minus += 1;
                "−"
            }
            ChangeTag::Insert => {
                plus += 1;
                "+"
            }
            ChangeTag::Equal => " ",
        };
        let idx = c.new_index().or(c.old_index()).unwrap_or_default() + 1;
        s.push_str(&format!(
            "{prefix} {idx:04}   {}",
            c.value().trim_end_matches('\n')
        ));
        if !c.value().ends_with('\n') && a.ends_with('\n') != b.ends_with('\n') {
            s.push_str("  ∎")
        }
        s.push_str("\r\n");
    }
    Ok((s, plus, minus))
}

pub fn qr(text: &str) -> Result<qrcodegen::QrCode> {
    if text.trim().is_empty() {
        return Err("请先输入文字。");
    }
    qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium)
        .map_err(|_| "内容太长，无法生成二维码。")
}
pub fn bitmap(q: &qrcodegen::QrCode) -> image::RgbaImage {
    let n = (q.size() + 8) as u32;
    let unit = 1024 / n;
    image::RgbaImage::from_fn(n * unit, n * unit, |x, y| {
        let v = if q.get_module((x / unit) as i32 - 4, (y / unit) as i32 - 4) {
            0
        } else {
            255
        };
        image::Rgba([v, v, v, 255])
    })
}
pub fn png(q: &qrcodegen::QrCode) -> Result<Vec<u8>> {
    let mut out = std::io::Cursor::new(vec![]);
    bitmap(q)
        .write_to(&mut out, ImageFormat::Png)
        .map_err(|_| SAVE)?;
    Ok(out.into_inner())
}

pub fn pdf(files: &[PathBuf], pages: &str, dest: &Path) -> Result<()> {
    use std::process::{Command, Stdio};
    let mut total = 0u64;
    for p in files {
        total = total.saturating_add(source(p)?.len());
        if total > 96 * 1024 * 1024 {
            return Err(PDF);
        }
    }
    let dir = std::env::current_exe()
        .map_err(|_| PDF)?
        .with_file_name("kernel");
    let mut child = crate::quiet(&mut Command::new(dir.join(if cfg!(windows) {
        "node.exe"
    } else {
        "node"
    })))
    .args(["--no-addons", "--max-old-space-size=384"])
    .arg(dir.join("pdf.cjs"))
    .current_dir(&dir)
    .env_remove("NODE_OPTIONS")
    .env_remove("NODE_PATH")
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .spawn()
    .map_err(|_| PDF)?;
    let input = serde_json::json!({"files":files,"pages":pages}).to_string();
    let wrote = child.stdin.take().unwrap().write_all(input.as_bytes());
    let stdout = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        use std::io::Read;
        let mut buf = vec![];
        stdout
            .take(160 * 1024 * 1024 + 1)
            .read_to_end(&mut buf)
            .map(|_| buf)
    });
    let start = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if start.elapsed() < Duration::from_secs(75) && wrote.is_ok() => {
                std::thread::sleep(Duration::from_millis(50))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(PDF);
            }
        }
    };
    if status.code() == Some(2) {
        return Err("页码无效，请用 1-3,5 这样的格式。");
    }
    let data = reader.join().map_err(|_| PDF)?.map_err(|_| PDF)?;
    if !status.success() || !data.starts_with(b"%PDF-") || data.len() > 160 * 1024 * 1024 {
        return Err(PDF);
    }
    save(dest, &data)
}

fn load_image(p: &Path) -> Result<image::DynamicImage> {
    if source(p)?.len() > 64 * 1024 * 1024 {
        return Err(IMAGE);
    }
    let reader = ImageReader::open(p)
        .and_then(|r| r.with_guessed_format())
        .map_err(|_| IMAGE)?;
    if !matches!(reader.format(), Some(ImageFormat::Png | ImageFormat::Jpeg)) {
        return Err(IMAGE);
    }
    let mut dec = reader.into_decoder().map_err(|_| IMAGE)?;
    let (w, h) = dec.dimensions();
    if w.max(h) > 32000 || w.saturating_mul(h) > 32_000_000 || dec.total_bytes() > 160_000_000 {
        return Err(IMAGE);
    }
    let orientation = dec.orientation().map_err(|_| IMAGE)?;
    let mut im = image::DynamicImage::from_decoder(dec).map_err(|_| IMAGE)?;
    im.apply_orientation(orientation);
    Ok(im)
}

pub fn thumbnail(p: &Path) -> Result<image::DynamicImage> {
    let im = load_image(p)?;
    Ok(if im.width() > 1280 || im.height() > 800 {
        im.thumbnail(1280, 800)
    } else {
        im
    })
}

pub fn decode_qr(p: &Path) -> Result<String> {
    const EMPTY: &str = "未识别到可读的文字二维码";
    let image = load_image(p)?;
    let (w, h) = image.dimensions();
    if w.min(h) < 21 {
        return Err(EMPTY);
    }
    let gray = if w.max(h) > 2048 {
        image.thumbnail(2048, 2048).into_luma8()
    } else {
        image.into_luma8()
    };
    let mut decoder = quircs::Quirc::default();
    for code in decoder
        .identify(gray.width() as usize, gray.height() as usize, &gray)
        .flatten()
    {
        if let Ok(data) = code.decode()
            && let Ok(text) = String::from_utf8(data.payload)
            && !text.trim().is_empty()
            && text.encode_utf16().count() <= 3000
            && !text
                .chars()
                .any(|ch| ch.is_control() && !matches!(ch, '\t' | '\n' | '\r'))
        {
            return Ok(text);
        }
    }
    Err(EMPTY)
}

pub fn image_file(p: &Path, max: u32, jpeg: bool) -> Result<PathBuf> {
    let mut im = load_image(p)?;
    let (w, h) = im.dimensions();
    if max > 0 && w.max(h) > max {
        im = im.resize(max, max, image::imageops::FilterType::Triangle)
    }
    let mut buf = std::io::Cursor::new(Vec::new());
    if jpeg {
        let mut rgba = im.into_rgba8();
        for pixel in rgba.pixels_mut() {
            let a = pixel[3] as u32;
            for i in 0..3 {
                pixel[i] = ((pixel[i] as u32 * a + 255 * (255 - a) + 127) / 255) as u8
            }
            pixel[3] = 255;
        }
        let rgb = image::DynamicImage::ImageRgba8(rgba).into_rgb8();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 85)
            .encode_image(&rgb)
            .map_err(|_| SAVE)?;
    } else {
        im.write_to(&mut buf, ImageFormat::Png).map_err(|_| SAVE)?
    }
    let dest = p.with_file_name(format!(
        "{}-snapling.{}",
        p.file_stem().ok_or(BAD)?.to_string_lossy(),
        if jpeg { "jpg" } else { "png" }
    ));
    save(&dest, buf.get_ref())?;
    Ok(dest)
}

pub fn target(p: &Path, template: &str, n: usize) -> Result<PathBuf> {
    let stem = p.file_stem().and_then(|s| s.to_str()).ok_or(BAD)?;
    let base = template
        .trim()
        .replace("{n}", &format!("{n:03}"))
        .replace("{name}", stem);
    if base.is_empty()
        || base.ends_with([' ', '.'])
        || base.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
        || base
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
    {
        return Err(INVALID);
    }
    let name = base.split('.').next().unwrap().trim().to_ascii_uppercase();
    if matches!(
        name.as_str(),
        "CON" | "AUX" | "PRN" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|prefix| {
        name.strip_prefix(prefix)
            .is_some_and(|v| v.chars().count() == 1 && "0123456789¹²³".contains(v))
    }) {
        return Err(INVALID);
    }
    let mut leaf = base;
    if let Some(ext) = p.extension() {
        leaf.push('.');
        leaf.push_str(ext.to_str().ok_or(BAD)?)
    }
    if p.extension().is_none() && Path::new(&leaf).extension().is_some() {
        return Err(INVALID);
    }
    if leaf.encode_utf16().count() > 255 {
        return Err(INVALID);
    }
    Ok(p.with_file_name(leaf))
}

#[derive(Clone)]
pub struct Plan {
    pub from: PathBuf,
    pub to: PathBuf,
    stamp: (u64, u64, u64),
}
#[cfg(unix)]
fn stamp(p: &Path) -> Result<(u64, u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let m = source(p)?;
    Ok((
        m.ino(),
        (m.mtime() as u64)
            .wrapping_mul(1_000_000_000)
            .wrapping_add(m.mtime_nsec() as u64),
        m.len(),
    ))
}
#[cfg(windows)]
fn stamp(p: &Path) -> Result<(u64, u64, u64)> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    source(p)?;
    // NTFS can reuse creation times when a recently deleted name is reused.
    let f = fs::File::open(p).map_err(|_| MODIFIED)?;
    let m = f.metadata().map_err(|_| MODIFIED)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(f.as_raw_handle(), &mut info) } == 0 {
        return Err(MODIFIED);
    }
    let id = ((info.nFileIndexHigh as u64) << 32) | info.nFileIndexLow as u64;
    Ok((id, m.last_write_time(), m.len()))
}
pub fn plan(files: &[PathBuf], template: &str) -> Result<Vec<Plan>> {
    files
        .iter()
        .enumerate()
        .map(|(i, p)| {
            Ok(Plan {
                from: p.clone(),
                to: target(p, template, i + 1)?,
                stamp: stamp(p)?,
            })
        })
        .collect()
}
#[cfg(unix)]
fn move_one(p: &Plan) -> bool {
    use std::ffi::{CString, c_char, c_int};
    use std::os::unix::ffi::OsStrExt;
    let (Ok(a), Ok(b)) = (
        CString::new(p.from.as_os_str().as_bytes()),
        CString::new(p.to.as_os_str().as_bytes()),
    ) else {
        return false;
    };
    if stamp(&p.from) != Ok(p.stamp) {
        return false;
    }
    // Both OS calls atomically fail on an occupied destination.
    #[cfg(target_os = "linux")]
    unsafe {
        unsafe extern "C" {
            fn renameat2(
                a: c_int,
                src: *const c_char,
                b: c_int,
                dst: *const c_char,
                flags: u32,
            ) -> c_int;
        }
        renameat2(-100, a.as_ptr(), -100, b.as_ptr(), 1) == 0
    }
    #[cfg(target_os = "macos")]
    unsafe {
        unsafe extern "C" {
            fn renamex_np(src: *const c_char, dst: *const c_char, flags: u32) -> c_int;
        }
        renamex_np(a.as_ptr(), b.as_ptr(), 4) == 0
    }
}
#[cfg(windows)]
fn move_one(p: &Plan) -> bool {
    use std::os::windows::ffi::OsStrExt;
    let wide = |path: &Path| {
        path.as_os_str()
            .encode_wide()
            .chain([0])
            .collect::<Vec<_>>()
    };
    // MoveFileW refuses to replace an existing target, including one created after preview.
    stamp(&p.from) == Ok(p.stamp)
        && unsafe { MoveFileW(wide(&p.from).as_ptr(), wide(&p.to).as_ptr()) != 0 }
}
impl Plan {
    fn reverse(&self) -> Plan {
        Plan {
            from: self.to.clone(),
            to: self.from.clone(),
            stamp: self.stamp,
        }
    }
}
pub fn execute(plan: &[Plan]) -> Result<Vec<Plan>> {
    let mut targets = HashSet::new();
    for p in plan {
        if stamp(&p.from) != Ok(p.stamp) {
            return Err(MODIFIED);
        }
        if !targets.insert(p.to.to_string_lossy().to_lowercase())
            || p.from != p.to && p.to.try_exists().map_err(|_| MODIFIED)?
        {
            return Err(COLLIDE);
        }
    }
    let mut undo: Vec<Plan> = Vec::new();
    for p in plan {
        if p.from != p.to {
            if !move_one(p) {
                let mut ok = true;
                for u in undo.iter().rev() {
                    ok &= move_one(u)
                }
                return Err(if ok {
                    MODIFIED
                } else {
                    "部分文件无法还原，请检查文件夹。"
                });
            }
            undo.push(p.reverse());
        }
    }
    if undo.is_empty() {
        return Err("文件名没有变化。");
    }
    Ok(plan.iter().map(Plan::reverse).collect())
}
