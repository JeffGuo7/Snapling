//! Reference data stays inside the open book. A model, a skill and the
//! local grammar may request a preview. Only a separate user gesture can
//! apply the candidate, and it is bound to this exact document revision.
use crate::{
    Result,
    action::Step,
    grid::lookup::{Preview, choices},
    intent,
    session::Session,
    visible,
};
use serde_json::{Value, json};
use std::sync::OnceLock;

struct Fields {
    sheet: Option<String>,
    key: String,
    columns: Vec<String>,
}

fn parse(text: &str) -> Option<Fields> {
    // Whole-sentence matching. No substitution or execution of cell data.
    static PARSER: OnceLock<Vec<regex::Regex>> = OnceLock::new();
    static SEP: OnceLock<regex::Regex> = OnceLock::new();
    let parser=PARSER.get_or_init(||[
        r"^(?:按照|根据|按|通过)\s*(?<key>[^,;]+?)\s*,?\s*(?:(?:从|在)\s*(?<sheet>[^,;]+?)\s*,?\s*)?(?:匹配(?:并)?)?(?:补全|补齐|填补|带出|回填|补上)\s*(?<items>.+)$",
        r"^(?:从|用|参照)\s*(?<sheet>[^,;]+?)\s*,?\s*(?:按照|按|根据|通过)\s*(?<key>[^,;]+?)\s*,?\s*(?:补全|补齐|填补|带出|回填|补上)\s*(?<items>.+)$",
        r"(?i)^(?:fill|look up|complete) (?:blank |missing )?(?<items>.+?) from (?<sheet>.+?) (?:by|using|on) (?<key>.+?)$",
        r"^(?<sheet>.+?)から(?<key>.+?)で(?<items>.+?)を補完(?:する)?$",
        r"^(?<sheet>.+?)에서\s*(?<key>.+?)\s*기준으로\s*(?<items>.+?)(?:을|를)?\s*채우기$",
    ].iter().map(|s|regex::Regex::new(s).expect("static pattern")).collect());
    let word = |s: &str| {
        s.trim()
            .trim_matches(['「', '」', '《', '》', '“', '”', '"'])
            .trim()
            .to_owned()
    };
    let c = parser.iter().find_map(|r| r.captures(text))?;
    let sep =
        SEP.get_or_init(|| regex::Regex::new(r"(?i)\s*(?:;|,|和|以及|と| and | 및 )\s*").unwrap());
    Some(Fields {
        sheet: c.name("sheet").map(|s| word(s.as_str())),
        key: word(&c["key"]),
        columns: sep.split(&c["items"]).take(9).map(word).collect(),
    })
}

impl Session {
    pub fn clear_lookup(&mut self) {
        self.lookup = None;
    }
    pub fn lookup_sources(&self, stop: &impl Fn() -> bool) -> Result<Value> {
        choices(self.document()?, stop)
    }
    /// Local shortcuts also take precedence when the user has enabled Pi
    /// or a loopback planner. Neither the lookup nor its results leave here.
    pub fn lookup_command(
        &mut self,
        revision: u64,
        command: &str,
        stop: &impl Fn() -> bool,
    ) -> Option<Result<Value>> {
        if !visible(command, 2048) {
            return None;
        }
        let normalized = intent::normalize(command);
        let text = intent::simplify(&normalized);
        let compact = text.replace(' ', "").to_ascii_lowercase();
        if matches!(
            compact.as_str(),
            "按编号补全"
                | "按列匹配补全"
                | "匹配补全"
                | "从其他表补全"
                | "跨表补全"
                | "补全这张表"
                | "补全这个表格"
                | "补全表格"
                | "matchandfill"
                | "照合して補完"
                | "대조해채우기"
        ) {
            return Some(self.check(revision).and_then(|_| self.lookup_sources(stop)));
        }
        let lower = text.to_ascii_lowercase();
        if ![
            "按",
            "根据",
            "通过",
            "从",
            "用",
            "参照",
            "fill ",
            "look up ",
            "complete ",
        ]
        .iter()
        .any(|prefix| lower.starts_with(prefix))
            && !text.contains("を補完")
            && !text.contains("기준으로")
        {
            return None;
        }
        let query = parse(text)?;
        Some(self.match_query(revision, query, stop))
    }
    fn match_query(
        &mut self,
        revision: u64,
        query: Fields,
        stop: &impl Fn() -> bool,
    ) -> Result<Value> {
        self.check(revision)?;
        let sheets = &self.document()?.sheets;
        let sheet = match query.sheet {
            Some(name) => {
                // Prefer an exact sheet name if the last character can
                // also be spoken as a postposition, as in 资料里.
                let stripped = name
                    .strip_suffix("里面")
                    .or_else(|| name.strip_suffix(['里', '中']));
                let name = if sheets.iter().any(|s| s.name.eq_ignore_ascii_case(&name)) {
                    &name
                } else {
                    stripped.unwrap_or(&name)
                };
                name.to_owned()
            }
            None => {
                let options = self.lookup_sources(stop)?;
                let matches: Vec<_> = options["lookupSources"]
                    .as_array()
                    .ok_or("invalid")?
                    .iter()
                    .filter(|s| {
                        s["fields"].as_array().is_some_and(|fields| {
                            std::iter::once(&query.key).chain(&query.columns).all(|c| {
                                fields.iter().any(|v| {
                                    v["name"]
                                        .as_str()
                                        .is_some_and(|n| n.eq_ignore_ascii_case(c))
                                })
                            })
                        })
                    })
                    .collect();
                let sheet = matches.first().ok_or("lookupUnavailable")?;
                if matches.len() > 1 {
                    // Carry the requested fields across the source choice.
                    return Ok(
                        json!({"lookupSources":matches,"lookupIntent":{"key":query.key,"columns":query.columns}}),
                    );
                }
                sheet["name"].as_str().ok_or("invalid")?.to_owned()
            }
        };
        self.preview_lookup(
            revision,
            &Step::Lookup {
                sheet,
                key: query.key,
                columns: query.columns,
            },
            stop,
        )
    }

    pub(crate) fn preview_lookup(
        &mut self,
        revision: u64,
        step: &Step,
        stop: &impl Fn() -> bool,
    ) -> Result<Value> {
        self.check(revision)?;
        self.clear_lookup();
        if self.question.is_some() {
            return Err("stale");
        }
        let b = self.book.as_ref().ok_or("noBook")?;
        let plan = Preview::prepare(b, step, &self.registry, stop, &mut self.location)?;
        let result = json!({"lookup":plan.display(b,false,0)});
        if stop() {
            return Err("cancelled");
        }
        // A second preview supersedes the first even with identical source
        // material. Do not accept an old or replayed confirmation.
        self.advance();
        self.lookup = Some(plan);
        Ok(result)
    }
    pub fn lookup_page(&self, revision: u64, skipped: bool, start: usize) -> Result<Value> {
        self.check(revision)?;
        let page = self
            .lookup
            .as_ref()
            .ok_or("stale")?
            .display(self.document()?, skipped, start);
        Ok(json!({"lookup":page}))
    }
    pub fn confirm_lookup(&mut self, revision: u64, stop: &impl Fn() -> bool) -> Result<Value> {
        self.check(revision)?;
        let preview = self.lookup.take().ok_or("stale")?;
        if !preview.can_apply() {
            return Err("unchanged");
        }
        if stop() {
            return Err("cancelled");
        }
        let receipt = preview.receipt(self.document()?);
        self.commit_draft(preview.draft)?;
        Ok(json!({"applied":true,"clearCommand":true,"lookupDone":receipt}))
    }
}
