//! A sheet-scoped answer, audit or uncommitted proposal. A fresh document,
//! changed row, undo, header change or sheet switch invalidates the result.
//! No cell value or computed context is added to a remote planner payload.
mod aggregate;
mod language;
mod proposal;
use crate::{
    Result,
    action::{Plan, Step},
    conversation::report,
    grid::{Draft, Grid},
    intent::{columns, known},
    session::Session,
    visible,
};
pub use aggregate::{Filter, Op, Order, Query, Stat};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Check {
    General,
    Shipping,
}

pub(crate) struct Insight {
    view: Value,
    query: Option<Query>,
    proposal: Option<Draft>,
}
impl Insight {
    pub(crate) fn display(&self) -> &Value {
        &self.view
    }
    fn read(view: Value) -> Self {
        Self {
            view,
            query: None,
            proposal: None,
        }
    }
}

impl Session {
    fn present(&mut self, insight: Insight) -> Result<Value> {
        self.insight = Some(insight);
        Ok(json!({"answered":true}))
    }

    pub(crate) fn run_query(
        &mut self,
        query: Query,
        command: &str,
        stop: &impl Fn() -> bool,
    ) -> Result<Value> {
        let grid = self.document()?.grid();
        let no_date = language::check_period(grid, command, &query)?;
        self.query_scope(query, no_date, stop)
    }

    fn query_scope(
        &mut self,
        query: Query,
        no_date: bool,
        stop: &impl Fn() -> bool,
    ) -> Result<Value> {
        let grid = self.document()?.grid();
        let mut view = query.run(grid, stop)?;
        view["noDate"] = json!(no_date);
        view["productRanking"] =
            json!(query.group_by.is_some() && query.group_by == columns(grid)[3]);
        view["switchMetric"] = json!(language::switch_metric(grid, &query));
        self.present(Insight {
            view,
            query: Some(query),
            proposal: None,
        })
    }

    pub(crate) fn audit(&mut self, check: Check, stop: &impl Fn() -> bool) -> Result<Value> {
        let grid = self.document()?.grid();
        let mut view = report(grid, None, stop)?;
        let mut info = view["report"].take();
        info["type"] = json!("audit");
        let [_, _, shipping, product] = columns(grid);
        let shipping_task = check == Check::Shipping;
        info["shipping"] = json!(shipping_task);
        info["shippingColumn"] = json!(shipping);
        info["productColumn"] = json!(product);
        info["askFee"] = json!(
            shipping.is_some()
                && info["items"]
                    .as_array()
                    .is_some_and(|issues| issues
                        .iter()
                        .any(|item| item["name"] == info["shippingColumn"]
                            && item["blanks"].as_u64().unwrap_or(0) > 0
                            && item["locked"] == 0))
        );
        info["missingAddress"] = json!(
            shipping_task
                && known(
                    grid,
                    &[
                        "收货地址",
                        "地址",
                        "收件地址",
                        "配送地址",
                        "address",
                        "shipping address",
                        "postal address",
                        "住所",
                        "お届け先",
                        "配送先",
                        "주소",
                        "배송지"
                    ]
                )
                .is_none()
        );
        info["protected"] = json!(grid.protected || grid.rows[grid.header].hidden);
        self.present(Insight::read(info))
    }
    pub(crate) fn ask_planner(&mut self, prompt: &str, instruction: &str) -> Result<Value> {
        if !visible(prompt, 360) || prompt.trim().is_empty() || prompt.contains(['\r', '\n', '\t'])
        {
            return Err("modelOutput");
        }
        self.present(Insight::read(
            json!({"type":"clarify","prompt":prompt,"original":instruction}),
        ))
    }

    pub fn dismiss_insight(&mut self, revision: u64) -> Result<Value> {
        self.check(revision)?;
        self.insight = None;
        Ok(json!({"closedAnswer":true}))
    }
    pub fn follow_up(&mut self, text: &str, stop: &impl Fn() -> bool) -> Option<Result<Value>> {
        if text.is_empty() || !visible(text, 2048) || self.question.is_some() {
            return None;
        }
        let active = self.insight.as_ref()?;
        if let Some(draft) = &active.proposal {
            let mut plan = Plan {
                steps: draft.steps.clone(),
            };
            match crate::intent::normalize(text).to_ascii_lowercase().as_str() {
                "应用到草稿" | "确认应用" | "apply to draft" | "下書きに適用" | "초안에 적용" =>
                {
                    return Some(self.apply_proposal(self.revision, stop));
                }
                "放弃方案" | "算了" | "discard" | "破棄" | "취소" => {
                    return Some(
                        self.dismiss_insight(self.revision)
                            .map(|_| json!({"clearCommand":true})),
                    );
                }
                _ => (),
            }
            let shipping = columns(self.document().ok()?.grid())[2].clone()?;
            let (tidy, value) = if let Some(value) = language::fee_reply(text) {
                (false, value)
            } else {
                let (tidy, value) = language::repair(text, Some(&shipping))?;
                (tidy, value?)
            };
            let mut fills = plan.steps.iter_mut().filter_map(|step| match step {
                Step::Fill { column, value } if column == &shipping => Some(value),
                _ => None,
            });
            *fills.next()? = value;
            if fills.next().is_some() {
                return None;
            }
            if tidy {
                let product = columns(self.document().ok()?.grid())[3].clone()?;
                let exists=plan.steps.iter().any(|step|matches!(step,Step::Trim{column} if column.as_ref().is_none_or(|name|name==&product)));
                if !exists {
                    plan.steps.insert(
                        0,
                        Step::Trim {
                            column: Some(product),
                        },
                    );
                }
            }
            return Some(self.propose(self.revision, text, plan, stop));
        }
        if active.view["type"] == "audit" {
            if active.view["askFee"] == true
                && let Some(value) = language::fee_reply(text)
            {
                return Some(self.repair(self.revision, false, Some(&value), stop));
            }
            let shipping = active.view["shippingColumn"].as_str().map(str::to_owned);
            if let Some((tidy, fill)) = language::repair(text, shipping.as_deref()) {
                return Some(self.repair(self.revision, tidy, fill.as_deref(), stop));
            }
        }
        let query = active.query.as_ref()?;
        let g = self.document().ok()?.grid();
        let next = language::follow(g, query, text)?;
        let no_date = active.view["noDate"] == true;
        Some(next.and_then(|q| self.query_scope(q, no_date, stop)))
    }
    /// Follow-ups and explicit local checks never need a new provider request.
    pub fn local_first(&mut self, text: &str, stop: &impl Fn() -> bool) -> Option<Result<Value>> {
        if let Some(result) = self.follow_up(text, stop) {
            return Some(result);
        }
        if !visible(text, 2048) {
            return None;
        }
        if let Some(check) = language::audit(text) {
            return Some(self.audit(check, stop));
        }
        None
    }
    pub fn question_or_task(
        &mut self,
        text: &str,
        focus: Option<&str>,
        stop: &impl Fn() -> bool,
    ) -> Option<Result<Value>> {
        if let Some(result) = self.local_first(text, stop) {
            return Some(result);
        }
        if !visible(text, 2048) {
            return None;
        }
        let grid = self.document().ok()?.grid();
        if let Some(active) = &self.insight
            && let Some(query) = language::pointed(grid, active, text, focus)
        {
            let no_date = active.view["noDate"] == true;
            return Some(query.and_then(|q| self.query_scope(q, no_date, stop)));
        }
        if let Some(query) = language::parse(grid, text) {
            return Some(query.and_then(|q| self.run_query(q, text, stop)));
        }
        None
    }

    pub fn repair(
        &mut self,
        revision: u64,
        tidy: bool,
        fill: Option<&str>,
        stop: &impl Fn() -> bool,
    ) -> Result<Value> {
        self.check(revision)?;
        let audit = self
            .insight
            .as_ref()
            .filter(|i| i.view["type"] == "audit")
            .ok_or("stale")?;
        let mut steps = Vec::new();
        if tidy {
            let column = audit.view["productColumn"].as_str().ok_or("column")?;
            steps.push(Step::Trim {
                column: Some(column.to_owned()),
            })
        }
        if let Some(raw) = fill {
            let column = audit.view["shippingColumn"].as_str().ok_or("column")?;
            let value = crate::clarification::reply_value(raw)?;
            if crate::compute::decimal(&value)?.is_sign_negative() {
                return Err("replyNumber");
            }
            steps.push(Step::Fill {
                column: column.into(),
                value,
            });
        }
        self.propose(revision, "", Plan { steps }, stop)
    }
}

fn has_date(g: &Grid) -> bool {
    g.names(&g.draft).iter().any(|n| is_date(n))
}
fn is_date(n: &str) -> bool {
    let name = n.to_ascii_lowercase();
    [
        "日期",
        "时间",
        "下单日",
        "date",
        "time",
        "日付",
        "注文日",
        "日時",
        "날짜",
        "주문일",
        "일자",
    ]
    .iter()
    .any(|part| name.contains(part))
}
