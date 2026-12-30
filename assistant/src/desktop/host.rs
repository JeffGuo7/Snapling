use super::{mcp_client::Endpoint, pi::Selected};
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use serde_json::{Value, json};
use snapling_assistant::{
    Result,
    action::{Plan, Step},
    book::{Book, EncodedTable, Input, read_file, save_new},
    intent::LANGUAGES,
    planner,
    registry::Contribution,
    session::Session,
};
use std::path::{Path, PathBuf};

enum Planner {
    Pi(Selected),
    Mcp(Endpoint),
}

pub enum Job {
    Input(Value),
    Resume(Value),
    File(PathBuf),
}
#[derive(Default)]
pub struct Host {
    pub session: Session,
    pub initial: Option<PathBuf>,
    extra_inputs: bool,
    pub demo: bool,
    pub draft: String,
    connection: Option<Selected>,
    share: Option<(Planner, String, u64)>,
    pub output: Option<PathBuf>,
    pending: Option<Contribution>,
    examples: Vec<Contribution>,
    encoded: Option<EncodedTable>,
    choices: Vec<super::sources::Choice>,
    #[cfg(windows)]
    excel: Vec<super::excel::Candidate>,
}
pub const TITLE: [&str; 4] = [
    "轻划助手",
    "Snapling Assistant",
    "Snapling アシスタント",
    "Snapling 도우미",
];
pub const PLUGIN_TITLE: [&str; 4] = [
    "轻划 · 表格助手",
    "Snapling · Sheets",
    "Snapling · 表計算",
    "Snapling · 표 도우미",
];
pub const DISCARD: [&str; 4] = [
    "有未保存的表格改动。要放弃草稿吗？",
    "Discard unsaved spreadsheet changes?",
    "未保存の表の変更を破棄しますか？",
    "저장하지 않은 표 변경 사항을 버릴까요?",
];
pub fn confirm(lang: usize, message: &str) -> bool {
    MessageDialog::new()
        .set_title(TITLE[lang])
        .set_level(MessageLevel::Warning)
        .set_description(message)
        .set_buttons(MessageButtons::OkCancel)
        .show()
        == MessageDialogResult::Ok
}
fn text<'a>(input: &'a Value, field: &str) -> Result<&'a str> {
    input[field].as_str().ok_or("invalid")
}
fn number(input: &Value, field: &str) -> Result<usize> {
    input[field]
        .as_u64()
        .and_then(|n| n.try_into().ok())
        .ok_or("invalid")
}
impl Host {
    pub fn new() -> Self {
        let mut result = Self::default();
        let mut args = std::env::args_os().skip(1);
        while let Some(arg) = args.next() {
            if arg == "--demo" {
                result.demo = true;
            } else if arg == "--lang" {
                if let Some(l) = args.next()
                    && let Some(i) = LANGUAGES.iter().position(|s| l == *s)
                {
                    result.session.language = i
                }
            } else if arg == "--draft-stdin" {
                use std::io::Read;
                let mut value = String::new();
                if std::io::stdin()
                    .take(2049)
                    .read_to_string(&mut value)
                    .is_ok()
                    && value.len() <= 2048
                {
                    result.draft = value
                }
            } else if !arg.to_string_lossy().starts_with('-') {
                result.extra_inputs |= result.initial.replace(PathBuf::from(arg)).is_some()
            }
        }
        result
    }
    fn may_close(&self) -> Result<()> {
        let l = self.session.language;
        if !self.session.unsaved() || confirm(l, DISCARD[l]) {
            Ok(())
        } else {
            Err("cancelled")
        }
    }
    fn load(&mut self, b: Book, stop: &impl Fn() -> bool) -> Result<()> {
        if stop() {
            return Err("cancelled");
        }
        self.may_close()?;
        self.session.load(b);
        self.output = None;
        self.share = None;
        self.pending = None;
        Ok(())
    }
    fn pick(&self, extension: bool) -> Result<PathBuf> {
        let l = self.session.language;
        let chooser = FileDialog::new();
        let selected = if extension {
            chooser.add_filter("Snapling", &["snapling-action", "md"])
        } else {
            chooser.add_filter(
                ["表格", "Spreadsheets", "表計算ファイル", "스프레드시트"][l],
                &["xlsx", "csv", "tsv"],
            )
        };
        selected.pick_file().ok_or("cancelled")
    }
    fn file(&mut self, path: &Path, stop: &impl Fn() -> bool) -> Result<Value> {
        self.encoded = None;
        self.choices.clear();
        self.pending = None;
        self.share = None;
        let extension = path.extension().unwrap_or_default();
        if extension.eq_ignore_ascii_case("snapling-action")
            || path
                .file_name()
                .is_some_and(|s| s.eq_ignore_ascii_case("SKILL.md"))
        {
            let bytes = read_file(path, 32768)?;
            let item =
                Contribution::decode(std::str::from_utf8(&bytes).map_err(|_| "pluginFormat")?)?;
            let summary = item.summary(self.session.language);
            self.pending = Some(item);
            return Ok(json!({"review":summary}));
        }
        match Book::begin(path)? {
            Input::Ready(book) => self.load(book, stop)?,
            Input::Choose(file) => {
                let choices = file.choices()?;
                self.encoded = Some(file);
                return Ok(json!({"encodings":choices}));
            }
        }
        Ok(json!({"loaded":true}))
    }
    fn copy(&mut self, linked: bool, stop: &impl Fn() -> bool) -> Result<Value> {
        if self.session.proposal_pending() {
            return Err("proposalHint");
        }
        let l = self.session.language;
        let b = self.session.document()?;
        let stem = b
            .path
            .as_ref()
            .and_then(|p| p.file_stem())
            .and_then(|n| n.to_str())
            .unwrap_or(["轻划表格", "Snapling sheet", "Snapling 表", "Snapling 표"][l]);
        let suffix = if linked {
            if b.formula_columns() == 0 {
                return Err("formulaInput");
            }
            ["含公式", "with formulas", "数式付き", "수식 포함"][l]
        } else {
            ["已处理", "edited", "編集済み", "수정본"][l]
        };
        let mut dlg = FileDialog::new()
            .set_file_name(format!("{stem}-{suffix}.xlsx"))
            .add_filter("Excel", &["xlsx"]);
        if let Some(path) = b.path.as_ref().and_then(|p| p.parent()) {
            dlg = dlg.set_directory(path)
        }
        let mut dest = dlg.save_file().ok_or("cancelled")?;
        if dest.extension().is_none() {
            dest.set_extension("xlsx");
        }
        if stop() {
            return Err("cancelled");
        }
        let bytes = if linked {
            b.export_linked()?
        } else {
            b.export()?
        };
        if stop() {
            return Err("cancelled");
        }
        save_new(&dest, &bytes)?;
        self.session.copied();
        let label = dest
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        self.output = Some(dest);
        Ok(json!({"saved":label}))
    }
    fn replace(&mut self, stop: &impl Fn() -> bool) -> Result<Value> {
        let l = self.session.language;
        let b = self.session.document()?;
        if !b.can_replace() || b.changed() == 0 {
            return Err("unchanged");
        }
        b.check_source()?;
        let path = b.path.clone().ok_or("format")?;
        let question = [
            "写回原表？轻划会先在同一文件夹保留备份。写回后撤销记录将清空。",
            "Replace the original? A backup will be kept in the same folder. This clears undo history.",
            "元の表に書き戻しますか？ 同じフォルダにバックアップを作成し、元に戻す履歴を消去します。",
            "원본에 반영할까요? 같은 폴더에 백업을 만든 후 실행 취소 기록이 지워집니다.",
        ][l];
        if !confirm(l, &format!("{question}\n\n{}", path.display())) || stop() {
            return Err("cancelled");
        }
        let index = b.index;
        let bak = b.replace_with_backup()?;
        let mut fresh = Book::open(&path)?;
        fresh.index = index.min(fresh.sheets.len() - 1);
        self.session.load(fresh);
        self.output = Some(path);
        Ok(json!({"backup":bak.file_name().unwrap_or_default().to_string_lossy()}))
    }
    fn online(&mut self, revision: u64, stop: &impl Fn() -> bool) -> Result<Value> {
        let (selected, body, version) = self.share.take().ok_or("stale")?;
        if version != revision {
            return Err("stale");
        }
        let payload = serde_json::from_str::<Value>(&body).map_err(|_| "invalid")?;
        let instruction = text(&payload, "instruction")?;
        let mut result = match selected {
            Planner::Pi(selected) => {
                let raw = selected.complete(planner::contract(&body), &body, stop)?;
                planner::respond(&mut self.session, revision, instruction, &raw, stop)?
            }
            Planner::Mcp(endpoint) => {
                let raw = endpoint.plan(&body, stop)?;
                let plan = planner::decode(&raw, &self.session)?;
                self.session.try_intent(revision, instruction, plan, stop)?
            }
        };
        result["online"] = json!(true);
        Ok(result)
    }
    fn input(&mut self, input: &Value, stop: &impl Fn() -> bool) -> Result<Value> {
        let kind = text(input, "kind")?;
        if kind == "init" {
            self.connection = Selected::active();
            let draft = std::mem::take(&mut self.draft);
            if self.extra_inputs || (self.demo && self.initial.is_some()) {
                self.initial = None;
                return Ok(json!({"warning":"oneFile","initial":draft}));
            }
            if let Some(path) = self.initial.take() {
                // Even an unreadable startup item leaves the window, speech
                // status and file picker usable. Never discard a typed draft.
                let mut info = match self.file(&path, stop) {
                    Ok(value) => value,
                    Err(code) => json!({"warning":code}),
                };
                info["initial"] = json!(draft);
                return Ok(info);
            }
            if self.demo {
                self.demo = false;
                self.load(Book::sample(self.session.language)?, stop)?;
                return Ok(json!({"demo":true,"loaded":true,"initial":draft}));
            }
            return Ok(json!({"initial":draft}));
        }
        let rev = input["revision"].as_u64().ok_or("stale")?;
        self.session.check(rev)?;
        if !matches!(kind, "lookupPage" | "confirmLookup") {
            self.session.clear_lookup();
        }
        #[cfg(windows)]
        if kind != "excelRead" {
            self.excel.clear();
        }
        if kind != "desktopRead" {
            self.choices.clear()
        }
        if kind != "chooseEncoding" {
            self.encoded = None
        }
        if kind != "confirmPlan" {
            self.share = None
        }
        if kind != "chooseExample" {
            self.examples.clear();
        }
        if kind != "acceptPlugin" {
            self.pending = None
        }
        if matches!(kind, "local" | "share") {
            use snapling_assistant::conversation::{Shortcut, shortcut};
            let command = text(input, "command")?;
            if kind == "share"
                && let Some(result) = self.session.lookup_command(rev, command, stop)
            {
                return result;
            }
            if let Some(control) = shortcut(command) {
                if matches!(control, Shortcut::Copy | Shortcut::FormulaCopy) {
                    let mut result = self.copy(control == Shortcut::FormulaCopy, stop)?;
                    result["clearCommand"] = json!(true);
                    return Ok(result);
                }
                if kind == "share" {
                    return self.session.turn(rev, command, None, stop);
                }
            }
        }
        if kind == "replace" && self.session.proposal_pending() {
            return Err("proposalHint");
        }
        match kind {
            "dismiss" => return Ok(json!({"dismissed":true})),
            "lookupDemo" => {
                let (book, prompt) = Book::lookup_example(self.session.language)?;
                self.load(book, stop)?;
                return Ok(json!({"loaded":true,"practice":prompt}));
            }
            "demo" => {
                self.load(Book::sample(self.session.language)?, stop)?;
                return Ok(json!({"demo":true,"loaded":true}));
            }
            #[cfg(windows)]
            "excelWindows" => {
                self.excel = super::excel::candidates();
                if self.excel.is_empty() {
                    return Err("excelNone");
                }
                return Ok(
                    json!({"windows":self.excel.iter().map(|c|&c.title).collect::<Vec<_>>()}),
                );
            }
            #[cfg(windows)]
            "excelRead" => {
                let picked = std::mem::take(&mut self.excel);
                let window = picked.get(number(input, "index")?).ok_or("stale")?;
                let identity = window.identity(stop)?;
                if stop() {
                    return Err("cancelled");
                }
                let mut book = Book::open(&identity.path)?;
                let selected = book
                    .sheets
                    .iter()
                    .position(|s| s.name == identity.sheet)
                    .ok_or("unknownSheet")?;
                book.index = selected;
                book.restrict_to_copy();
                self.load(book, stop)?;
                if let Some((r, c)) = identity.cursor {
                    self.session.cursor(r, c);
                }
                return Ok(json!({"loaded":true,"fromExcel":true}));
            }
            "desktopFiles" => {
                let command = text(input, "command")?;
                let task = super::sources::unbound_task(command);
                self.choices = match super::sources::desktop(command, stop) {
                    Err("noDesktopFiles") if !task.is_empty() => vec![],
                    result => result?,
                };
                return Ok(
                    json!({"desktop":self.choices.iter().map(|choice|choice.summary()).collect::<Vec<_>>(), "desktopTask": task}),
                );
            }
            "desktopRead" => {
                let index = number(input, "index")?;
                let picked = std::mem::take(&mut self.choices);
                let path = picked.into_iter().nth(index).ok_or("stale")?.into_path()?;
                return self.file(&path, stop);
            }
            "open" | "plugin" => {
                let path = self.pick(kind == "plugin")?;
                return self.file(&path, stop);
            }
            "chooseEncoding" => {
                let file = self.encoded.take().ok_or("stale")?;
                self.load(file.choose(number(input, "index")?)?, stop)?;
                return Ok(json!({"loaded":true}));
            }
            "paste" => {
                self.load(Book::text(text(input, "table")?)?, stop)?;
                return Ok(json!({"loaded":true}));
            }
            "close" => {
                self.may_close()?;
                self.session.close();
                self.output = None
            }
            "language" => {
                let lang = number(input, "lang")?;
                if lang >= LANGUAGES.len() {
                    return Err("invalid");
                }
                self.session.language = lang;
                self.session.advance();
            }
            "sheet" => self.session.select(number(input, "index")?)?,
            "headerChoices" => {
                let grid = self.session.document()?.grid();
                if grid.dirty() {
                    return Err("dirty");
                }
                return Ok(json!({"headers":grid.header_choices()}));
            }
            "header" => self
                .session
                .header(u32::try_from(number(input, "row")?).map_err(|_| "row")?)?,
            "lookupSources" => return self.session.lookup_sources(stop),
            "lookupPage" => {
                return self.session.lookup_page(
                    rev,
                    input["skipped"].as_bool().ok_or("invalid")?,
                    number(input, "start")?,
                );
            }
            "confirmLookup" => return self.session.confirm_lookup(rev, stop),
            "review" => {
                let grid = self.session.document()?.grid();
                return Ok(json!({"diff":grid.review(number(input,"start")?)}));
            }
            "page" => {
                self.session.page = number(input, "start")?.min(100_000);
                self.session.changes_only = input["changes"].as_bool().unwrap_or(false);
            }
            "undo" | "redo" => self.session.history(kind == "undo")?,
            "answer" => return self.session.answer(rev, text(input, "command")?, stop),
            "cancelQuestion" => return self.session.cancel_question(rev),
            "applyProposal" => return self.session.apply_proposal(rev, stop),
            "closeAnswer" => return self.session.dismiss_insight(rev),
            "auditAction" => {
                return self.session.repair(
                    rev,
                    input["tidy"].as_bool().ok_or("invalid")?,
                    input["fill"].as_str(),
                    stop,
                );
            }
            "local" => {
                return self.session.turn(
                    rev,
                    text(input, "command")?,
                    input["focus"].as_str(),
                    stop,
                );
            }
            "step" | "pluginStep" => {
                let plan = match kind {
                    "pluginStep" => self.session.registry.get(text(input, "id")?)?.plans
                        [self.session.language]
                        .clone(),
                    _ => {
                        let v = &input["step"];
                        if v.to_string().len() > 8192 {
                            return Err("invalid");
                        }
                        let step: Step =
                            serde_json::from_value(v.clone()).map_err(|_| "invalid")?;
                        Plan::single(step)
                    }
                };
                let instruction =
                    if let [Step::Calculate { column, expression }] = plan.steps.as_slice() {
                        format!("{column} = {expression}")
                    } else if kind == "pluginStep" {
                        text(input, "id")?.to_string()
                    } else {
                        String::new()
                    };
                return self.session.try_intent(rev, &instruction, plan, stop);
            }
            "examples" if self.session.document()?.is_sample() => {
                self.examples = super::examples::browse(self.session.language);
                let list = self
                    .examples
                    .iter()
                    .map(|p| p.summary(self.session.language))
                    .collect::<Vec<_>>();
                // An example is inert until the user reviews and accepts one item.
                return Ok(json!({"examples":list}));
            }
            "chooseExample" if self.session.document()?.is_sample() => {
                let index = number(input, "index")?;
                let item = std::mem::take(&mut self.examples)
                    .into_iter()
                    .nth(index)
                    .ok_or("stale")?;
                let summary = item.summary(self.session.language);
                self.pending = Some(item);
                return Ok(json!({"review":summary}));
            }
            "acceptPlugin" => {
                self.session
                    .registry
                    .add(self.pending.take().ok_or("stale")?)?;
                self.session.advance();
            }
            "removePlugin" => self.session.remove(text(input, "id")?)?,
            "share" => {
                let instruction = text(input, "command")?;
                if input.get("port").is_none()
                    && let Some(response) =
                        self.session
                            .question_or_task(instruction, input["focus"].as_str(), stop)
                {
                    return response;
                }
                let body = planner::payload(&self.session, text(input, "command")?)?;
                let (route, name) = if let Some(port) = input.get("port") {
                    let ep = Endpoint::from_port(port.as_u64().ok_or("mcpPort")?)?;
                    (Planner::Mcp(ep), ep.url())
                } else {
                    self.connection = Selected::active();
                    let selected = self.connection.clone().ok_or("noModel")?;
                    let name = selected.name();
                    (Planner::Pi(selected), name)
                };
                self.share = Some((route, body.clone(), rev));
                return Ok(
                    json!({"share":name,"mcp":input.get("port").is_some(),"payload":serde_json::from_str::<Value>(&body).map_err(|_|"invalid")?}),
                );
            }
            "confirmPlan" => return self.online(rev, stop),
            "copy" => return self.copy(false, stop),
            "copyLinked" => return self.copy(true, stop),
            "replace" => return self.replace(stop),
            "showFile" => return self.reveal(),
            _ => return Err("invalid"),
        }
        Ok(Value::Null)
    }
    fn reveal(&self) -> Result<Value> {
        let path = self.output.as_ref().filter(|p| p.is_file()).ok_or("read")?;
        let parent = path.parent().ok_or("read")?;
        #[cfg(windows)]
        let binary =
            PathBuf::from(std::env::var_os("SystemRoot").ok_or("read")?).join("explorer.exe");
        #[cfg(target_os = "macos")]
        let binary = "/usr/bin/open";
        #[cfg(target_os = "linux")]
        let binary = "/usr/bin/xdg-open";
        std::process::Command::new(binary)
            .arg(parent)
            .spawn()
            .map_err(|_| "read")?;
        Ok(Value::Null)
    }
    pub fn dispatch(&mut self, job: Job, stop: impl Fn() -> bool) -> Value {
        self.session.location = None;
        let result = match job {
            Job::Input(v) => self.input(&v, &stop),
            Job::File(p) => self.file(&p, &stop),
            Job::Resume(snapshot) => Ok(json!({"resume":snapshot})),
        };
        match result {
            Ok(extra)
                if extra.get("diff").is_some()
                    || extra.get("report").is_some()
                    || extra.get("headers").is_some()
                    || extra.get("dismissed").is_some() =>
            {
                json!({"type":"reply","extra":extra})
            }
            Ok(extra) => {
                let mut state = self.session.snapshot();
                state["excel"] = json!(cfg!(windows));
                state["provider"] = json!(self.connection.as_ref().map(|p| p.name()));
                let voices = super::speech::installed();
                state["voice"] = json!(!voices.is_empty());
                state["voices"] = json!(voices);
                json!({"type":"reply","state":state,"extra":extra})
            }
            Err(code) => json!({"type":"reply","error":code,"cell":self.session.location}),
        }
    }
}
