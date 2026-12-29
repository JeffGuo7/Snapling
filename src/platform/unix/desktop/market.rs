use super::*;
use sha2::{Digest, Sha256};
const NETWORK: &str = "连接失败，请检查网络";
const STORE: &str = "https://plugins.snapling.net/";

fn get(url: &str, limit: usize) -> Result<Vec<u8>> {
    let mut child = Command::new("/usr/bin/curl")
        .args([
            "-q",
            "--silent",
            "--fail",
            "--proto",
            "=https",
            "--connect-timeout",
            "5",
            "--max-time",
            "15",
            "--max-filesize",
            &limit.to_string(),
            "--url",
            url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| NETWORK)?;
    let mut bytes = Vec::new();
    let read = child
        .stdout
        .take()
        .unwrap()
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes);
    let status = child.wait().map_err(|_| NETWORK)?;
    if read.is_err() || !status.success() {
        return Err(NETWORK.into());
    }
    if bytes.len() > limit {
        return Err(INVALID.into());
    }
    Ok(bytes)
}
impl Host {
    pub(super) fn refresh(&mut self) -> Result<()> {
        let path = self.path.with_file_name("plugin-index.json");
        match get(&format!("{STORE}catalog.json"), library::INDEX_LIMIT).and_then(|data| {
            let rows = library::parse(&data).ok_or(INVALID)?;
            let _ =
                fs::create_dir_all(path.parent().unwrap()).and_then(|_| home::save(&path, &data));
            Ok(rows)
        }) {
            Ok(rows) => {
                self.rows = rows;
                self.offline = false;
            }
            Err(e) => {
                self.offline = true;
                if self.rows.is_empty() {
                    self.rows = fs::metadata(&path)
                        .ok()
                        .filter(|m| m.len() <= library::INDEX_LIMIT as u64)
                        .and_then(|_| fs::read(path).ok())
                        .and_then(|b| library::parse(&b))
                        .ok_or(e)?;
                }
            }
        }
        Ok(())
    }
    pub(super) fn install(&mut self, id: &str, import: bool) -> Result<()> {
        let (mut plugins, author) = if import {
            let paths = native::files("", true)?;
            if paths.is_empty() {
                return Err(CANCEL.into());
            }
            if paths.len() > 64 {
                return Err(render("一次可导入 1 至 {} 个插件。", &["64"]));
            }
            let batch = paths
                .iter()
                .map(|path| Plugin::open(path))
                .collect::<Result<Vec<_>>>()?;
            (batch, t("本机"))
        } else {
            let r = self.rows.iter().find(|r| r.id() == id).ok_or(INVALID)?;
            if !matches!(r.status(&self.catalog), Status::Install | Status::Update) {
                return Err(INVALID.into());
            }
            let data = get(&format!("{STORE}{}", r.field("file")), r.bytes)?;
            let plugin = r
                .verify(&data, Sha256::digest(&data).into())
                .ok_or(INVALID)?;
            (vec![plugin], r.field("author"))
        };
        self.catalog.prepare_import(plugins.clone())?;
        for p in &mut plugins {
            p.pinned = false;
            let button = if self.catalog.find(&p.id).is_some() {
                "替换"
            } else {
                "安装"
            };
            let instruction = if let Kind::Model(s) = &p.kind {
                s.as_str()
            } else {
                ""
            };
            let msg = format!(
                "{}  {}  ·  {}\n{}\n{}\n{}\n{}",
                p.display_name(),
                p.version,
                author,
                p.id,
                p.summary(),
                p.permission(),
                instruction
            );
            if !confirm(&msg, button)? {
                return Err(CANCEL.into());
            }
        }
        self.catalog.change(&self.path, Change::Import(plugins))
    }
}

// Never offer the Windows installer or execute URLs from a remote document.
pub(super) fn update() -> Result<Value> {
    let data = get("https://snapling.net/release.json", 16384)?;
    let meta: Value = serde_json::from_slice(&data).map_err(|_| NETWORK)?;
    let key = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
    let version = prop(&meta["platforms"][key], "version");
    let Some(latest) = library::version(version) else {
        return Ok(json!({"notice":t("此平台暂未发布安装包。")}));
    };
    if latest <= library::version(env!("CARGO_PKG_VERSION")).unwrap() {
        return Ok(json!({"notice":t("已是最新版本")}));
    }
    if confirm(&format!("Snapling {version}"), "打开")? {
        let url = format!("https://github.com/JeffGuo7/Snapling/releases/tag/v{version}");
        Command::new(if cfg!(target_os = "macos") {
            "/usr/bin/open"
        } else {
            "/usr/bin/xdg-open"
        })
        .arg(url)
        .status()
        .map_err(|_| NETWORK)?;
    }
    Ok(json!({}))
}
