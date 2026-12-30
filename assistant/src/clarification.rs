//! One in-memory question, scoped to the current sheet and revision. A
//! missing value never silently becomes zero. Replies extend the original
//! proposed plan and replay from the same unmodified base, so all answers
//! plus the calculation appear as one transaction, or none of it does.
use crate::{
    Result,
    action::{MAX_ACTIONS, Plan, Step},
    compute::{decimal, ordinary_number},
    grid::{column, letters},
    intent::{amount, normalize, simplify},
    session::Session,
    visible,
};
use serde_json::{Value, json};

pub(crate) struct Question {
    request: String,
    key: String,
    name: String,
    at: String,
    blanks: usize,
    plan: Plan,
    preview: bool,
}
impl Question {
    pub(crate) fn display(&self) -> Value {
        json!({"request":self.request,"column":self.name,"address":self.at,"count":self.blanks})
    }
}

pub(crate) fn reply_value(s: &str) -> Result<String> {
    if !visible(s, 128) {
        return Err("replyNumber");
    }
    let clean = normalize(s);
    let answer = simplify(&clean).trim();
    let lower = answer.to_ascii_lowercase();
    let answer = [
        "空白的",
        "空白",
        "就",
        "全部",
        "统一",
        "都",
        "填入",
        "填成",
        "填上",
        "填写",
        "改成",
        "设置为",
        "按",
        "用",
        "填",
        "补",
        "use ",
        "fill with ",
        "make it ",
    ]
    .iter()
    .fold(lower.as_str(), |s, p| s.strip_prefix(p).unwrap_or(s).trim());
    let answer = answer
        .strip_suffix("算")
        .or_else(|| answer.strip_suffix("で埋める"))
        .or_else(|| answer.strip_suffix("으로 채우기"))
        .or_else(|| answer.strip_suffix("로 채우기"))
        .unwrap_or(answer);
    let n = amount(answer);
    let val = decimal(&n)
        .map_err(|_| "replyNumber")?
        .normalize()
        .to_string();
    if !ordinary_number(&val) {
        return Err("replyNumber");
    }
    Ok(val)
}

impl Session {
    fn question_for(
        &self,
        request: &str,
        plan: Plan,
        preview: bool,
        stop: &impl Fn() -> bool,
    ) -> Result<Question> {
        let err = "missingValue";
        if plan.steps.len() >= MAX_ACTIONS {
            return Err(err);
        }
        let at = self.location.clone().ok_or(err)?;
        let letters_end = at.find(|c: char| c.is_ascii_digit()).ok_or(err)?;
        let c = column(&at[..letters_end]).ok_or(err)?;
        let grid = self.document()?.grid();
        let draft = &grid.draft;
        if c >= draft.width || grid.hidden_cols[c] || draft.derived(c) {
            return Err(err);
        }
        // A question only applies to blanks already present in the input.
        // A preceding step writing the same column could change its scope.
        if plan
            .steps
            .iter()
            .filter_map(Step::target)
            .any(|name| grid.lookup(draft, name) == Ok(c))
        {
            return Err(err);
        }
        let key = letters(c);
        let mut count = 0;
        for r in grid.header + 1..grid.rows.len() {
            if r.is_multiple_of(128) && stop() {
                return Err("cancelled");
            }
            if !grid.rows[r].hidden && grid.text(draft, r, c).trim().is_empty() {
                if grid.locked(r, c) {
                    return Err("locked");
                }
                count += 1;
            }
        }
        if count == 0 {
            return Err(err);
        }
        let title = grid.name_at(draft, c);
        let name = if title.is_empty() {
            format!("@{key}")
        } else {
            title.to_owned()
        };
        Ok(Question {
            request: request.to_owned(),
            key,
            name,
            at,
            blanks: count,
            plan,
            preview,
        })
    }

    pub fn try_intent(
        &mut self,
        revision: u64,
        request: &str,
        plan: Plan,
        stop: &impl Fn() -> bool,
    ) -> Result<Value> {
        self.prepare(revision, request, plan, false, stop)
    }
    pub fn propose(
        &mut self,
        revision: u64,
        request: &str,
        plan: Plan,
        stop: &impl Fn() -> bool,
    ) -> Result<Value> {
        self.prepare(revision, request, plan, true, stop)
    }
    fn prepare(
        &mut self,
        revision: u64,
        request: &str,
        plan: Plan,
        preview: bool,
        stop: &impl Fn() -> bool,
    ) -> Result<Value> {
        if !visible(request, 2048) {
            return Err("invalid");
        }
        if let [step @ Step::Lookup { .. }] = plan.steps.as_slice() {
            return self.preview_lookup(revision, step, stop);
        }
        let applied = if preview {
            self.preview_plan(revision, &plan, stop)
        } else {
            self.perform(revision, &plan, stop)
        };
        match applied {
            Ok(()) if preview => Ok(json!({"answered":true})),
            Ok(()) => Ok(json!({"applied":true})),
            Err("missingValue") => {
                let question = self.question_for(request, plan, preview, stop)?;
                if stop() {
                    return Err("cancelled");
                }
                let row = question.at[question.key.len()..]
                    .parse::<u32>()
                    .map_err(|_| "invalid")?;
                let col = column(&question.key).ok_or("column")?;
                self.advance();
                self.changes_only = false;
                self.cursor(row, (col + 1) as u32);
                self.question = Some(question);
                Ok(json!({"asked":true}))
            }
            Err(e) => Err(e),
        }
    }

    pub fn answer(
        &mut self,
        revision: u64,
        reply: &str,
        stop: &impl Fn() -> bool,
    ) -> Result<Value> {
        self.check(revision)?;
        if stop() {
            return Err("cancelled");
        }
        let q = self.question.as_ref().ok_or("stale")?;
        let request = q.request.clone();
        if matches!(
            normalize(reply).to_ascii_lowercase().as_str(),
            "取消" | "算了" | "不用了" | "cancel" | "キャンセル" | "취소"
        ) {
            return self.cancel_question(revision);
        }
        let value = reply_value(reply)?;
        let mut plan = q.plan.clone();
        plan.steps.insert(
            0,
            Step::Fill {
                column: format!("@{}", q.key),
                value,
            },
        );
        self.prepare(revision, &request, plan, q.preview, stop)
    }

    pub fn cancel_question(&mut self, revision: u64) -> Result<Value> {
        self.check(revision)?;
        let q = self.question.take().ok_or("stale")?;
        self.advance();
        Ok(json!({"restore":q.request}))
    }
}
