//! Private pipe contract shared by the desktop host and the offline worker.
//! The only variable argument is an identifier, never a model path. Each frame
//! is a bounded snapshot (LE length, sample rate and signed mono PCM). The high
//! bit marks the last frame. Intermediate text must never be executed.
pub const LAST: u32 = 1 << 31;
pub const MAX_BYTES: u32 = 4 + 192_000 * 30 * 2;
pub const MAX_PREVIEWS: u32 = 16;
pub type Asset = (&'static str, u64, &'static str);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pack {
    Light,
    Multi,
}
impl Pack {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "light" => Some(Self::Light),
            "multi" => Some(Self::Multi),
            _ => None,
        }
    }
    pub fn dir(self) -> &'static str {
        match self {
            Self::Light => "paraformer",
            Self::Multi => "sensevoice",
        }
    }
    pub fn assets(self, root: &std::path::Path) -> [Asset; 2] {
        let mut files = match self {
            Self::Light => [
                (
                    "model.int8.onnx",
                    81_828_675,
                    "3ef6c19369b912f7caf3cef8e545c5ccd1a33d9d7ec792a46668dc41c4b229ec",
                ),
                (
                    "tokens.txt",
                    75_352,
                    "4b2d964e18b9cf139b473003b6698fb2ed9a2a5ec55b93daa677b28f578897aa",
                ),
            ],
            Self::Multi => [
                (
                    "model.int8.onnx",
                    239_233_841,
                    "c71f0ce00bec95b07744e116345e33d8cbbe08cef896382cf907bf4b51a2cd51",
                ),
                (
                    "tokens.txt",
                    315_894,
                    "f449eb28dc567533d7fa59be34e2abca8784f771850c78a47fb731a31429a1dc",
                ),
            ],
        };
        // CPU extended graph optimizations generated with ONNX Runtime
        // 1.28.0 on Windows x64. Never trust or execute an unpinned cache.
        // The upstream artifact remains the portable default.
        if self == Self::Light
            && cfg!(all(windows, target_arch = "x86_64"))
            && root.join("model.cpu.int8.onnx").exists()
        {
            files[0] = (
                "model.cpu.int8.onnx",
                80_498_145,
                "e46692e1b5d27cda58a6fb690854a610625bd6f61e3bc9204b7dccf3a2bad29b",
            );
        }
        files
    }
}

/// The read-only app bundle and a user's optional data have separate lifecycles.
pub fn model_dir(pack: Pack, exe: &std::path::Path) -> Option<std::path::PathBuf> {
    let sibling = exe.with_file_name(pack.dir());
    if sibling.is_dir() {
        return Some(sibling);
    }
    user_dir(pack)
}

pub fn user_dir(pack: Pack) -> Option<std::path::PathBuf> {
    use std::{env::var_os, path::PathBuf};
    #[cfg(windows)]
    let base = PathBuf::from(var_os("LOCALAPPDATA")?).join("Snapling");
    #[cfg(target_os = "macos")]
    let base = PathBuf::from(var_os("HOME")?).join("Library/Application Support/Snapling");
    #[cfg(target_os = "linux")]
    let base = var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| Some(PathBuf::from(var_os("HOME")?).join(".local/share")))?
        .join("snapling");
    base.is_absolute()
        .then(|| base.join("speech").join(pack.dir()))
}
