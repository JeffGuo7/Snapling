//! A native component is an official, independently versioned executable.
//! No path, argument, key or network destination comes from a plugin file.
use super::{Kind, Plugin};
use ed25519_dalek::{Signature, VerifyingKey};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub const SHEETS: &str = "studio.sheets";
pub const INVALID: &str = "独立组件缺失或签名无效，请重新安装插件。";
pub const LIMIT: usize = 96 * 1024 * 1024;
const RUN: &str = if cfg!(windows) { "run.exe" } else { "run" };
type Result<T> = std::result::Result<T, &'static str>;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spec {
    stem: String,
}
impl Spec {
    pub fn for_plugin(plugin: &Plugin) -> Option<Self> {
        if !matches!(plugin.kind, Kind::Component)
            || !matches!(plugin.id.as_str(), "studio.voiceover" | SHEETS)
            || super::library::version(&plugin.version).is_none()
        {
            return None;
        }
        Some(Self {
            stem: format!(
                "{}-{}-{}-{}",
                plugin.id,
                plugin.version,
                std::env::consts::OS,
                std::env::consts::ARCH
            ),
        })
    }
    pub fn asset(&self) -> String {
        format!("{}.slc", self.stem)
    }
    pub fn path(&self) -> String {
        format!(
            "/JeffGuo7/Snapling-Plugins/releases/download/components-{}/{}",
            self.stem,
            self.asset()
        )
    }
    fn dir(&self, config: &Path) -> PathBuf {
        config.with_file_name("components").join(&self.stem)
    }
    fn verify(&self, public: &str, sig: &[u8], digest: &[u8]) -> Result<()> {
        let key = public.parse::<HexKey>()?.0;
        let signature = Signature::from_slice(sig).map_err(|_| INVALID)?;
        let mut msg = format!("Snapling/1/{}\n", self.stem).into_bytes();
        msg.extend(digest);
        VerifyingKey::from_bytes(&key)
            .map_err(|_| INVALID)?
            .verify_strict(&msg, &signature)
            .map_err(|_| INVALID)
    }
    pub fn authenticate(self, data: Vec<u8>) -> Result<Verified> {
        if data.len() <= 64 || data.len() > LIMIT {
            return Err(INVALID);
        }
        let (sig, body) = data.split_at(64);
        self.verify(key()?, sig, &Sha256::digest(body))?;
        Ok(Verified { spec: self, data })
    }
    fn checked(&self, config: &Path) -> Result<PathBuf> {
        let dir = self.dir(config);
        let exe = dir.join(RUN);
        if !dir
            .parent()
            .is_some_and(|p| p.symlink_metadata().is_ok_and(|m| m.is_dir()))
            || !dir
                .join("signature")
                .symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.len() == 64)
            || !dir.symlink_metadata().is_ok_and(|m| m.is_dir())
            || !exe
                .symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.len() <= LIMIT as u64)
        {
            return Err(INVALID);
        }
        let mut sig = Vec::new();
        File::open(dir.join("signature"))
            .and_then(|f| f.take(65).read_to_end(&mut sig))
            .map_err(|_| INVALID)?;
        let mut digest = Sha256::new();
        std::io::copy(&mut File::open(&exe).map_err(|_| INVALID)?, &mut digest)
            .map_err(|_| INVALID)?;
        self.verify(key()?, &sig, &digest.finalize())?;
        Ok(exe)
    }
    pub fn remove(&self, config: &Path) {
        let dir = self.dir(config);
        if dir
            .parent()
            .is_some_and(|p| p.symlink_metadata().is_ok_and(|m| m.is_dir()))
            && dir.symlink_metadata().is_ok_and(|m| m.is_dir())
        {
            for f in [RUN, "signature"] {
                let _ = fs::remove_file(dir.join(f));
            }
            let _ = fs::remove_dir(dir);
        }
    }
}
struct HexKey([u8; 32]);
impl std::str::FromStr for HexKey {
    type Err = &'static str;
    fn from_str(s: &str) -> Result<Self> {
        if s.len() != 64 || !s.is_ascii() {
            return Err(INVALID);
        }
        let mut b = [0; 32];
        for (i, v) in b.iter_mut().enumerate() {
            *v = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).map_err(|_| INVALID)?
        }
        Ok(Self(b))
    }
}
fn key() -> Result<&'static str> {
    #[cfg(test)]
    if let Some(key) = option_env!("SNAPLING_COMPONENT_PUBLIC_KEY") {
        return Ok(key);
    }
    Ok("31b305bfa1dd2ab19870c4d01435b882eb17f311034c915ba52381c87ef115d9")
}
pub struct Verified {
    spec: Spec,
    data: Vec<u8>,
}
impl Verified {
    pub fn size(&self) -> usize {
        self.data.len()
    }
    pub fn install(&self, config: &Path) -> Result<()> {
        if self.spec.checked(config).is_ok() {
            return Ok(());
        }
        let dest = self.spec.dir(config);
        let parent = dest.parent().ok_or(INVALID)?;
        fs::create_dir_all(parent).map_err(|_| INVALID)?;
        if !parent.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            return Err(INVALID);
        }
        let stage = parent.join(format!(
            ".{}-{}-{}",
            self.spec.stem,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::create_dir(&stage).map_err(|_| INVALID)?;
        let save = || -> std::io::Result<()> {
            let (sig, body) = self.data.split_at(64);
            for (name, bytes) in [(RUN, body), ("signature", sig)] {
                let mut f = File::create_new(stage.join(name))?;
                f.write_all(bytes)?;
                f.sync_all()?;
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(stage.join(RUN), fs::Permissions::from_mode(0o700))?;
            }
            if dest.exists() {
                self.spec.remove(config);
            }
            fs::rename(&stage, &dest)
        };
        if save().is_err() {
            let _ = fs::remove_dir_all(&stage);
            return Err(INVALID);
        }
        Ok(())
    }
}
pub fn adjacent(plugin: &Plugin, file: &Path, config: &Path) -> Result<()> {
    if let Some(spec) = Spec::for_plugin(plugin) {
        if spec.checked(config).is_ok() {
            return Ok(());
        }
        let mut data = Vec::new();
        File::open(file.with_file_name(spec.asset()))
            .and_then(|f| f.take(LIMIT as u64 + 1).read_to_end(&mut data))
            .map_err(|_| INVALID)?;
        spec.authenticate(data)?.install(config)?;
    }
    Ok(())
}
pub fn notice(plugin: &Plugin) -> &'static str {
    crate::locale::t(if plugin.id == SHEETS {
        "表格在独立窗口处理。仅在确认后发送模型请求。"
    } else {
        "独立程序将在本机运行，声音包在插件内另行下载。"
    })
}

fn spawn(plugin: &Plugin, config: &Path, draft: &str) -> Result<std::process::Child> {
    let spec = Spec::for_plugin(plugin).ok_or(INVALID)?;
    let exe = spec.checked(config)?;
    let mut cmd = Command::new(&exe);
    if plugin.id == SHEETS {
        if draft.len() > 2048 {
            return Err(INVALID);
        }
        cmd.args(["--lang", crate::locale::ui().tag(), "--sheet-plugin"]);
        if !draft.is_empty() {
            cmd.arg("--draft-stdin");
        }
    } else {
        if !draft.is_empty() {
            return Err(INVALID);
        }
        let data = config.with_file_name("component-data").join(&plugin.id);
        fs::create_dir_all(&data).map_err(|_| INVALID)?;
        cmd.arg(crate::locale::ui().tag()).arg(data);
    }
    let mut child = cmd
        .current_dir(exe.parent().ok_or(INVALID)?)
        .stdin(if draft.is_empty() {
            Stdio::null()
        } else {
            Stdio::piped()
        })
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| INVALID)?;
    if child
        .stdin
        .take()
        .is_some_and(|mut pipe| pipe.write_all(draft.as_bytes()).is_err())
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err(INVALID);
    }
    Ok(child)
}
pub fn launch(plugin: &Plugin, config: &Path) -> Result<()> {
    launch_draft(plugin, config, "")
}
pub fn launch_draft(plugin: &Plugin, config: &Path, draft: &str) -> Result<()> {
    let mut child = spawn(plugin, config, draft)?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separate_sheet_identity_is_reserved() {
        let src = include_str!("../../assistant/plugin/studio.sheets.snapling");
        let plugin = Plugin::parse(src.as_bytes()).unwrap();
        assert!(
            Spec::for_plugin(&plugin)
                .unwrap()
                .asset()
                .starts_with("studio.sheets-0.1.0-")
        );
        assert!(Plugin::parse(src.replace(SHEETS, "third.party").as_bytes()).is_err());
        assert!(
            Plugin::parse(
                src.replace("\"capability\": \"sheets\"", "\"prompt\": \"send\"")
                    .as_bytes()
            )
            .is_err()
        );
    }
    #[test]
    fn binds_component_platform_version_and_payload() {
        let key = ed25519_dalek::SigningKey::from_bytes(&[31; 32]);
        let hex = key
            .verifying_key()
            .to_bytes()
            .iter()
            .map(|n| format!("{n:02x}"))
            .collect::<String>();
        use ed25519_dalek::Signer;
        let spec = Spec {
            stem: "demo-1-linux".into(),
        };
        let mut msg = b"Snapling/1/demo-1-linux\n".to_vec();
        msg.extend(Sha256::digest(b"test"));
        let sig = key.sign(&msg).to_bytes();
        assert!(spec.verify(&hex, &sig, &Sha256::digest(b"test")).is_ok());
        assert!(spec.verify(&hex, &sig, &Sha256::digest(b"other")).is_err());
        assert!(
            Spec {
                stem: "demo-2-linux".into()
            }
            .verify(&hex, &sig, &Sha256::digest(b"test"))
            .is_err()
        );
    }

    #[test]
    #[ignore = "run scripts/component-smoke.py with a sibling plugin checkout"]
    fn signed_install() {
        use crate::plugins::{Catalog, Change};
        let base = PathBuf::from(std::env::var_os("SNAPLING_COMPONENT_FIXTURE").unwrap());
        let manifest = base.join("studio.voiceover.snapling");
        let config = base.join("plugins.json");
        let mut catalog = Catalog::load(&config).unwrap();
        let p = Plugin::open(&manifest).unwrap();
        let rows =
            crate::plugins::library::parse(&fs::read(base.join("catalog.json")).unwrap()).unwrap();
        let entry = rows.iter().find(|row| row.id() == p.id).unwrap();
        assert_eq!(entry.field("group"), "official");
        let bytes = fs::read(&manifest).unwrap();
        let verified = entry.verify(&bytes, Sha256::digest(&bytes).into()).unwrap();
        assert!(!verified.pinned && matches!(verified.kind, Kind::Component));
        let spec = Spec::for_plugin(&p).unwrap();
        let mut bad = fs::read(base.join(spec.asset())).unwrap();
        bad[0] ^= 1;
        assert!(spec.clone().authenticate(bad).is_err());
        adjacent(&p, &manifest, &config).unwrap();
        catalog
            .change(&config, Change::Install(Box::new(p.clone())))
            .unwrap();
        let mut child = spawn(&p, &config, "").unwrap();
        let marker = base.join("component-data").join(&p.id).join("studio.lock");
        let mut started = false;
        for _ in 0..100 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            if marker.is_file() {
                started = true;
                break;
            }
            if child.try_wait().unwrap().is_some() {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
        let running = child.try_wait().unwrap().is_none();
        let _ = child.kill();
        child.wait().unwrap();
        assert!(started && running);
        fs::write(spec.checked(&config).unwrap(), b"corrupt").unwrap();
        assert!(spawn(&p, &config, "").is_err());
        let i = catalog.find(&p.id).unwrap();
        catalog.change(&config, Change::Remove(i)).unwrap();
        assert!(!spec.dir(&config).exists());
        assert!(marker.is_file());
    }
}
