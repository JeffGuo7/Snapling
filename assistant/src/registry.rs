//! Data-only contributions to the action menu, local intent matcher and Pi.
//! A skill can describe a bounded plan. Its prose and adjacent scripts are inert.
use super::{
    Result,
    action::{Plan, Step, valid_name},
    sandbox::Operator,
    visible,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const BAD: &str = "pluginFormat";
const LIMIT: usize = 32768;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    id: String,
    names: [String; 4],
    inputs: [[String; 2]; 4],
    output: [String; 4],
    wasm: String,
}
#[derive(Clone)]
pub struct Contribution {
    pub id: String,
    names: [String; 4],
    pub plans: [Plan; 4],
    wasm: Option<Vec<u8>>,
}

fn valid_id(s: &str) -> bool {
    (2..=64).contains(&s.len())
        && s.as_bytes()[0].is_ascii_lowercase()
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && !s.contains("--")
        && !s.ends_with('-')
}

impl Contribution {
    pub fn decode(s: &str) -> Result<Self> {
        if !visible(s, LIMIT) {
            return Err(BAD);
        }
        let s = s.trim();
        if s.starts_with("---") {
            return Self::skill(s);
        }
        let m: Manifest = serde_json::from_str(s).map_err(|_| BAD)?;
        if m.version != 1 || !valid_id(&m.id) || m.names.iter().any(|s| !valid_name(s)) {
            return Err(BAD);
        }
        let wasm = STANDARD.decode(&m.wasm).map_err(|_| BAD)?;
        Operator::load(&wasm)?;
        let plans = std::array::from_fn(|i| {
            Plan::single(Step::Extension {
                id: m.id.clone(),
                inputs: m.inputs[i].clone(),
                column: m.output[i].clone(),
            })
        });
        for p in &plans {
            p.validate()?
        }
        Ok(Self {
            id: m.id,
            names: m.names,
            plans,
            wasm: Some(wasm),
        })
    }
    fn skill(input: &str) -> Result<Self> {
        let text = input.replace("\r\n", "\n");
        let (head, body) = text
            .strip_prefix("---\n")
            .and_then(|s| s.split_once("\n---\n"))
            .ok_or(BAD)?;
        let field = |k: &str| -> Result<String> {
            let mut lines = head
                .lines()
                .filter_map(|l| l.strip_prefix(k))
                .map(str::trim);
            let s = lines.next().ok_or(BAD)?;
            if lines.next().is_some() || !valid_name(s) {
                return Err(BAD);
            }
            Ok(s.to_owned())
        };
        let id = field("name:")?;
        let desc = field("description:")?;
        if !valid_id(&id) {
            return Err(BAD);
        }
        let (_, section) = body.split_once("\n```snapling-actions\n").ok_or(BAD)?;
        let (plan, tail) = section.split_once("\n```").ok_or(BAD)?;
        if tail.contains("```snapling-actions") {
            return Err(BAD);
        }
        let plan = Plan::parse(plan)?;
        Ok(Self {
            id,
            names: std::array::from_fn(|_| desc.clone()),
            plans: std::array::from_fn(|_| plan.clone()),
            wasm: None,
        })
    }
    pub fn summary(&self, lang: usize) -> Value {
        json!({"id":self.id,"title":self.names[lang],"kind":if self.wasm.is_some(){"wasm"}else{"skill"},"steps":self.plans[lang].steps})
    }
}

#[derive(Default, Clone)]
pub struct Registry {
    items: BTreeMap<String, Contribution>,
}
impl Registry {
    pub fn add(&mut self, item: Contribution) -> Result<()> {
        if self.items.contains_key(&item.id) || self.items.len() >= 24 {
            return Err("pluginDuplicate");
        }
        self.items.insert(item.id.clone(), item);
        Ok(())
    }
    pub fn remove(&mut self, id: &str) -> bool {
        self.items.remove(id).is_some()
    }
    pub fn get(&self, id: &str) -> Result<&Contribution> {
        self.items.get(id).ok_or("pluginMissing")
    }
    pub fn operator(&self, id: &str) -> Result<Operator> {
        Operator::load(self.get(id)?.wasm.as_ref().ok_or(BAD)?)
    }
    pub fn command(&self, txt: &str, lang: usize) -> Option<Plan> {
        if self.items.is_empty() {
            return None;
        }
        let key = crate::intent::spoken_name(txt);
        if key.is_empty() {
            return None;
        }
        let mut options = self
            .items
            .values()
            .filter(|item| item.id == key || crate::intent::spoken_name(&item.names[lang]) == key);
        let first = options.next()?;
        if options.next().is_some() {
            return None;
        }
        Some(first.plans[lang].clone())
    }
    /// Match only headers. Suggesting an operator never executes it or
    /// requests any cell data. Ambiguous or unmapped actions stay in the menu.
    fn fits(&self, g: &crate::grid::Grid, plan: &Plan) -> bool {
        if g.protected || g.rows[g.header].hidden || g.header + 1 >= g.rows.len() {
            return false;
        }
        let mut headers = g.headers();
        let mut linked = [false; crate::grid::MAX_COLS];
        for step in &plan.steps {
            // A later step may consume a column created earlier in this skill.
            // A recommendation still cannot replace a pre-existing output.
            let find = |name: &str| g.lookup(&headers, name);
            let ok = match step {
                Step::Extension { id, inputs, .. } => {
                    self.has_operator(id) && inputs.iter().all(|n| find(n).is_ok())
                }
                Step::Calculate { expression, .. } | Step::Shipping { expression, .. } => {
                    crate::compute::Expression::new(expression, find).is_ok()
                }
                Step::Duplicates { source, .. } => find(source).is_ok(),
                Step::Match { key, .. } => find(key).is_ok(),
                Step::Lookup { .. } => return false, // a single header cannot establish a source sheet
                _ => true,
            };
            if !ok {
                return false;
            }
            if let Some(name) = step.target() {
                if matches!(step, Step::Shipping { .. }) {
                    let Ok(c) = find(name) else {
                        return false;
                    };
                    linked[c] = true;
                } else if step.derived() || matches!(step, Step::AddColumn { .. }) {
                    let Ok(c) = g.new_column(&mut headers, name) else {
                        return false;
                    };
                    linked[c] = step.derived();
                } else if !find(name).is_ok_and(|c| !linked[c] && !g.draft.derived(c)) {
                    return false;
                }
            }
        }
        true
    }
    pub fn contextual(&self, lang: usize, book: Option<&crate::book::Book>) -> Vec<Value> {
        self.items
            .values()
            .map(|item| {
                let mut info = item.summary(lang);
                let plan = &item.plans[lang];
                info["matches"] = json!(book.is_some_and(|b| match plan.steps.as_slice() {
                    [step @ Step::Lookup { .. }] => crate::grid::lookup::resolve(b, step).is_ok(),
                    _ => self.fits(b.grid(), plan),
                }));
                info
            })
            .collect()
    }
    pub(crate) fn skill(&self, id: &str, lang: usize) -> Result<&Plan> {
        let item = self.get(id)?;
        if item.wasm.is_some() {
            return Err(BAD);
        }
        Ok(&item.plans[lang])
    }
    pub(crate) fn has_operator(&self, id: &str) -> bool {
        self.get(id).is_ok_and(|item| item.wasm.is_some())
    }
    pub fn suggestions(&self, lang: usize) -> Vec<Value> {
        self.items.values().map(|p| {
            let plan=&p.plans[lang];
            if let [Step::Extension{inputs,column,..}]=&plan.steps[..] && p.wasm.is_some(){
                json!({"kind":"extension","id":p.id,"title":p.names[lang],"suggestedInputs":inputs,"suggestedOutput":column})
            }else{
                // Do not send Markdown, plugin bytes or the values in a skill.
                json!({"kind":"skill","id":p.id,"title":p.names[lang],"steps":plan.steps.len()})
            }
        }).collect()
    }
}
