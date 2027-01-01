//! The view is disposable. Only this host can read credentials, pick paths or run capabilities.
mod jobs;
mod market;
mod picture;
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use snapling::{
    ops,
    plugins::{
        Catalog, Change, Kind, LocalTool, Plugin,
        library::{self, Listing, Status},
    },
    tools::{Icon, Search, home},
};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    process::Stdio,
};

const INVALID: &str = "插件校验失败，未更改已安装的插件";
const CANCEL: &str = "已取消";
fn confirm(message: &str, button: &str) -> Result<bool> {
    native::confirm(message, t(button))
}
fn prop<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn icons() -> Value {
    let images: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/desktop-icons.rs"));
    let mut map = json!({});
    for &(key, data) in images {
        map[key] = json!(format!("data:image/png;base64,{}", STANDARD.encode(data)));
    }
    for (key, data) in [
        ("brand", include_str!("../../../assets/swift.svg")),
        ("translate", include_str!("../../../assets/translate.svg")),
        ("capture", include_str!("../../../assets/capture.svg")),
    ] {
        map[key] = json!(format!(
            "data:image/svg+xml;base64,{}",
            STANDARD.encode(data)
        ));
    }
    map
}
fn icon(i: Icon) -> String {
    match i {
        Icon::Plugin(id) => id.to_string(),
        Icon::Capture => "capture".into(),
        _ => "translate".into(),
    }
}
fn mode(kind: &Kind) -> &'static str {
    match kind {
        Kind::Notes => "notes",
        Kind::Picker => "picker",
        Kind::Extract => "extract",
        Kind::Model(_) => "model",
        Kind::Component => "component",
        Kind::Actions(_) => "actions",
        Kind::Inventory => "inventory",
        Kind::LanTransfer => "lan",
        Kind::Window(k) => match k {
            LocalTool::Pdf => "pdf",
            LocalTool::Images => "images",
            LocalTool::Rename => "rename",
            LocalTool::Diff => "diff",
            LocalTool::Qr => "qr",
            LocalTool::Find => "find",
            LocalTool::Shots => "shots",
            LocalTool::Clips => "clips",
        },
        _ => "text",
    }
}
struct Host {
    path: PathBuf,
    catalog: Catalog,
    rows: Vec<Listing>,
    offline: bool,
    refresh: market::Refresh,
    picture: Option<Vec<u8>>,
    jobs: jobs::Jobs,
    inline: Option<crate::assistant::Session>,
    layout: (bool, Vec<String>),
}
impl Host {
    fn new() -> Result<Self> {
        let path = config()?.with_file_name("plugins.json");
        let catalog = Catalog::load(&path)?;
        Ok(Self {
            layout: home::load(&path.with_file_name("menu.json")),
            path,
            catalog,
            rows: vec![],
            offline: false,
            refresh: Default::default(),
            picture: None,
            jobs: Default::default(),
            inline: None,
        })
    }
    fn listings(&self) -> Vec<Value> {
        self.rows.iter().map(|r|json!({
            "id":r.id(),"name":r.localized("name"),"summary":r.localized("description"),
            "version":r.field("version"),"author":r.field("author"),"permission":r.field("license"),
            "scope":r.scope(),"icon":icon(r.icon),"status":match r.status(&self.catalog) {
                Status::Open=>"打开",Status::Install=>"安装",Status::Update=>"更新",Status::Incompatible=>"需升级轻划"
            }
        })).collect()
    }
    fn state(&self) -> Value {
        let mut items = vec![];
        for tool in tools::TOOLS {
            items.push(json!({"id":tool.id,"name":t(tool.name),"summary":t(tool.description),"mode":tool.id,"icon":icon(tool.icon),"system":true}));
        }
        for p in &self.catalog.entries {
            let mut item = json!({"id":p.id,"name":p.display_name(),"summary":p.summary(),"mode":mode(&p.kind),"icon":icon(p.icon),"permission":p.permission(),"version":p.version,"pinned":p.pinned,"system":p.system()});
            if let Kind::Actions(ops) = &p.kind {
                item["actions"] = Value::Array(
                    ops.iter()
                        .map(|op| json!({"id":op.id,"title":op.title(),"summary":op.summary(),"text":op.takes_text()}))
                        .collect(),
                );
            }
            items.push(item);
        }
        let store = self.listings();
        let (list, order) = &self.layout;
        let dict: serde_json::Map<_, _> = include_str!("unix-labels.txt")
            .lines()
            .map(|s| (s.to_owned(), json!(t(s))))
            .collect();
        let choice = Choice::read(&self.path.with_file_name("provider.json"));
        json!({"state":{"items":items,"assistant":crate::assistant::enabled(),"list":list,"order":order,"store":store,"offline":self.offline,"lang":snapling::locale::ui().tag(),"font":snapling::locale::prefs().font,"dict":dict,"service":service::active(),"startup":service::enabled(),"version":env!("CARGO_PKG_VERSION"),"model":choice.map(|c|format!("{}  ·  {}",c.provider,c.model))}})
    }
    fn search(&self, q: &str, page: &str) -> Value {
        if let Some(filter) = page.strip_prefix("store") {
            let tab = filter.parse().unwrap_or(0);
            let query = q.trim().to_lowercase();
            return json!({"ids":self.rows.iter().filter(|r|r.visible(tab,&self.catalog,&query)).map(Listing::id).collect::<Vec<_>>()});
        }
        let mut search = Search::default();
        self.catalog.search(&mut search, q, page == "plugins");
        if page == "home" && q.trim().is_empty() {
            home::arrange(&self.layout.1, &self.catalog, &mut search.results);
        }
        let ids: Vec<_> = search
            .results
            .iter()
            .map(|&a| home::id(&self.catalog, a))
            .filter(|id| !id.is_empty())
            .collect();
        let show = page == "home"
            && crate::assistant::enabled()
            && !q.trim().is_empty()
            && (ids.is_empty()
                || crate::assistant::shortcut(q)
                || matches!(search.current(),snapling::tools::Action::Plugin(i) if self.catalog.entries[i].direct_action(q)
                    || (crate::assistant::task(q) && !self.catalog.entries[i].exact_match(q))));
        json!({"ids":ids,"assistant":show,"manageAssistant":crate::assistant::management(q)})
    }
    fn dispatch(&mut self, v: &Value) -> Result<Value> {
        let action = prop(v, "action");
        let id = prop(v, "id");
        let text = prop(v, "text");
        match action {
            "search" => return Ok(self.search(text, prop(v, "page"))),
            "task" => {
                self.inline = None;
                let voice = v["voice"] == true;
                if !voice && (text.is_empty() || crate::assistant::management(text)) {
                    crate::assistant::open_with(text, Some(return_tool))?;
                    return Ok(json!({"opened":true}));
                }
                self.inline = Some(crate::assistant::Session::start(
                    if voice { "" } else { text },
                    voice,
                    || {},
                )?);
                return Ok(json!({"pending":true}));
            }
            "taskPoll" => {
                let session = self.inline.as_mut().ok_or(INVALID)?;
                let Some(reply) = session.poll() else {
                    return Ok(json!({"pending":true}));
                };
                if !reply["ticket"].is_u64() && !reply["type"].is_string() {
                    self.inline = None;
                }
                if let Some(id) = reply["handoff"].as_str()
                    && id != "capture"
                    && !self
                        .catalog
                        .find(id)
                        .is_some_and(|i| self.catalog.entries[i].host_window())
                {
                    return Err(INVALID.into());
                }
                return Ok(reply);
            }
            "taskFinish" => {
                if let Some(session) = self.inline.as_mut() {
                    session.finish_voice();
                }
                return Ok(json!({}));
            }
            "taskContinue" => {
                if !self
                    .inline
                    .as_mut()
                    .is_some_and(crate::assistant::Session::approve)
                {
                    return Err(INVALID.into());
                }
                return Ok(json!({"pending":true}));
            }
            "taskCancel" => {
                self.inline = None;
                return Ok(json!({}));
            }
            "assistant" => {
                crate::assistant::open_with(text, Some(return_tool))?;
                return Ok(json!({}));
            }
            "layout" => {
                let order: Vec<String> =
                    serde_json::from_value(v["order"].clone()).map_err(|_| INVALID)?;
                let layout = (v["list"] == true, order);
                let bytes = serde_json::to_vec(&layout).unwrap();
                if bytes.len() > 8192 {
                    return Err(INVALID.into());
                }
                fs::create_dir_all(self.path.parent().unwrap())
                    .and_then(|_| home::save(&self.path.with_file_name("menu.json"), &bytes))
                    .map_err(|_| "无法保存菜单布局")?;
                self.layout = layout;
            }
            "translate" => return Ok(json!({"text":translate(text.to_owned())?})),
            "capture" | "ocr" | "overlay" | "vision" | "saveImage" | "copyImage" => {
                return self.image(action, text);
            }
            "copy" => {
                native::copy(text.as_bytes(), false)?;
                return Ok(json!({"notice":t("已复制")}));
            }
            "diagnostics" => {
                let report = snapling::about::diagnostics(&base()?, &self.path);
                native::copy(report.as_bytes(), false)?;
                return Ok(json!({"notice":t("已复制")}));
            }
            "about" => about()?,
            "update" => return market::update(),
            "language" => {
                languages::menu()?;
                languages::init();
                self.catalog = Catalog::load(&self.path)?;
            }
            "models" => {
                let catalog = provider::ModelCatalog::load(&base()?);
                let path = config()?;
                let services: Vec<_> = provider::PROVIDERS
                    .iter()
                    .map(|p| {
                        let models = catalog.models(&p.id);
                        let current = Choice::preferred(&path, &p.id, &models);
                        json!({"name":t(&p.name),"id":p.id,"models":models,"current":current})
                    })
                    .collect();
                return Ok(
                    json!({"services":services,"provider":Choice::read(&path).map(|p|p.provider)}),
                );
            }
            "saveModel" | "testModel" | "clearModel" => {
                let p = provider::PROVIDERS
                    .iter()
                    .find(|p| p.id == id)
                    .ok_or(SETUP)?;
                if action == "clearModel" {
                    if !confirm(
                        &render(
                            "立即清除本机保存的 {} 密钥？\n\n该服务商下的所有模型都需要重新填写密钥。当前输入也会清空。取消设置无法撤销此操作。",
                            &[t(&p.name)],
                        ),
                        "清除密钥",
                    )? {
                        return Err(CANCEL.into());
                    }
                    native::clear_key(id)?;
                    return Ok(json!({"notice":t("处理完成")}));
                }
                let model = prop(v, "model");
                let dir = base()?;
                if !provider::models(&dir, id).iter().any(|name| name == model) {
                    return Err(SETUP.into());
                }
                if action == "testModel" {
                    if !confirm(
                        &render(
                            "仅本次向 {} 发送 Hello 和 API 密钥测试连接？服务商可能收费。",
                            &[t(&p.name)],
                        ),
                        "测试连接",
                    )? {
                        return Err(CANCEL.into());
                    }
                    let key = native::key(id).ok_or(provider::KEY_ERROR)?;
                    let choice = Choice {
                        provider: id.to_owned(),
                        model: model.to_owned(),
                        ocr: Default::default(),
                    };
                    let result = provider::translate(&dir, &choice, key, "Hello", false, || false)?;
                    return Ok(json!({"notice":format!("Hello → {result}")}));
                }
                if !native::store_key(id)? {
                    return Err(CANCEL.into());
                }
                configure(&[id.into(), model.into()])?;
            }
            "settings" => settings()?,
            "service" => service::toggle()?,
            "startup" => service::toggle_startup()?,
            "store" | "storePoll" => return self.refresh(action == "store"),
            "install" | "import" => self.install(id, action == "import")?,
            "export" => {
                let p = &self.catalog.entries[self.catalog.find(id).ok_or(INVALID)?];
                let bytes = p.manifest()?;
                let path = native::files(&format!("{}.snapling", p.id), false)?
                    .pop()
                    .ok_or(CANCEL)?;
                if path.extension().is_none_or(|x| x != "snapling") {
                    return Err(INVALID.into());
                }
                ops::save(&path, &bytes)?;
                return Ok(json!({"notice":t("已保存")}));
            }
            "pin" | "remove" => {
                let i = self.catalog.find(id).ok_or(INVALID)?;
                let change = if action == "pin" {
                    Change::Pin(i)
                } else {
                    if !confirm(&render("移除 {}？", &[id]), "移除")? {
                        return Err(CANCEL.into());
                    }
                    Change::Remove(i)
                };
                self.catalog.change(&self.path, change)?;
            }
            "reset" => {
                self.picture = None;
                self.jobs = Default::default();
                return Ok(json!({}));
            }
            "component" => {
                let p = &self.catalog.entries[self.catalog.find(id).ok_or(INVALID)?];
                snapling::plugins::component::launch(p, &self.path)?;
                return Ok(json!({}));
            }
            "job" => {
                let p = &self.catalog.entries[self.catalog.find(id).ok_or(INVALID)?];
                return self.jobs.execute(p, v);
            }
            _ => return Err(INVALID.into()),
        }
        Ok(self.state())
    }
}
const MAX_FRAME: u64 = 100_000_000;
fn return_tool(id: String) {
    let _ = launch_window("--home", Some(&id));
}
pub(super) fn launch(option: &str) -> Result<()> {
    launch_window(option, None)
}
fn launch_window(option: &str, tool: Option<&str>) -> Result<()> {
    let selection = if option == "--selection" {
        native::selection().unwrap_or_default()
    } else {
        String::new()
    };
    let mut host = Host::new()?;
    if let Some(id) = tool
        && id != "capture"
        && !host
            .catalog
            .find(id)
            .is_some_and(|i| host.catalog.entries[i].host_window())
    {
        return Err(INVALID.into());
    }
    let fallback = || match option {
        "--plugins" => plugins::menu(),
        "--capture" => prompt(true),
        "--selection" if !selection.trim().is_empty() => {
            native::show(&translate(selection.clone())?)
        }
        "--snip" => {
            if let Some(bytes) = native::capture()? {
                native::copy(&bytes, true)?
            }
            Ok(())
        }
        _ => menu(),
    };
    let Ok(mut child) = native::view()?
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
    else {
        return fallback();
    };
    let mut out = child.stdin.take().unwrap();
    let mut input = BufReader::new(child.stdout.take().unwrap());
    let html = include_str!("desktop.html").replace("/*APP*/", include_str!("desktop.js"));
    // Bound both the initial write and the read. A broken WebKit process can
    // stop consuming stdin before even the first HTML frame fits in its pipe.
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let _ = std::thread::Builder::new()
        .name("view-ready".into())
        .spawn(move || {
            let mut first = String::new();
            if writeln!(out, "{}", json!([html])).is_err()
                || (&mut input).take(4096).read_line(&mut first).is_err()
                || !first.ends_with('\n')
            {
                return;
            }
            if let Ok(req) = serde_json::from_str::<Value>(&first)
                && req["action"] == "ready"
                && req["seq"].is_u64()
            {
                let _ = tx.send((input, out, req["seq"].clone()));
            }
        });
    let Ok((mut input, mut out, seq)) = rx.recv_timeout(std::time::Duration::from_secs(20)) else {
        // A clean close during startup is a user cancellation.
        if child.try_wait().ok().flatten().is_some_and(|s| s.success()) {
            return Ok(());
        }
        let _ = child.kill();
        let _ = child.wait();
        return fallback();
    };
    let mut reply = host.state();
    reply["icons"] = icons();
    reply["option"] = json!(option);
    reply["selection"] = json!(selection);
    reply["handoff"] = json!(tool);
    reply["seq"] = seq;
    while writeln!(out, "{reply}").is_ok() {
        let mut line = String::new();
        if (&mut input).take(MAX_FRAME).read_line(&mut line).is_err() || !line.ends_with('\n') {
            break;
        }
        let Ok(req) = serde_json::from_str::<Value>(&line) else {
            break;
        };
        reply = host
            .dispatch(&req)
            .unwrap_or_else(|e| json!({"error":t(&e),"cancel":e==CANCEL}));
        reply["seq"] = req["seq"].clone();
    }
    // Release an active microphone/approval even if the UI takes time to exit.
    host.inline = None;
    drop(out);
    let _ = child.wait();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_icons_and_ui_translations_are_present() {
        let map = icons();
        for provider in provider::PROVIDERS.iter() {
            assert!(
                map[&provider.id]
                    .as_str()
                    .is_some_and(|s| s.starts_with("data:image/png;"))
            );
        }
        for id in 101..=127 {
            assert!(map[id.to_string()].is_string());
        }
        for key in include_str!("unix-labels.txt").lines() {
            assert!(
                include_str!("desktop.js").contains(key) || matches!(key, "安装" | "更新"),
                "unused translation key {key}"
            );
            assert!(
                include_str!("../../../locales/ui.tsv")
                    .lines()
                    .any(|line| line.split('\t').next() == Some(key))
            );
        }
    }
    #[test]
    fn local_actions_and_catalog_search_are_offline() {
        let mut host = Host {
            layout: Default::default(),
            path: std::env::temp_dir()
                .join(format!("snapling-menu-test-{}", std::process::id()))
                .join("plugins.json"),
            catalog: Catalog::default(),
            rows: vec![],
            offline: false,
            refresh: Default::default(),
            picture: None,
            jobs: Default::default(),
            inline: None,
        };
        let ids = host.search("", "home");
        assert_eq!(
            ids["ids"],
            json!(["translate", "capture", "tools", "library"])
        );
        assert_eq!(host.search("calc", "home")["ids"][0], "system.calculator");
        let r = host
            .dispatch(&json!({"action":"job","id":"system.calculator","text":"(4+5)*2"}))
            .unwrap();
        assert_eq!(r["text"], "18");
        assert!(
            host.dispatch(&json!({"action":"job","id":"uninstalled.demo","op":"send"}))
                .is_err()
        );
        assert!(
            host.dispatch(&json!({"action":"saveModel","id":"invalid","model":"fake"}))
                .is_err()
        );
        assert!(
            host.dispatch(&json!({"action":"saveImage","text":"b29wcw=="}))
                .is_err()
        );
        assert!(!host.path.exists());
    }
}
