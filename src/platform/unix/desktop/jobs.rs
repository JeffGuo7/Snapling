//! Route a request through the installed manifest. A view never supplies a file path.
use super::*;
use snapling::{
    inventory::{self, Book},
    plugins::builtins,
};
use std::{
    process::Child,
    sync::{Arc, Mutex},
};

const BAD: &str = "请选择有效的本机文件。";
const LAN: &str = "无法开启共享，请检查网络连接。";
fn files(many: bool) -> Result<Vec<PathBuf>> {
    let paths = native::files("", many)?;
    if paths.is_empty() {
        return Err(CANCEL.into());
    }
    if paths.len() > 64
        || paths
            .iter()
            .any(|p| !p.is_absolute() || !p.symlink_metadata().is_ok_and(|m| m.is_file()))
    {
        return Err(BAD.into());
    }
    Ok(paths)
}
fn destination(name: &str) -> Result<PathBuf> {
    let path = native::files(name, false)?.pop().ok_or(CANCEL)?;
    if path.exists() {
        return Err("目标已存在或重名，请更换名称。".into());
    }
    Ok(path)
}
#[derive(Default)]
pub(super) struct Jobs {
    files: Vec<PathBuf>,
    clips: ops::shelf::Clips,
    folder: Option<PathBuf>,
    matches: ops::shelf::Matches,
    undo: Vec<ops::Plan>,
    books: [Option<Book>; 2],
    report: Option<inventory::Report>,
    transfer: Option<Transfer>,
}
impl Jobs {
    pub(super) fn execute(&mut self, plugin: &Plugin, v: &Value) -> Result<Value> {
        let text = prop(v, "text");
        let op = prop(v, "op");
        let output = match &plugin.kind {
            Kind::Model(instruction) => {
                let choice = Choice::read(&config()?).ok_or(SETUP)?;
                let msg = format!(
                    "{} · {} · {}\n{}\n{}",
                    plugin.display_name(),
                    choice.provider,
                    choice.model,
                    t("在线模型 · 每次确认"),
                    instruction
                );
                if !confirm(&msg, "发送")? {
                    return Err(CANCEL.into());
                }
                let secret = native::key(&choice.provider).ok_or(provider::KEY_ERROR)?;
                provider::plugin(&base()?, &choice, secret, instruction, text, || false)?
            }
            Kind::Inventory => return self.inventory(v),
            Kind::LanTransfer => {
                if self.transfer.is_none() {
                    self.transfer = Some(Transfer::open()?)
                }
                return self.transfer.as_mut().unwrap().handle(v);
            }
            Kind::Window(tool) => return self.local(*tool, v),
            Kind::Notes => {
                let path = config()?.with_file_name("note.txt");
                if op == "load" {
                    builtins::read_note(&path)?
                } else {
                    if text.is_empty() && !confirm(t("清空本地便笺？"), "清空")? {
                        return Err(CANCEL.into());
                    }
                    builtins::note(&path, text)?;
                    return Ok(json!({"notice":t("已保存")}));
                }
            }
            _ => plugin.transform(text)?,
        };
        Ok(json!({"text":output}))
    }
    fn local(&mut self, tool: LocalTool, v: &Value) -> Result<Value> {
        let text = prop(v, "text");
        let op = prop(v, "op");
        match tool {
            LocalTool::Clips => {
                match op {
                    "add" => self.clips.push(text)?,
                    "clear" => self.clips = Default::default(),
                    _ => return Err(INVALID.into()),
                }
                return Ok(json!({"items":self.clips.items()}));
            }
            LocalTool::Find | LocalTool::Shots => {
                match op {
                    "pick" => {
                        let folder = native::folder()?.ok_or(CANCEL)?;
                        ops::shelf::directory(&folder)?;
                        self.folder = Some(folder);
                    }
                    "search" => (),
                    "preview" if tool == LocalTool::Shots => {
                        let index = v["index"].as_u64().ok_or(BAD)? as usize;
                        let path = self.matches.paths.get(index).ok_or(BAD)?;
                        let image = ops::thumbnail(path)?;
                        let mut data = std::io::Cursor::new(Vec::new());
                        image
                            .write_to(&mut data, image::ImageFormat::Png)
                            .map_err(|_| BAD)?;
                        return Ok(json!({"png":STANDARD.encode(data.into_inner())}));
                    }
                    "reveal" => {
                        let index = v["index"].as_u64().ok_or(BAD)? as usize;
                        let path = self.matches.paths.get(index).ok_or(BAD)?;
                        let dir = path.parent().ok_or(BAD)?;
                        ops::shelf::directory(dir)?;
                        let mut cmd = if cfg!(target_os = "macos") {
                            let mut cmd = Command::new("/usr/bin/open");
                            cmd.arg("-R").arg(path);
                            cmd
                        } else {
                            let mut cmd = Command::new("/usr/bin/xdg-open");
                            cmd.arg(dir);
                            cmd
                        };
                        if !cmd
                            .stdin(Stdio::null())
                            .stdout(Stdio::null())
                            .status()
                            .is_ok_and(|s| s.success())
                        {
                            return Err(BAD.into());
                        }
                        return Ok(json!({}));
                    }
                    _ => return Err(INVALID.into()),
                }
                let dir = self.folder.as_ref().ok_or("请先选择文件夹")?;
                self.matches = ops::shelf::search(dir, text, tool == LocalTool::Shots)?;
                return Ok(
                    json!({"items":self.matches.paths,"partial":self.matches.partial,"folder":dir}),
                );
            }
            LocalTool::Qr if op == "decode" => {
                let path = files(false)?.pop().ok_or(BAD)?;
                return Ok(json!({"text":ops::decode_qr(&path)?}));
            }
            LocalTool::Qr => return Ok(json!({"png":STANDARD.encode(ops::png(&ops::qr(text)?)?)})),
            LocalTool::Diff => {
                let (s, a, b) = ops::diff(text, prop(v, "second"))?;
                return Ok(json!({"text":format!("+{a}   −{b}\n{s}")}));
            }
            _ => (),
        }
        if op == "pick" {
            self.files = files(true)?;
            self.undo.clear();
            return Ok(
                json!({"text":self.files.iter().filter_map(|p|p.file_name()?.to_str()).collect::<Vec<_>>().join("\n")}),
            );
        }
        if self.files.is_empty() {
            return Err(BAD.into());
        }
        match tool {
            LocalTool::Pdf => {
                let dest = destination("Snapling.pdf")?;
                if dest
                    .extension()
                    .is_none_or(|x| !x.eq_ignore_ascii_case("pdf"))
                {
                    return Err(BAD.into());
                }
                ops::pdf(&self.files, text, &dest)?;
            }
            LocalTool::Images => {
                let max = text
                    .parse::<u32>()
                    .ok()
                    .filter(|n| *n <= 32000)
                    .ok_or(BAD)?;
                let mut results = vec![];
                for path in &self.files {
                    let result = ops::image_file(path, max, v["jpeg"] == true);
                    results.push(match result {
                        Ok(p) => p.display().to_string(),
                        Err(e) => format!("{}  ·  {}", path.display(), t(e)),
                    })
                }
                return Ok(json!({"text":results.join("\n")}));
            }
            LocalTool::Rename if op == "undo" => {
                ops::execute(&self.undo)?;
                self.undo.clear();
                return Ok(json!({"notice":t("处理完成"),"undo":false}));
            }
            LocalTool::Rename => {
                let plan = ops::plan(&self.files, text)?;
                let preview = plan
                    .iter()
                    .map(|p| {
                        format!(
                            "{} → {}",
                            p.from.file_name().unwrap_or_default().to_string_lossy(),
                            p.to.file_name().unwrap_or_default().to_string_lossy()
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                native::show(&preview)?;
                if !confirm(t("确认重命名所选文件？"), "确定")? {
                    return Err(CANCEL.into());
                }
                self.undo = ops::execute(&plan)?;
                return Ok(json!({"text":preview,"undo":true}));
            }
            _ => return Err(INVALID.into()),
        }
        Ok(json!({"notice":t("处理完成")}))
    }
    fn inventory(&mut self, v: &Value) -> Result<Value> {
        let op = prop(v, "op");
        let side = usize::from(v["side"] == 1);
        if matches!(op, "load" | "sheet" | "paste") {
            if op != "sheet" {
                self.books[side] = Some(if op == "load" {
                    inventory::file(&files(false)?[0])?
                } else {
                    inventory::text(prop(v, "text"))?
                });
            }
            self.report = None;
            let b = self.books[side].as_mut().ok_or(BAD)?;
            if op == "sheet" {
                let i = v["index"].as_u64().ok_or(BAD)? as usize;
                if i >= b.sheets.len() {
                    return Err(BAD.into());
                }
                b.select(i);
            }
            let cols: Vec<_> = (0..b.sheet().width).map(|i| b.column(i)).collect();
            return Ok(
                json!({"sheets":b.sheets.iter().map(|s|&s.name).collect::<Vec<_>>(),"active":b.active,"cols":cols,"sku":b.map.sku,"qty":b.map.qty,"header":b.map.header,"count":b.sheet().count()}),
            );
        }
        if op == "compare" {
            self.report = None;
            for (i, book) in self.books.iter_mut().enumerate() {
                let b = book.as_mut().ok_or(BAD)?;
                let m = &v["maps"][i];
                b.map.sku = m["sku"].as_u64().map(|n| n as usize);
                b.map.qty = m["qty"].as_u64().map(|n| n as usize);
                b.map.header = m["header"].as_u64().map(|n| n as usize);
                if b.map.header.is_some_and(|n| n >= b.sheet().count()) || !b.ready() {
                    return Err(BAD.into());
                }
            }
            self.report = Some(inventory::compare(
                self.books[0].as_ref().unwrap(),
                self.books[1].as_ref().unwrap(),
            )?);
        }
        let report = self.report.as_ref().ok_or(BAD)?;
        let selected = report.select(None, prop(v, "query"));
        if op == "export" {
            let dest = destination("Snapling.xlsx")?;
            if dest
                .extension()
                .is_none_or(|x| !x.eq_ignore_ascii_case("xlsx"))
            {
                return Err(BAD.into());
            }
            ops::save(&dest, &inventory::export(report, &selected)?)?;
            return Ok(json!({"notice":t("已保存")}));
        }
        if op == "copy" {
            native::copy(inventory::copy(report, &selected)?.as_bytes(), false)?;
            return Ok(json!({"notice":t("已复制")}));
        }
        const PAGE: usize = 80;
        let start = (v["page"].as_u64().unwrap_or_default() as usize).saturating_mul(PAGE);
        let rows: Vec<_> = selected
            .iter()
            .skip(start)
            .take(PAGE)
            .map(|&i| {
                let item = &report.items[i];
                json!([
                    item.sku,
                    item.value(0),
                    item.value(1),
                    item.delta,
                    item.reason(),
                    item.rows(0),
                    item.rows(1)
                ])
            })
            .collect();
        Ok(json!({"rows":rows,"pages":selected.len().div_ceil(PAGE),"count":selected.len()}))
    }
}

#[derive(Default)]
struct Snapshot {
    state: Value,
    notice: String,
}
struct Transfer {
    child: Child,
    latest: Arc<Mutex<Snapshot>>,
}
impl Transfer {
    fn open() -> Result<Self> {
        let dir = base()?.join("kernel");
        let mut child = Command::new(dir.join("node"))
            .arg("--no-addons")
            .arg(dir.join("lan.cjs"))
            .env_remove("NODE_OPTIONS")
            .env_remove("NODE_PATH")
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|_| LAN)?;
        let latest = Arc::new(Mutex::new(Snapshot::default()));
        let shared = latest.clone();
        let pipe = child.stdout.take().unwrap();
        std::thread::spawn(move || {
            for line in BufReader::new(pipe).lines().map_while(|r| r.ok()) {
                let Ok(msg) = serde_json::from_str::<Value>(&line) else {
                    continue;
                };
                let mut last = shared.lock().unwrap();
                match prop(&msg, "type") {
                    "state" => last.state = msg,
                    "done" | "error" => last.notice = t(prop(&msg, "message")).into(),
                    "progress" => {
                        last.notice = format!("{}  {}%", prop(&msg, "name"), msg["percent"])
                    }
                    _ => (),
                }
            }
        });
        Ok(Self { child, latest })
    }
    fn handle(&mut self, v: &Value) -> Result<Value> {
        if self.child.try_wait().map_err(|_| LAN)?.is_some() {
            return Err(LAN.into());
        }
        let op = prop(v, "op");
        let mut req = json!({"op":op,"id":v["file"],"ip":v["ip"]});
        match op {
            "start" => {
                if !confirm(
                    t("同一网络中获得链接的人可收发文件，30 分钟后自动关闭。"),
                    "开始共享",
                )? {
                    return Err(CANCEL.into());
                }
            }
            "send" => req["path"] = json!(files(false)?[0]),
            "save" => {
                let name = self.latest.lock().unwrap().state["files"]
                    .as_array()
                    .and_then(|files| files.iter().find(|f| f["id"] == v["file"]))
                    .and_then(|f| f["name"].as_str())
                    .filter(|s| !s.contains(['/', '\\']) && !matches!(*s, "." | ".."))
                    .ok_or(BAD)?
                    .to_owned();
                req["path"] = json!(destination(&name)?);
            }
            "remove" | "stop" | "cancel" | "poll" => (),
            _ => return Err(INVALID.into()),
        }
        if op != "poll" {
            writeln!(self.child.stdin.as_mut().ok_or(LAN)?, "{req}").map_err(|_| LAN)?;
        }
        let mut last = self.latest.lock().unwrap();
        Ok(json!({"lan":last.state,"notice":std::mem::take(&mut last.notice)}))
    }
}
impl Drop for Transfer {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
    }
}
