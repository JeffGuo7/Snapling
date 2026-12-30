//! Local, deterministic turns for both typed and transcribed requests.
//! The only conversational context here is the active draft, the previous
//! transaction on this sheet and an optional visible cell explicitly selected
//! by the user. None of it is a provider chat log.
use crate::{
    Result,
    action::{Plan, Step},
    compute::decimal,
    grid::{Grid, letters},
    intent::{amount, field, normalize, simplify, value_for},
    session::Session,
    visible,
};
use regex::Regex;
use rust_decimal::{Decimal, RoundingStrategy};
use serde_json::{Value, json};
use std::sync::OnceLock;

macro_rules! pattern {
    ($re:literal) => {{
        static RE: OnceLock<Regex> = OnceLock::new();
        RE.get_or_init(|| Regex::new($re).expect("constant pattern"))
    }};
}

enum Turn {
    Apply(Plan),
    Correct(Plan),
    History(bool),
    Review,
    Check,
    Summary(usize),
    Sheet(usize),
}

fn corrected(previous: &[Step], text: &str, fill_only: bool) -> Result<Plan> {
    let mut steps = previous.to_vec();
    let mut matches = steps.iter_mut().filter(|s| {
        matches!(s, Step::Fill { .. })
            || (!fill_only
                && matches!(
                    s,
                    Step::Assign { .. }
                        | Step::Set { .. }
                        | Step::Shipping { .. }
                        | Step::Match { .. }
                        | Step::AddColumn { .. }
                ))
    });
    let step = matches.next().ok_or("context")?;
    if matches.next().is_some() {
        return Err("context");
    }
    let target = match step {
        Step::Fill { value, .. }
        | Step::Assign { value, .. }
        | Step::Set { value, .. }
        | Step::Match { value, .. }
        | Step::AddColumn { value, .. } => value,
        Step::Shipping { base, .. } => base,
        _ => return Err("context"),
    };
    // Preserve text and spaces. Currency suffixes and Chinese number words
    // are only normalized if the prior input was also a number.
    if decimal(target).is_ok() {
        let n = amount(text);
        decimal(&n)?;
        *target = n;
    } else {
        *target = text.trim().into()
    }
    let plan = Plan { steps };
    plan.validate()?;
    Ok(plan)
}

/// Exact desktop controls bypass model planning. Neither a planner's
/// returned steps nor an MCP input can invoke the native file chooser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    Copy,
    FormulaCopy,
    Undo,
    Redo,
    Inspect,
    Review,
}

pub fn shortcut(input: &str) -> Option<Shortcut> {
    if input.trim().is_empty() || !visible(input, 2048) {
        return None;
    }
    let text = normalize(input);
    let compact = simplify(&text).replace(' ', "").to_ascii_lowercase();
    short(&compact)
}
fn short(compact: &str) -> Option<Shortcut> {
    match compact {
        "撤销"
        | "撤回"
        | "撤销上一步"
        | "撤销刚才的操作"
        | "退回上一步"
        | "上一步"
        | "回退"
        | "undo"
        | "undothat"
        | "元に戻す"
        | "取り消し"
        | "실행취소" => Some(Shortcut::Undo),
        "重做"
        | "恢复上一步"
        | "恢复刚才的操作"
        | "redo"
        | "やり直す"
        | "やり直し"
        | "다시실행" => Some(Shortcut::Redo),
        "改了什么" | "哪里改了" | "看看改动" | "显示改动" | "查看改动" | "查看修改"
        | "showchanges" | "reviewchanges" | "変更を確認" | "변경내용보기" => {
            Some(Shortcut::Review)
        }
        "检查"
        | "检查表格"
        | "检查一下"
        | "检查一下表格"
        | "检查一下这张表"
        | "这张表有什么问题"
        | "检查这张表"
        | "找出空白"
        | "看看这张表"
        | "分析一下"
        | "看看这个表格"
        | "检查一下这个表格"
        | "处理这张表格"
        | "处理一下这个表格"
        | "整理这个表格"
        | "把这个表格整理一下"
        | "把这张表整理一下"
        | "整理一下这个表格"
        | "把这个表格的这些信息做好"
        | "把这个表格的信息做好"
        | "帮我整理一下表格"
        | "整理一下表格"
        | "检查这份表格"
        | "看看这份表格"
        | "看看表格"
        | "检查空白"
        | "检查数据"
        | "检查一下数据"
        | "整理一下"
        | "整理这张表"
        | "checktable"
        | "checkthistable"
        | "checksheet"
        | "inspect"
        | "findblanks"
        | "表を確認"
        | "空欄を確認"
        | "표검사"
        | "빈칸찾기" => Some(Shortcut::Inspect),
        "另存含公式副本"
        | "保存含公式副本"
        | "保存公式副本"
        | "保留公式另存"
        | "saveacopywithformulas"
        | "savewithformulas"
        | "数式付きで保存"
        | "수식포함저장" => Some(Shortcut::FormulaCopy),
        "保存"
        | "保存表格"
        | "保存文件"
        | "保存副本"
        | "保存成副本"
        | "另存"
        | "另存为"
        | "另存一份"
        | "另存副本"
        | "导出"
        | "导出表格"
        | "导出副本"
        | "导出excel"
        | "保存一份副本"
        | "另存为副本"
        | "save"
        | "saveas"
        | "saveacopy"
        | "savecopy"
        | "export"
        | "exportexcel"
        | "保存する"
        | "コピーを保存"
        | "名前を付けて保存"
        | "別名で保存"
        | "저장"
        | "사본저장"
        | "다른이름으로저장" => Some(Shortcut::Copy),
        _ => None,
    }
}
fn route(session: &Session, input: &str, focus: Option<&str>) -> Result<Turn> {
    if !visible(input, 2048) || input.trim().is_empty() {
        return Err("invalid");
    }
    let b = session.document()?;
    let g = b.grid();
    let normalized = normalize(input);
    let text = simplify(&normalized).trim();
    let compact = text.replace(' ', "").to_ascii_lowercase();
    match short(&compact) {
        Some(Shortcut::Inspect) => return Ok(Turn::Check),
        Some(Shortcut::Undo) => return Ok(Turn::History(true)),
        Some(Shortcut::Redo) => return Ok(Turn::History(false)),
        Some(Shortcut::Review) => return Ok(Turn::Review),
        // Saving can only open a native picker from a desktop user turn.
        Some(Shortcut::Copy | Shortcut::FormulaCopy) => return Err("unknown"),
        None => (),
    }
    if let Some(c)=pattern!(r"(?i)^(?:切换到|换到|转到|打开工作表|go to sheet |switch to |シートに移動 |시트 이동 )(.+)$").captures(text){
        let target=c[1].trim();
        let index=b.sheets.iter().position(|s|s.name.eq_ignore_ascii_case(target)).ok_or("unknownSheet")?;
        return Ok(Turn::Sheet(index))
    }
    if let Some(c)=pattern!(r"(?i)^(?:汇总(?:一下)?|统计(?:一下)?|求和|查看合计|sum |average |summarize |合計 |집계 )(.+)$").captures(text)
        .or_else(||pattern!(r"^(.+?)(?:的)?(?:求和|是多少|一共多少|合计多少|总和是多少|平均值是多少|总计多少|の合計| 합계)$").captures(text)){
        let name=field(g,&c[1]);
        let col=g.lookup(&g.draft,&name)?;
        return Ok(Turn::Summary(col))
    }
    // Explicit deictic commands address exactly the focused cell. No
    // current cell means asking the user to select one, never setting a column.
    if let Some(c)=pattern!(r"(?i)^(?:把|将)?(?:这一格|这格|这个单元格|当前单元格|选中这格|选中的单元格)(?:改为|改成|设为|填入|填上|设置为|填)(.+)$").captures(text)
        .or_else(||pattern!(r"(?i)^set this cell to (.+)$").captures(text))
        .or_else(||pattern!(r"^このセルを(.+?)に変更$").captures(text))
        .or_else(||pattern!(r"^이 셀을 (.+?)(?:으)?로 변경$").captures(text)){
        let addr=pattern!(r"^([A-Z]{1,3})([1-9][0-9]{0,6})$").captures(focus.unwrap_or_default()).ok_or("chooseCell")?;
        return Ok(Turn::Apply(Plan::single(Step::Set{column:format!("@{}",&addr[1]),row:addr[2].parse().map_err(|_|"row")?,value:value_for(g,&format!("@{}",&addr[1]),&c[1])?})))
    }
    if let Some(c)=pattern!(r"^(?:把|将)?(?:刚刚|刚才|之前)(?:填的|填入的|补的|填进去的)(?:值|数字)?(?:改为|改成|改到|换成|换为|设为)(.+)$").captures(text){
        return Ok(Turn::Correct(corrected(&g.draft.steps,&c[1],true)?))
    }
    if let Some(c)=pattern!(r"(?i)^(?:(?:把)?(?:包邮门槛|免邮门槛|门槛)(?:改成|改为|设为|提高到|降到)|改成满|满|freefrom|threshold)([0-9一二两三四五六七八九〇零十百千点.]+)(?:元)?(?:包邮|免邮|免运费)?$").captures(&compact){
        let mut rule=g.draft.shipping_rule().ok_or("context")?;
        if let Step::Shipping{threshold,..}=&mut rule{*threshold=amount(&c[1])}
        return Ok(Turn::Apply(Plan::single(rule)))
    }
    if let Some(c)=pattern!(r"(?i)^(?:(?:把|将)?(?:刚才的|刚才那个|刚刚的|上一步的值|这个值))?(?:改为|改成|更正为|换成|换为|应该是|还是用|make it |change that to |change it to)(.+)$").captures(text)
        .or_else(||pattern!(r"^さっきの値を(.+?)に変更$").captures(text))
        .or_else(||pattern!(r"^방금 값을 (.+?)(?:으)?로 변경$").captures(text)){
        return Ok(Turn::Correct(corrected(&g.draft.steps,&c[1],false)?))
    }
    let mut plan = session.plan(input)?;
    if let [Step::Assign { column, value }] = plan.steps.as_slice()
        && let Some(Step::Shipping {
            column: col,
            expression,
            threshold,
            ..
        }) = g.draft.shipping_rule()
        && g.lookup(&g.draft, &col)
            .is_ok_and(|p| g.lookup(&g.draft, column) == Ok(p))
    {
        decimal(value)?;
        plan = Plan::single(Step::Shipping {
            column: col,
            expression,
            threshold,
            base: value.clone(),
        });
    }
    Ok(Turn::Apply(plan))
}

pub(crate) fn report(g: &Grid, one: Option<usize>, stop: &impl Fn() -> bool) -> Result<Value> {
    let d = &g.draft;
    let mut results = vec![];
    let visible = g
        .rows
        .iter()
        .enumerate()
        .skip(g.header + 1)
        .filter(|(_, r)| !r.hidden)
        .map(|(i, _)| i)
        .collect::<Vec<_>>();
    if visible.is_empty() {
        return Err("empty");
    }
    for c in 0..d.width {
        if g.hidden_cols[c] || one.is_some_and(|i| c != i) {
            continue;
        }
        let (mut blanks, mut spaces, mut locked, mut other) = (0usize, 0usize, 0usize, 0usize);
        let (mut total, mut count) = (Decimal::ZERO, 0u32);
        let (mut min, mut max) = (Decimal::MAX, Decimal::MIN);
        let mut first = None;
        for (i, &r) in visible.iter().enumerate() {
            if i % 128 == 0 && stop() {
                return Err("cancelled");
            }
            if g.locked(r, c) {
                locked += 1;
                continue;
            }
            let value = g.text(d, r, c);
            if value.trim().is_empty() {
                blanks += 1;
                first.get_or_insert((i, g.rows[r].number));
                continue;
            }
            if !g.numeric(d, r, c) && value != value.trim() {
                spaces += 1;
                first.get_or_insert((i, g.rows[r].number));
            }
            if one.is_some() {
                if let Ok(n) = decimal(value) {
                    count += 1;
                    total = total.checked_add(n).ok_or("number")?;
                    min = min.min(n);
                    max = max.max(n)
                } else {
                    other += 1
                }
            }
        }
        if one.is_none() && blanks + spaces + locked == 0 {
            continue;
        }
        let key = letters(c);
        let mut item = json!({"key":key,"name":g.name_at(d,c),"blanks":blanks,"spaces":spaces,
            "locked":locked,"other":other,"count":count,"first":first.map(|(i,r)|json!({"index":i,"cell":format!("{key}{r}")}))});
        if count > 0 {
            let average = total
                .checked_div(Decimal::from(count))
                .ok_or("number")?
                .round_dp_with_strategy(4, RoundingStrategy::MidpointAwayFromZero);
            item["stats"] = json!({"sum":total.normalize().to_string(),"average":average.normalize().to_string(),"min":min.normalize().to_string(),"max":max.normalize().to_string()});
        }
        results.push(item)
    }
    Ok(json!({"report":{"single":one.is_some(),"rows":visible.len(),"items":results}}))
}

impl Session {
    pub fn turn(
        &mut self,
        revision: u64,
        text: &str,
        focus: Option<&str>,
        stop: &impl Fn() -> bool,
    ) -> Result<Value> {
        self.check(revision)?;
        if stop() {
            return Err("cancelled");
        }
        if let Some(result) = self.lookup_command(revision, text, stop) {
            return result;
        }
        if let Some(answer) = self.question_or_task(text, focus, stop) {
            return answer;
        }
        let turn = route(self, text, focus)?;
        match turn {
            Turn::Review => {
                return Ok(json!({"diff":self.document()?.grid().review(0),"command":true}));
            }
            Turn::Check => return report(self.document()?.grid(), None, stop),
            Turn::Summary(i) => return report(self.document()?.grid(), Some(i), stop),
            Turn::History(prev) => self.history(prev)?,
            Turn::Sheet(index) => self.select(index)?,
            Turn::Apply(plan) => return self.try_intent(revision, text, plan, stop),
            Turn::Correct(plan) => self.perform_turn(revision, &plan, true, stop)?,
        }
        Ok(json!({"applied":true}))
    }
}
