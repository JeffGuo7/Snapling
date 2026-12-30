use super::*;
use sha2::{Digest, Sha256};
use snapling::plugins::component;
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
            if limit == component::LIMIT {
                "--location"
            } else {
                "--no-location"
            },
            "--max-redirs",
            "2",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "5",
            "--max-time",
            if limit == component::LIMIT {
                "180"
            } else {
                "15"
            },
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
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[derive(Default)]
pub(super) struct Refresh(Option<Receiver<Result<Vec<Listing>>>>);

fn cached(path: &std::path::Path) -> Option<Vec<Listing>> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(library::INDEX_LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    library::parse(&bytes)
}

impl Host {
    // Only the host owns the catalog. The worker receives no query, credential or UI handle.
    pub(super) fn refresh(&mut self, start: bool) -> Result<Value> {
        let path = self.path.with_file_name("plugin-index.json");
        if start && self.refresh.0.is_none() {
            if self.rows.is_empty() {
                self.rows = cached(&path).unwrap_or_default();
            }
            let (tx, rx) = mpsc::sync_channel(1);
            std::thread::Builder::new()
                .name("plugin-library".into())
                .spawn(move || {
                    let result = get(&format!("{STORE}catalog.json"), library::INDEX_LIMIT)
                        .and_then(|data| {
                            let rows = library::parse(&data).ok_or(INVALID)?;
                            let _ = fs::create_dir_all(path.parent().unwrap())
                                .and_then(|_| home::save(&path, &data));
                            Ok(rows)
                        });
                    let _ = tx.send(result);
                })
                .map_err(|_| NETWORK)?;
            self.refresh.0 = Some(rx);
        }
        if let Some(rx) = &self.refresh.0 {
            let result = match rx.try_recv() {
                Err(TryRecvError::Empty) => {
                    return Ok(if start {
                        json!({"refreshing":true,"store":self.listings()})
                    } else {
                        json!({"refreshing":true})
                    });
                }
                Err(TryRecvError::Disconnected) => Err(NETWORK.into()),
                Ok(result) => result,
            };
            self.refresh.0 = None;
            self.offline = result.is_err();
            snapling::about::record_refresh(result.is_ok());
            match result {
                Ok(rows) => self.rows = rows,
                Err(e) if self.rows.is_empty() => return Err(e),
                _ => (),
            }
        }
        Ok(json!({"store":self.listings(),"offline":self.offline}))
    }
    pub(super) fn install(&mut self, id: &str, import: bool) -> Result<()> {
        let mut files = Vec::new();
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
            files = paths;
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
            if matches!(plugin.kind, Kind::Component) && r.field("group") != "official" {
                return Err(INVALID.into());
            }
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
            let instruction = match &p.kind {
                Kind::Component => snapling::plugins::component::notice(p),
                Kind::Model(s) => s.as_str(),
                Kind::Window(LocalTool::Clips) => {
                    t("仅保存主动暂存的文字，不监听剪贴板，关闭工具即清空。")
                }
                Kind::Window(LocalTool::Shots) => {
                    t("仅列出所选目录中的 PNG 和 JPEG。点预览时在本机读取所选图片，不上传。")
                }
                Kind::Window(LocalTool::Find) => {
                    t("仅查看所选文件夹及子目录内的文件名和修改时间，不读取文件内容。")
                }
                _ => "",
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
        for (i, p) in plugins.iter().enumerate() {
            if let Some(spec) = component::Spec::for_plugin(p) {
                if import {
                    component::adjacent(p, &files[i], &self.path)?;
                } else {
                    let url = format!("https://github.com{}", spec.path());
                    let bytes = get(&url, component::LIMIT)?;
                    spec.authenticate(bytes)?.install(&self.path)?;
                }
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
