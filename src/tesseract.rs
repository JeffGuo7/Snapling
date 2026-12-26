//! Optional local recognizer. Never discover an executable via the working directory.
use crate::ocr::{Bounds, FAILED, GrayImage, Layout, Line, Recognizer, compact};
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
impl Tesseract {
    fn run(&self, image: &GrayImage, positions: bool) -> Result<String, &'static str> {
        // PGM requires no encoding library and lets the image stay in an anonymous pipe.
        let mut data = format!("P5\n{} {}\n255\n", image.width, image.height).into_bytes();
        data.extend_from_slice(&image.pixels);
        let mut command = Command::new(&self.executable);
        command.args(["stdin", "stdout", "-l", self.languages]);
        if positions {
            command.args(["-c", "tessedit_create_tsv=1"]);
        }
        let mut child = crate::quiet(&mut command)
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
                .take(1024 * 1024 + 1)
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
        if text.len() > 1024 * 1024 {
            return Err(FAILED);
        }
        Ok(text)
    }
}
impl Recognizer for Tesseract {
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
