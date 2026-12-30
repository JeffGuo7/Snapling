//! A small set of unambiguous offline questions. Broader requests can use
//! the approved planner. Never turn a fuzzy match into a workbook edit.
use super::*;
use crate::intent::{amount, normalize};
macro_rules! pattern {
    ($re:literal) => {{
        static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
        RE.get_or_init(|| regex::Regex::new($re).expect("constant pattern"))
    }};
}

fn simple(text: &str) -> String {
    normalize(text).to_ascii_lowercase().replace(' ', "")
}
fn has(s: &str, parts: &[&str]) -> bool {
    parts.iter().any(|part| s.contains(part))
}
fn period(s: &str) -> bool {
    has(
        s,
        &[
            "今天",
            "今日",
            "昨天",
            "昨日",
            "本周",
            "上周",
            "这周",
            "本月",
            "上月",
            "这个月",
            "今年",
            "去年",
            "today",
            "yesterday",
            "thisweek",
            "lastweek",
            "thismonth",
            "lastmonth",
            "今週",
            "先週",
            "今月",
            "先月",
            "오늘",
            "어제",
            "이번주",
            "이번달",
        ],
    )
}
pub(super) fn check_period(g: &Grid, command: &str, q: &Query) -> Result<bool> {
    if !period(&simple(command)) {
        return Ok(false);
    }
    if !has_date(g) {
        return Ok(true);
    }
    // Do not invent a date, timezone or an Excel date serial in a model call.
    if q.filter
        .as_ref()
        .is_some_and(|f| !f.value.is_empty() && command.contains(&f.value) && is_date(&f.column))
    {
        return Ok(false);
    }
    Err("exactDate")
}
pub(super) fn audit(text: &str) -> Option<Check> {
    let s = simple(text);
    if has(
        &s,
        &[
            "发货",
            "发出去",
            "readytoship",
            "beforeship",
            "prepareforfulfillment",
            "発送準備",
            "発送前",
            "出荷前",
            "발송준비",
            "배송준비",
            "출고전",
        ],
    ) && has(
        &s,
        &[
            "检查",
            "整理",
            "准备",
            "看看",
            "能否",
            "能不能",
            "可以",
            "能发货",
            "ready",
            "check",
            "prepare",
            "確認",
            "チェック",
            "準備",
            "확인",
            "준비",
            "점검",
        ],
    ) {
        return Some(Check::Shipping);
    }
    if has(
        &s,
        &[
            "这批订单哪里不对",
            "检查数据质量",
            "哪里有问题",
            "帮我找问题",
            "哪里有空白",
            "哪几行没填",
            "数据体检",
            "哪里需要我拍板",
            "checkforproblems",
            "checkdataquality",
            "不備を確認",
            "문제확인",
        ],
    ) {
        return Some(Check::General);
    }
    None
}

fn revenue(g: &Grid) -> Result<String> {
    if let Some(name) = known(
        g,
        &[
            "销售额",
            "销售金额",
            "销售收入",
            "revenue",
            "sales",
            "売上",
            "売上金額",
            "매출",
            "매출액",
        ],
    ) {
        return Ok(format!("[{name}]"));
    }
    let [price, qty, _, _] = columns(g);
    Ok(format!(
        "[{}]*[{}]",
        price.ok_or("column")?,
        qty.ok_or("column")?
    ))
}
fn quantity(g: &Grid) -> Result<String> {
    let name = columns(g)[1]
        .clone()
        .or_else(|| known(g, &["销量", "units", "unit sales", "販売数", "판매량"]))
        .ok_or("column")?;
    Ok(format!("[{name}]"))
}
fn low(s: &str) -> bool {
    has(
        s,
        &[
            "最低",
            "最少",
            "最差",
            "倒数",
            "从低到高",
            "最小",
            "lowest",
            "bottom",
            "least",
            "一番低",
            "一番少",
            "最下位",
            "최저",
            "가장적",
            "하위",
        ],
    )
}
fn metric(g: &Grid, s: &str) -> Option<Result<String>> {
    let units = has(
        s,
        &[
            "销量",
            "卖出几件",
            "卖了多少件",
            "卖了几件",
            "卖出多少件",
            "卖得最多",
            "卖的最多",
            "volume",
            "units",
            "quantity",
            "販売数",
            "販売数量",
            "판매량",
            "수량",
        ],
    );
    let cash = has(
        s,
        &[
            "销售额",
            "营收",
            "销售金额",
            "货款",
            "卖了多少钱",
            "卖了多少元",
            "收入",
            "revenue",
            "sales",
            "売上",
            "매출",
        ],
    );
    match (units, cash) {
        (true, false) => Some(quantity(g)),
        (false, true) => Some(revenue(g)),
        _ => None,
    }
}

/// Only use the whole table when all words in a Chinese sales question
/// are accounted for. In particular a place name or a quantity condition
/// must not vanish just because the sentence also mentions a total.
fn whole_scope(s: &str) -> bool {
    pattern!(
        r"(?x)^(?:
        [,;:？！?!]|请问|请|麻烦|能不能|可以|帮我|帮忙|把|给我|我想知道|我想看|
        老板|让我|给个数|告诉我|这批|订单|这张表|表里|所有|全部|商品名?|产品|品名|
        今天|今日|昨天|昨日|本周|上周|这周|本月|上月|这个月|今年|去年|
        销售额|营收|销售金额|货款|收入|销量|卖了多少钱|卖了多少元|
        卖出几件|卖了多少件|卖了几件|卖出多少件|卖得最多|卖的最多|
        多少|是什么|是谁|哪个|哪款|哪种|哪几款|哪几件|哪一款|哪一个|
        一共|总共|合计|统计|总计|最高|最低|最多|最少|排行|排名|前几|
        (?:前|倒数|top)[0-9一二三四五六七八九十两]+(?:名|款|个)?|
        从高到低|从低到高|列出|列个|列一下|按|分组|分别|以及|还有|顺便|也|
        看一下|看下|看看|看|再|一下|和|是|为|的|有|呀|啊|吧|呢
    )+$"
    )
    .is_match(s)
}

/// Resolve only an exact product in a visible, unambiguous product column.
/// Substrings and unsupported conditions go to the explicit planner review.
fn item_filter(g: &Grid, text: &str) -> Option<Filter> {
    let m = pattern!(r"^(?:帮我看看|帮我看|请问)?([^,;?!！？]{2,64}?)(?:的)?(?:一共|总共)?(?:卖了多少钱|卖了多少件|销售额(?:合计|是多少|多少)|销量(?:合计|是多少|多少))(?:呀|呢)?[,;]?$").captures(text)?;
    let column = columns(g)[3].clone()?;
    let c = g.lookup(&g.draft, &column).ok()?;
    let name = m[1].trim_matches(['“', '”', '「', '」', '"']);
    let value = g
        .rows
        .iter()
        .enumerate()
        .skip(g.header + 1)
        .filter(|(i, row)| {
            !row.hidden && !g.locked(*i, c) && !row.cells.get(c).is_some_and(|cell| cell.formula)
        })
        .map(|(r, _)| g.text(&g.draft, r, c).trim())
        .find(|v| *v == name)?;
    Some(Filter {
        column,
        op: Op::Eq,
        value: value.to_owned(),
    })
}

pub(super) fn parse(g: &Grid, text: &str) -> Option<Result<Query>> {
    let s = simple(text);
    if !has(
        &s,
        &[
            "一共",
            "总计",
            "合计",
            "多少",
            "哪个",
            "哪款",
            "最高",
            "最低",
            "排行",
            "排名",
            "前几",
            "统计",
            "最多",
            "最少",
            "总共",
            "top",
            "total",
            "highest",
            "lowest",
            "most",
            "rank",
            "合計",
            "一番",
            "ランキング",
            "順位",
            "총",
            "순위",
            "가장",
            "최고",
            "최저",
        ],
    ) {
        return None;
    }
    // Let the explicit edit and column-summary grammar keep its established
    // meaning. Unsupported conditions require a planner, never guess a subset.
    if has(
        &s,
        &[
            "只",
            "仅",
            "高于",
            "小于",
            "大于",
            "超过",
            "低于",
            "不超过",
            "按月",
            "按天",
            "上架",
            "折扣",
            "退款",
            "净",
            "利润",
            "均",
            "税",
            "运费算",
            "改成",
            "改为",
            "填",
            "加一列",
            "新增",
            "创建",
            "每单",
            "每笔",
            "写入",
            "添加",
            "计算",
            "补",
            "清理",
            "withshipping",
            "includingshipping",
            "filter",
            "after",
            "excludingtax",
            "addcolumn",
            "calculate",
            "update",
            "set",
            "change",
            "where",
            "only",
            "average",
            "含む",
            "込み",
            "追加",
            "計算",
            "変更",
            "平均",
            "포함",
            "계산",
            "평균",
            "추가",
            "수정",
            "@",
            ">",
            "<",
            "=",
        ],
    ) {
        return None;
    }
    let mut no_delivery = s.clone();
    for k in [
        "不算运费",
        "排除运费",
        "不含运费",
        "去掉运费",
        "不包括运费",
        "运费不算",
        "不带运费",
        "excludingshipping",
        "withoutshipping",
        "beforeshipping",
        "送料を除く",
        "送料抜き",
        "배송비제외",
        "배송비를제외",
    ] {
        no_delivery = no_delivery.replace(k, "");
    }
    if has(
        &no_delivery,
        &["运费", "快递", "邮费", "shipping", "送料", "배송비"],
    ) {
        return None;
    }
    let expression = metric(g, &s)?;
    let mut group = columns(g)[3].clone();
    // An explicit grouping must refer to a real, unique column.
    if let Some((_, tail)) = s.split_once('按') {
        let matches = g
            .names(&g.draft)
            .into_iter()
            .filter(|key| !key.is_empty() && tail.starts_with(&simple(key)))
            .collect::<Vec<_>>();
        if matches.len() == 1 {
            group = Some(matches[0].clone());
            no_delivery = no_delivery.replacen(&format!("按{}", simple(&matches[0])), "按分组", 1);
        } else if !["商品", "产品", "品名", "销量", "销售额"]
            .iter()
            .any(|v| tail.starts_with(v))
        {
            return None;
        }
    }
    if let Some((_, tail)) = s.rsplit_once("by") {
        if let Some(key) = g
            .names(&g.draft)
            .into_iter()
            .find(|key| !key.is_empty() && simple(key) == tail)
        {
            group = Some(key);
        } else if !["product", "revenue", "units", "sales"].contains(&tail) {
            return None;
        }
    }
    if group.is_none()
        && has(
            &s,
            &[
                "哪个", "哪款", "哪种", "商品", "产品", "最高", "最低", "top", "lowest", "highest",
                "product", "一番", "순위", "가장",
            ],
        )
    {
        return None;
    }
    let filter = if has(
        &s,
        &[
            "销售额",
            "销量",
            "销售金额",
            "营收",
            "货款",
            "收入",
            "卖了",
            "卖出",
            "卖得",
            "卖的",
        ],
    ) && !whole_scope(&no_delivery)
    {
        Some(item_filter(g, &no_delivery)?)
    } else {
        None
    };
    let limit = if let Some(n) =
        pattern!(r"(?:哪|前|倒数|top|bottom|上位|下位|상위|하위)([0-9一二三四五六七八九十两]+)")
            .captures(&s)
    {
        match amount(&n[1]).parse::<u8>() {
            Ok(i @ 1..=10) => i,
            _ => return None,
        }
    } else {
        3
    };
    Some(expression.map(|expression| Query {
        expression,
        stat: Stat::Sum,
        group_by: group,
        order: if low(&s) { Order::Asc } else { Order::Desc },
        limit,
        filter,
    }))
}

/// Bind “this one” to the selected piece of evidence, never to arbitrary
/// client text. A tie needs an explicit selection. Do not silently replace
/// an existing price/quantity filter with a different product filter.
pub(super) fn pointed(
    g: &Grid,
    answer: &Insight,
    text: &str,
    focus: Option<&str>,
) -> Option<Result<Query>> {
    let s = simple(text);
    let m=pattern!(r"^(这款|这一款|这个|这件|它|第一名|排第一的|排名第一的)(?:商品|产品)?(?:的)?(?:一共|总共)?(卖了几件|卖了多少件|销量是多少|销量呢|卖了多少钱|销售额是多少|销售额呢)(?:呢|呀|啊)?$").captures(&s)?;
    let mut q = answer.query.clone()?;
    let column = q.group_by.as_ref()?;
    if Some(column) != columns(g)[3].as_ref() {
        return Some(Err("pickProduct"));
    }
    let items = answer.view["items"].as_array()?;
    let selected = if m[1].contains("第一") {
        let first = items.first()?;
        let tie = items.get(1).is_some_and(|i| i["value"] == first["value"])
            || (items.len() == 1 && answer.view["tied"] == true);
        if tie {
            return Some(Err("pickProduct"));
        }
        Some(first)
    } else {
        items
            .iter()
            .find(|i| focus.is_some() && i["first"]["cell"].as_str() == focus)
            .or_else(|| {
                (answer.view["groups"] == 1 && q.filter.is_some())
                    .then(|| items.first())
                    .flatten()
            })
    };
    let Some(item) = selected.and_then(|i| i["name"].as_str()) else {
        return Some(Err("pickProduct"));
    };
    if let Some(f) = &q.filter
        && (f.op != Op::Eq || f.column != *column || f.value != item)
    {
        return Some(Err("otherFilter"));
    }
    q.filter = Some(Filter {
        column: column.clone(),
        op: Op::Eq,
        value: item.to_owned(),
    });
    q.stat = Stat::Sum;
    Some(metric(g, &m[2])?.map(|expr| {
        q.expression = expr;
        q
    }))
}

pub(super) fn follow(g: &Grid, query: &Query, text: &str) -> Option<Result<Query>> {
    let s = simple(text);
    let mut q = query.clone();
    match s.as_str() {
        "那最低呢" | "最低呢" | "那最少呢" | "看最低" | "倒过来" | "lowest" | "lowestfirst"
        | "whataboutthelowest" | "低い順" | "一番低いのは" | "낮은순" | "최저는" => {
            q.order = Order::Asc
        }
        "那最高呢" | "最高呢" | "那最多呢" | "看最高" | "highest" | "highestfirst" | "高い順"
        | "높은순" => q.order = Order::Desc,
        "改看销量" | "那销量呢" | "换成销量呢" | "按销量看" | "按销量呢" | "销量呢" | "byunits"
        | "rankbyunits" | "whataboutunits" | "販売数で" | "販売数は" | "판매량순" | "판매량은"
        | "按销售额看" | "换成销售额呢" | "那销售额呢" | "销售额呢" | "byrevenue"
        | "rankbyrevenue" | "売上で" | "매출순" => {
            q.expression = match metric(g, &s)? {
                Ok(e) => e,
                Err(e) => return Some(Err(e)),
            };
            q.stat = Stat::Sum;
        }
        "只看有运费的"
        | "运费大于零的呢"
        | "仅看有运费的"
        | "paidshippingonly"
        | "送料あり"
        | "배송비있음" => {
            if q.filter.is_some() {
                return None;
            }
            q.filter = Some(Filter {
                column: columns(g)[2].clone()?,
                op: Op::Gt,
                value: "0".into(),
            })
        }
        "取消筛选" | "全部再看" | "clearfilter" | "フィルター解除" | "필터해제" => {
            q.filter = None
        }
        _ => {
            let m=pattern!(r"^(?:再|只|看看|我想看|改成)?(?:看|显示|列出|改成)?(?:前|top|上位|상위)([0-9一二三四五六七八九十两]+)(?:名|款|个|呢|吧|位|개)?$").captures(&s)?;
            q.limit = amount(&m[1])
                .parse::<u8>()
                .ok()
                .filter(|n| (1..=10).contains(n))?;
        }
    }
    Some(Ok(q))
}

pub(super) fn repair(text: &str, shipping: Option<&str>) -> Option<(bool, Option<String>)> {
    let s = simple(text);
    let (trim, rest) = [
        "顺便清理空格",
        "顺便把空格去掉",
        "再清理空格",
        "商品名也整理一下",
        ",清理空格",
        "并清理空格",
        "同时清理空格",
    ]
    .into_iter()
    .find_map(|ending| s.strip_suffix(ending))
    .map(|v| (true, v.trim_end_matches([',', ';'])))
    .unwrap_or((false, s.as_str()));
    if rest.is_empty() && trim {
        return Some((true, None));
    }
    shipping?;
    let m=pattern!(r"^(?:把|请把)?(?:缺的|空白的?|没填的|没写的|缺失的?)?(?:快递费|邮费|运费)(?:空白的?|缺的|没填的|没写的|缺失的?)?(?:就)?(?:按|算|填|补|用|填成|补成|补上|都是|统一按)(.{1,28}?)(?:算|吧|就好|就行)?$").captures(rest)?;
    let value = crate::clarification::reply_value(&m[1]).ok()?;
    Some((trim, Some(value)))
}

/// A short numeric reply is meaningful only while a visible shipping question
/// or an uncommitted preview with one shipping fill is still in scope.
pub(super) fn fee_reply(text: &str) -> Option<String> {
    let cleaned = normalize(text).to_ascii_lowercase();
    let trimmed = cleaned.trim();
    let amount = [
        "还是",
        "还是用",
        "那就",
        "换成",
        "改成",
        "空的按",
        "空白按",
        "没填的按",
        "就按",
        "统一用",
        "算",
        "just ",
        "instead use ",
        "make it ",
        "use ",
        "やっぱり",
        "그럼 ",
    ]
    .iter()
    .filter_map(|p| trimmed.strip_prefix(p))
    .min_by_key(|v| v.len())
    .unwrap_or(trimmed)
    .trim_end_matches(['吧', '。'])
    .trim();
    let value = crate::clarification::reply_value(amount).ok()?;
    (!value.starts_with('-')).then_some(value)
}
pub(super) fn switch_metric(g: &Grid, q: &Query) -> Option<&'static str> {
    if q.group_by.is_none() || q.stat != Stat::Sum {
        return None;
    }
    let cash = revenue(g).ok()?;
    let units = quantity(g).ok()?;
    let expr = q.expression.replace(' ', "");
    if expr == cash.replace(' ', "") {
        Some("metricUnits")
    } else if expr == units.replace(' ', "") {
        Some("metricSales")
    } else {
        None
    }
}
