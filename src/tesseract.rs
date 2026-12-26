//! Optional local recognizer. Never discover an executable via the working directory.
use crate::ocr::{FAILED, GrayImage, Recognizer, compact};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
pub struct Tesseract {
    executable: PathBuf,
    languages: &'static str,
}
impl Tesseract {
    pub fn find() -> Option<Self> {
        #[cfg(windows)]
        let paths = [
            PathBuf::from(std::env::var_os("ProgramFiles")?).join("Tesseract-OCR/tesseract.exe")
        ];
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
            language_pair(&data)?
        } else {
            "chi_sim+eng"
        };
        Some(Self {
            executable,
            languages,
        })
    }
}
fn language_pair(data: &Path) -> Option<&'static str> {
    match (
        data.join("chi_sim.traineddata").is_file(),
        data.join("eng.traineddata").is_file(),
    ) {
        (true, true) => Some("chi_sim+eng"),
        (false, true) => Some("eng"),
        (true, false) => Some("chi_sim"),
        _ => None,
    }
}
impl Recognizer for Tesseract {
    fn read(&self, image: &GrayImage) -> Result<String, &'static str> {
        // PGM requires no encoding library and lets the image stay in an anonymous pipe.
        let mut data = format!("P5\n{} {}\n255\n", image.width, image.height).into_bytes();
        data.extend_from_slice(&image.pixels);
        let mut command = Command::new(&self.executable);
        let mut child = crate::quiet(&mut command)
            .args(["stdin", "stdout", "-l", self.languages])
            .env_remove("TESSDATA_PREFIX")
            .env("OMP_THREAD_LIMIT", "2")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| FAILED)?;
        let mut input = child.stdin.take().unwrap();
        let output = child.stdout.take().unwrap();
        let writer = std::thread::spawn(move || input.write_all(&data));
        let reader = std::thread::spawn(move || {
            let mut text = String::new();
            output
                .take(128 * 1024)
                .read_to_string(&mut text)
                .map(|_| text)
        });
        let start = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break,
                Ok(None) if start.elapsed() < Duration::from_secs(9) => {
                    std::thread::sleep(Duration::from_millis(25))
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("本地文字识别失败，请检查 Tesseract 语言数据或缩小选区。");
                }
            }
        }
        writer.join().ok().and_then(Result::ok).ok_or(FAILED)?;
        let text = reader.join().ok().and_then(Result::ok).ok_or(FAILED)?;
        Ok(text
            .lines()
            .map(compact)
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>()
            .join("\n"))
    }
}
