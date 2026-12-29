//! Explicit, user-initiated Windows updates. A worker may prepare an installer,
//! but only the still-open About window can authorize its launch.
pub(super) mod http;
use super::{
    lan,
    package::{self, INSTALLER, Workspace},
};
use std::{
    fs, io,
    os::windows::fs::MetadataExt,
    path::Path,
    process::Command,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::Duration,
};

const ASSET: &str = "Snapling-Setup-x64.exe";
const MAX: usize = 128 * 1024 * 1024;
type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Error {
    Network,
    Invalid,
    Storage,
    Launch,
    Transfer,
}
impl Error {
    pub fn message(self) -> &'static str {
        match self {
            Self::Network => "连接失败，请检查网络",
            Self::Invalid => "校验失败，已停止更新",
            Self::Storage => "请检查磁盘空间和权限",
            Self::Launch => "无法启动安装程序",
            Self::Transfer => "请先关闭局域网传输",
        }
    }
}
impl From<io::Error> for Error {
    fn from(_: io::Error) -> Self {
        Self::Storage
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub version: String,
    pub bytes: usize,
    digest: String,
}

fn version(s: &str) -> Option<[u16; 3]> {
    let mut it = s.split('.');
    let mut result = [0; 3];
    for field in &mut result {
        let part = it.next()?;
        *field = part.parse().ok()?;
        if field.to_string() != part {
            return None;
        }
    }
    it.next().is_none().then_some(result)
}

impl Release {
    fn parse(raw: &[u8]) -> Result<Self> {
        let value: serde_json::Value = serde_json::from_slice(raw).map_err(|_| Error::Invalid)?;
        let id = value["version"].as_str().ok_or(Error::Invalid)?;
        version(id).ok_or(Error::Invalid)?;
        let bytes = value["bytes"]
            .as_u64()
            .filter(|n| (1..=MAX as u64).contains(n))
            .ok_or(Error::Invalid)?;
        let digest = value["sha256"]
            .as_str()
            .filter(|d| d.len() == 64 && d.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or(Error::Invalid)?;
        Ok(Self {
            version: id.to_owned(),
            bytes: bytes as usize,
            digest: digest.to_ascii_lowercase(),
        })
    }
    fn path(&self) -> String {
        format!(
            "/JeffGuo7/Snapling/releases/download/v{}/{ASSET}",
            self.version
        )
    }
    fn verify(&self, body: &[u8]) -> Result<()> {
        if body.len() != self.bytes || !body.starts_with(b"MZ") {
            return Err(Error::Invalid);
        }
        let hash = package::sha256(body).ok_or(Error::Invalid)?;
        if hash.iter().map(|b| format!("{b:02x}")).collect::<String>() != self.digest {
            return Err(Error::Invalid);
        }
        Ok(())
    }
    fn confirm(&self) -> Result<()> {
        let digest = http::get("github.com", &format!("{}.sha256", self.path()), 256)?;
        if digest != format!("{}  {ASSET}\n", self.digest).as_bytes() {
            return Err(Error::Invalid);
        }
        Ok(())
    }
    fn download(
        &self,
        base: &Path,
        progress: impl FnMut(usize) -> Result<()> + Send,
    ) -> Result<Prepared> {
        let workspace = Workspace::new(base, package::UPDATE_PREFIX)?;
        self.confirm()?;
        let bytes = http::download(&self.path(), self.bytes, progress)?;
        self.verify(&bytes)?;
        Prepared::new(workspace, &bytes)
    }
}
fn latest() -> Result<Release> {
    Release::parse(&http::get("snapling.net", "/release.json", 4096)?)
}

pub fn installed() -> bool {
    if super::store::packaged() {
        return false;
    }
    let Ok(base) = package::local_data() else {
        return false;
    };
    let path = base.join("Programs/Snapling/snapling.exe");
    path.is_file()
        && fs::canonicalize(path).ok().is_some_and(|p| {
            std::env::current_exe()
                .and_then(fs::canonicalize)
                .ok()
                .as_ref()
                == Some(&p)
        })
}

struct Prepared {
    // Drop the read lock before attempting to remove the staged file.
    lock: fs::File,
    workspace: Workspace,
}
impl Prepared {
    fn new(mut workspace: Workspace, data: &[u8]) -> Result<Self> {
        let lock = workspace.stage(data)?;
        Ok(Self { lock, workspace })
    }
    fn launch(self) -> Result<()> {
        if lan::is_open() {
            return Err(Error::Transfer);
        }
        if !installed() {
            return Err(Error::Launch);
        }
        let path = &self.workspace.path;
        Command::new(path.join(INSTALLER))
            .current_dir(path)
            .arg("/UPDATE")
            .spawn()
            .map_err(|_| Error::Launch)?;
        drop(self.lock);
        // The setup bootstrapper passes the workspace name to the restarted app.
        // The image is still mapped until setup exits.
        Ok(())
    }
}

fn clean(base: &Path, name: &str) {
    if !package::update_name(name) {
        return;
    }
    let dir = base.join(name);
    for _ in 0..50 {
        let Ok(meta) = dir.symlink_metadata() else {
            return;
        };
        if !meta.is_dir() || meta.file_attributes() & 0x400 != 0 {
            return;
        } // reparse point
        if fs::remove_file(dir.join(INSTALLER)).is_ok() {
            let _ = fs::remove_dir(dir);
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
}
pub fn cleanup_after_restart() {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|a| a == "--updated-from")
        && let Some(name) = args.next().and_then(|s| s.into_string().ok())
        && package::update_name(&name)
        && installed()
        && let Ok(base) = package::local_data()
    {
        let _ = thread::Builder::new().spawn(move || clean(&base, &name));
    }
}

enum Event {
    Checked(Release),
    Progress(u8),
    Ready(Prepared),
}
#[derive(Default, Clone, Debug, PartialEq)]
pub enum State {
    #[default]
    Idle,
    Checking,
    Current,
    Available(Release),
    Downloading(u8),
    Failed(Error),
    Manual,
}
#[derive(Default)]
pub struct Client {
    pub state: State,
    events: Option<Receiver<Result<Event>>>,
    lifetime: std::sync::Arc<()>,
}
impl State {
    fn checked(release: Release, current: &str, installed: bool) -> Self {
        let Some(current) = version(current) else {
            return Self::Manual;
        };
        if version(&release.version) <= Some(current) {
            Self::Current
        } else if installed {
            Self::Available(release)
        } else {
            Self::Manual
        }
    }
}

impl Client {
    pub fn busy(&self) -> bool {
        self.events.is_some()
    }
    pub fn click(&mut self) {
        if super::store::packaged() {
            return;
        }
        if self.busy() {
            *self = Self::default();
            return;
        }
        let release = match &self.state {
            State::Available(r) => {
                if lan::is_open() {
                    self.state = State::Failed(Error::Transfer);
                    return;
                }
                Some(r.clone())
            }
            _ => None,
        };
        self.state = if release.is_some() {
            State::Downloading(0)
        } else {
            State::Checking
        };
        let (tx, rx) = mpsc::channel();
        let panel = std::sync::Arc::downgrade(&self.lifetime);
        if thread::Builder::new()
            .name("snapling-update".into())
            .spawn(move || {
                let result = (|| {
                    if let Some(r) = release {
                        let mut last = None;
                        r.download(&package::local_data()?, |n| {
                            if panel.upgrade().is_none() {
                                return Err(Error::Network);
                            }
                            let pct = (n * 100 / r.bytes) as u8;
                            if last != Some(pct) {
                                tx.send(Ok(Event::Progress(pct)))
                                    .map_err(|_| Error::Network)?;
                                last = Some(pct);
                            }
                            Ok(())
                        })
                        .map(Event::Ready)
                    } else {
                        latest().map(Event::Checked)
                    }
                })();
                let _ = tx.send(result);
            })
            .is_err()
        {
            self.state = State::Failed(Error::Launch);
            return;
        }
        self.events = Some(rx);
    }

    // Called only on the UI thread. Closing the panel drops the receiver and
    // any queued Prepared, including the temporary file and its read lock.
    pub fn poll(&mut self) -> bool {
        while let Some(rx) = &self.events {
            let result = match rx.try_recv() {
                Ok(r) => r,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => Err(Error::Network),
            };
            if let Ok(Event::Progress(pct)) = result {
                self.state = State::Downloading(pct);
                continue;
            }
            self.events = None;
            self.state = match result {
                Ok(Event::Checked(r)) => State::checked(r, env!("CARGO_PKG_VERSION"), installed()),
                Ok(Event::Ready(file)) => match file.launch() {
                    Ok(()) => return true,
                    Err(e) => State::Failed(e),
                },
                Err(e) => State::Failed(e),
                Ok(Event::Progress(_)) => unreachable!(),
            };
        }
        false
    }
}

#[cfg(test)]
mod tests;
