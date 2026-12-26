//! Optional local recognizer. Never discover an executable via the working directory.
use crate::ocr::{Bounds, FAILED, GrayImage, Layout, Line, Recognizer, compact};
use crate::translation::process::run_to_end;
use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};
pub struct Tesseract<F = fn() -> bool> {
    stale: F,
    executable: PathBuf,
    languages: &'static str,
}
impl Tesseract {
    #[cfg(windows)]
    fn windows_path() -> Option<PathBuf> {
        Some(PathBuf::from(std::env::var_os("ProgramFiles")?).join("Tesseract-OCR/tesseract.exe"))
    }

    /// Inventory the same files used by the local recognizer without starting it.
    #[cfg(windows)]
    pub fn installed_languages() -> Vec<crate::locale::Language> {
        let Some(exe) = Self::windows_path().filter(|p| p.is_file()) else {
            return Vec::new();
        };
        let data = exe.with_file_name("tessdata");
        crate::locale::LANGUAGES
            .into_iter()
            .filter(|lang| language_pair(&data, &[&lang.tag()[..2]]).is_some())
            .collect()
    }

    pub fn find() -> Option<Self> {
        #[cfg(windows)]
        let paths = [Self::windows_path()?];
        #[cfg(not(windows))]
        let paths = [
            "/usr/bin/tesseract",
            "/opt/homebrew/bin/tesseract",
            "/usr/local/bin/tesseract",
        ]
        .map(PathBuf::from);
        let executable = paths.into_iter().find(|path| path.is_file())?;
        let data = executable.parent()?.join("tessdata");
        let languages = if data.is_dir() {
            language_pair(&data, crate::locale::prefs().ocr_priority())?
        } else {
            match crate::locale::prefs().ocr.unwrap_or_else(crate::locale::ui) {
                crate::locale::Language::Ja => "jpn+eng",
                crate::locale::Language::Ko => "kor+eng",
                crate::locale::Language::En => "eng",
                crate::locale::Language::Zh => "chi_sim+eng",
            }
        };
        Some(Self {
            executable,
            languages,
            stale: || false,
        })
    }
    pub fn cancellable<F: Fn() -> bool>(self, stale: F) -> Tesseract<F> {
        Tesseract {
            executable: self.executable,
            languages: self.languages,
            stale,
        }
    }
}
fn language_pair(data: &Path, priority: &[&str]) -> Option<&'static str> {
    let english = data.join("eng.traineddata").is_file();
    for &prefix in priority {
        let (name, pair) = match prefix {
            "zh" | "zh-hans" => ("chi_sim", "chi_sim+eng"),
            "ko" => ("kor", "kor+eng"),
            "ja" => ("jpn", "jpn+eng"),
            _ => ("eng", "eng"),
        };
        if data.join(format!("{name}.traineddata")).is_file() {
            return Some(if english { pair } else { name });
        }
    }
    None
}
impl<F: Fn() -> bool> Tesseract<F> {
    fn run(&self, image: &GrayImage, positions: bool) -> Result<String, &'static str> {
        if (self.stale)() {
            return Err("已取消");
        }
        let deadline = Instant::now() + Duration::from_secs(9);
        // PGM requires no encoding library and lets the image stay in an anonymous pipe.
        let mut data = format!("P5\n{} {}\n255\n", image.width, image.height).into_bytes();
        data.extend_from_slice(&image.pixels);
        let mut command = Command::new(&self.executable);
        command.args(["stdin", "stdout", "-l", self.languages]);
        if positions {
            command.args(["-c", "tessedit_create_tsv=1"]);
        }
        command
            .env_remove("TESSDATA_PREFIX")
            .env("OMP_THREAD_LIMIT", "2");
        run_to_end(&mut command, data, deadline, &self.stale).map_err(|error| match error.kind() {
            ErrorKind::Interrupted => "已取消",
            ErrorKind::TimedOut => "本地文字识别超时，请缩小选区后重试。",
            ErrorKind::Other => "本地文字识别失败，请检查 Tesseract 语言数据或缩小选区。",
            _ => FAILED,
        })
    }
}
impl<F: Fn() -> bool> Recognizer for Tesseract<F> {
    fn layout(&self, image: &GrayImage) -> Result<Layout, &'static str> {
        tsv(&self.run(image, true)?, image.width, image.height)
    }
    fn read(&self, image: &GrayImage) -> Result<String, &'static str> {
        Ok(self
            .run(image, false)?
            .lines()
            .map(compact)
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>()
            .join("\n"))
    }
}

fn tsv(data: &str, width: i32, height: i32) -> Result<Layout, &'static str> {
    let mut layout = Layout::default();
    let mut row = Line::default();
    for line in data
        .lines()
        .filter(|l| l.starts_with("5\t") || l.starts_with("4\t"))
    {
        if line.starts_with("4\t") {
            row.finish(&mut layout);
            continue;
        }
        let cols: Vec<_> = line.splitn(12, '\t').collect();
        if cols.len() != 12 {
            return Err(FAILED);
        }
        let n = |i: usize| cols[i].parse::<i32>().map_err(|_| FAILED);
        let (left, top) = (n(6)?, n(7)?);
        let right = left.checked_add(n(8)?).ok_or(FAILED)?;
        let bottom = top.checked_add(n(9)?).ok_or(FAILED)?;
        if left < 0 || top < 0 || right > width || bottom > height || right <= left || bottom <= top
        {
            return Err(FAILED);
        }
        row.word(
            &mut layout,
            cols[11],
            Bounds {
                left,
                top,
                right,
                bottom,
            },
        );
    }
    row.finish(&mut layout);
    Ok(layout)
}
#[test]
fn installed_data_respects_language_selection_and_optional_english() {
    let data = std::env::temp_dir().join(format!("snapling-ocr-{}", std::process::id()));
    std::fs::create_dir(&data).unwrap();
    let japanese = data.join("jpn.traineddata");
    let english = data.join("eng.traineddata");
    std::fs::write(&japanese, []).unwrap();
    assert_eq!(language_pair(&data, &["zh", "ja"]), Some("jpn"));
    assert_eq!(language_pair(&data, &["ko"]), None);
    std::fs::write(&english, []).unwrap();
    assert_eq!(language_pair(&data, &["ja"]), Some("jpn+eng"));
    assert_eq!(language_pair(&data, &["en", "ja"]), Some("eng"));
    assert_eq!(language_pair(&data, &["ko"]), None);
    std::fs::remove_file(japanese).unwrap();
    std::fs::remove_file(english).unwrap();
    std::fs::remove_dir(data).unwrap();
}

#[test]
fn cancelled_reader_skips_the_executable() {
    let local: Tesseract = Tesseract {
        executable: PathBuf::from("nonexistent-mock-tesseract"),
        languages: "eng",
        stale: || false,
    };
    let local = local.cancellable(|| true);
    let image = GrayImage {
        width: 1,
        height: 1,
        pixels: vec![0],
    };
    assert_eq!(local.read(&image), Err("已取消"));
    assert!(matches!(local.layout(&image), Err("已取消")));
}

#[test]
fn columns_and_lines() {
    let data = "5\t1\t1\t1\t1\t1\t1\t2\t32\t10\t97\tOpen\n5\t1\t1\t1\t1\t2\t38\t2\t28\t9\t96\tfile\n5\t1\t1\t1\t1\t3\t130\t2\t34\t10\t99\tSave\n4\t1\t1\t1\t2\t0\t2\t33\t31\t12\t-1\t\n5\t1\t1\t1\t2\t1\t2\t33\t31\t12\t98\tExit";
    let layout = tsv(data, 200, 60).unwrap();
    assert_eq!(layout.text, "Open file\nSave\nExit");
    assert_eq!(
        layout.boxes[0],
        Bounds {
            left: 1,
            top: 2,
            right: 66,
            bottom: 12
        }
    );
    assert!(tsv(data, 100, 60).is_err());
}
