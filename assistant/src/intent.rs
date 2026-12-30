//! Small, offline grammar for predictable tasks. Anything outside it stays
//! in the editor. Online planning is a separate, explicitly authorized turn.
use super::{
    Result,
    action::{Plan, Step},
    grid::Grid,
    registry::Registry,
    visible,
};

macro_rules! pattern {
    ($re:literal) => {{
        static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
        RE.get_or_init(|| regex::Regex::new($re).expect("static expression"))
    }};
}
mod values;

/// Convert a dictated arithmetic expression only when every token is numeric
/// or an operator. Leave ambiguous quantities and prose to the regular router.
pub fn dictated_math(text: &str) -> Option<String> {
    if text.len() > 1024 {
        return None;
    }
    let normalized = text
        .trim()
        .trim_end_matches("等于多少")
        .replace("乘以", "*")
        .replace("除以", "/")
        .replace("加上", "+")
        .replace("减去", "-")
        .replace('乘', "*")
        .replace('加', "+")
        .replace('减', "-");
    if !normalized.contains(['+', '-', '*', '/', '×', '÷']) {
        return None;
    }
    let mut result = String::new();
    let mut start = 0;
    let mut add = |s: &str, op: Option<char>| {
        let n = s.trim();
        if !n.is_empty() {
            if n.chars().all(|c| c.is_ascii_digit() || c == '.') {
                result.push_str(n)
            } else {
                result.push_str(&values::spoken(n)?)
            }
        }
        if let Some(c) = op {
            result.push(c)
        }
        Some(())
    };
    for (i, c) in normalized.char_indices() {
        if "+-*/×÷()".contains(c) {
            add(&normalized[start..i], Some(c))?;
            start = i + c.len_utf8()
        }
    }
    add(&normalized[start..], None)?;
    Some(result)
}
pub(crate) use values::{amount, value_for};
use values::{row_numbers, spoken_amounts};
const UNKNOWN: &str = "unknown";
pub const LANGUAGES: [&str; 4] = ["zh-CN", "en-US", "ja-JP", "ko-KR"];
pub const DEMO: [&str; 4] = [
    "商品\t单价\t数量\t运费\t订单号\n  风铃茶杯   \t39.9\t2\t\tSL-401\n白蜡木托盘\t128\t1\t0\tSL-402\n  竹编杯垫\t12.5\t4\t6\tSL-403\n亚麻餐巾\t24\t3\t\tSL-404\n海盐香薰\t68\t2\t0\tSL-405\n玻璃冷水壶\t85.5\t1\t8\tSL-406\n 小叶茶匙 \t9.8\t5\t\tSL-407",
    "Product\tPrice\tQty\tShipping\tOrder\n  Glass cup   \t39.9\t2\t\tSL-401\nAsh tray\t128\t1\t0\tSL-402\n  Bamboo mat\t12.5\t4\t6\tSL-403\nLinen napkin\t24\t3\t\tSL-404\nSea salt candle\t68\t2\t0\tSL-405\nWater jug\t85.5\t1\t8\tSL-406\n Tea spoon \t9.8\t5\t\tSL-407",
    "商品\t単価\t数量\t送料\t注文番号\n  湯のみ   \t39.9\t2\t\tSL-401\n木製トレイ\t128\t1\t0\tSL-402\n  コースター\t12.5\t4\t6\tSL-403\nナプキン\t24\t3\t\tSL-404\nキャンドル\t68\t2\t0\tSL-405\nガラスピッチャー\t85.5\t1\t8\tSL-406\n 茶さじ \t9.8\t5\t\tSL-407",
    "상품\t단가\t수량\t배송비\t주문번호\n  유리잔   \t39.9\t2\t\tSL-401\n나무 쟁반\t128\t1\t0\tSL-402\n  대나무 받침\t12.5\t4\t6\tSL-403\n리넨 냅킨\t24\t3\t\tSL-404\n캔들\t68\t2\t0\tSL-405\n유리 물병\t85.5\t1\t8\tSL-406\n 찻숟가락 \t9.8\t5\t\tSL-407",
];
pub const PAID: [&str; 4] = ["实付", "Total", "支払額", "결제액"];
pub const DUPLICATE: [&str; 4] = ["重复", "Duplicate", "重複", "중복"];
const PRICE: &[&str] = &[
    "单价",
    "价格",
    "销售单价",
    "商品单价",
    "售价",
    "零售价",
    "含税单价",
    "price",
    "unit price",
    "単価",
    "価格",
    "단가",
    "가격",
];
const QTY: &[&str] = &[
    "数量",
    "件数",
    "购买数量",
    "商品数量",
    "qty",
    "quantity",
    "個数",
    "수량",
];
const SHIPPING: &[&str] = &[
    "运费",
    "邮费",
    "快递费",
    "物流费",
    "shipping",
    "freight",
    "shipping cost",
    "送料",
    "배송비",
];
const NAME: &[&str] = &[
    "商品",
    "商品名",
    "商品名称",
    "品名",
    "产品名称",
    "product",
    "product name",
    "item",
    "商品名",
    "상품",
    "상품명",
];

pub fn known(g: &Grid, labels: &[&str]) -> Option<String> {
    let names = g.names(&g.draft);
    let mut found = names
        .iter()
        .filter(|s| labels.iter().any(|n| s.eq_ignore_ascii_case(n)));
    let first = found.next()?;
    found.next().is_none().then(|| first.clone())
}
pub fn columns(g: &Grid) -> [Option<String>; 4] {
    [
        known(g, PRICE),
        known(g, QTY),
        known(g, SHIPPING),
        known(g, NAME),
    ]
}
pub fn suggestions(g: &Grid, lang: usize, sample: bool) -> Vec<String> {
    let [price, qty, ship, _] = columns(g);
    let mut out = Vec::new();
    let trim = [
        "清理首尾空格",
        "Trim spaces",
        "前後の空白を削除",
        "앞뒤 공백 제거",
    ][lang];
    if sample
        && let Some(c) = &ship
        && let Ok(i) = g.lookup(&g.draft, c)
        && (g.header + 1..g.rows.len())
            .any(|r| !g.rows[r].hidden && g.text(&g.draft, r, i).trim().is_empty())
    {
        out.push(
            [
                format!("{trim}，再把空白{c}填成 8"),
                format!("{trim}; Fill blank {c} with 8"),
                format!("{trim}、{c}の空欄を8で埋める"),
                format!("{trim}; {c} 빈칸을 8로 채우기"),
            ][lang]
                .clone(),
        );
    }
    if let (Some(price), Some(qty)) = (price, qty) {
        let expression = match &ship {
            Some(c) => format!("{price} × {qty} + {c}"),
            _ => format!("{price} × {qty}"),
        };
        let title = PAID[lang];
        if !g
            .names(&g.draft)
            .iter()
            .any(|s| s.eq_ignore_ascii_case(title))
        {
            out.push(format!("{title} = {expression}"))
        }
        if sample
            && g.draft.shipping_rule().is_none()
            && let Some(c) = ship
        {
            out.push(
                [
                    format!("{c} 6 元，满 100 包邮"),
                    format!("{c} 6, free from 100"),
                    format!("{c}6、100以上で無料"),
                    format!("{c} 6, 100 이상 무료"),
                ][lang]
                    .clone(),
            );
        }
    }
    let paid = PAID[lang];
    if g.lookup(&g.draft, paid).is_ok() {
        out.push(
            [
                format!("汇总{paid}"),
                format!("Sum {paid}"),
                format!("合計 {paid}"),
                format!("집계 {paid}"),
            ][lang]
                .clone(),
        );
    }
    if !sample {
        // Never put unknown workbook headers into a command string. A
        // header could look like another instruction in a compound task.
        out.push(["检查表格", "Check table", "表を確認", "표 검사"][lang].into());
        out.push(trim.into());
    } else if out.is_empty() {
        out.push(trim.into())
    }
    if sample
        && !g
            .draft
            .live_rules()
            .any(|(_, step)| matches!(step, Step::Duplicates { .. }))
        && let Some(first) = g.names(&g.draft).iter().find(|s| !s.is_empty())
    {
        out.push(
            [
                format!("标记{first}重复项"),
                format!("Mark duplicates in {first}"),
                format!("{first}の重複を確認"),
                format!("{first} 중복 표시"),
            ][lang]
                .clone(),
        );
    }
    out.truncate(3);
    out
}

pub(crate) fn field(g: &Grid, name: &str) -> String {
    let v = name
        .trim()
        .trim_matches(['「', '」', '“', '”', '"', '\u{27}'])
        .trim();
    if g.lookup(&g.draft, v).is_ok() {
        return v.into();
    }
    let w = v
        .strip_suffix("这一列")
        .or_else(|| v.strip_suffix("列"))
        .or_else(|| v.strip_suffix("一栏"))
        .unwrap_or(v)
        .trim();
    for family in [NAME, PRICE, QTY, SHIPPING] {
        if family.iter().any(|n| n.eq_ignore_ascii_case(w))
            && let Some(found) = known(g, family)
        {
            return found;
        }
    }
    w.into()
}
pub(crate) fn normalize(input: &str) -> String {
    let s: String = input
        .chars()
        .map(|c| match c {
            '０'..='９' => char::from_u32(c as u32 - '０' as u32 + '0' as u32).unwrap_or(c),
            '。' | '；' | '\n' | '、' => ';',
            '，' => ',',
            '：' => ':',
            '＝' => '=',
            '％' => '%',
            _ => c,
        })
        .collect();
    let s = pattern!(r"(?i)^(set this cell to|change that to|change it to)([0-9])")
        .replace(&s, "$1 $2");
    let s = row_numbers(&s);
    s.trim()
        .trim_end_matches([';', '。', '！', '!', '?', '？', '.'])
        .trim()
        .to_owned()
}
fn shipping(s: &str, g: &Grid) -> Result<Option<Step>> {
    let s = spoken_amounts(&s.replace(' ', ""));
    let reg = pattern!(
        r"(?i)^(?:把|将)?(运费|快递费|邮费|物流费|shippingcost|shipping|freight|送料|배송비)(?:按|每单|改成|改为|设为|是|收取|为|设置为|统一|=|:|を|は|는|를|is|of|to)*([0-9]+(?:\.[0-9]+)?)(?:元|块钱|块|円|원)?(?:にして|に変更|으로)?(?:[,;](?:满|达到|freefrom)?|满|达到|freefrom)([0-9]+(?:\.[0-9]+)?)(?:元|块钱|块|円|원)?(?:以上)?(?:就)?(?:包邮|免邮|免运费|で無料|이상무료|이상무료배송)?$"
    );
    let reverse = pattern!(
        r"^满([0-9]+(?:\.[0-9]+)?)(?:元)?(?:包邮|免邮|免运费)[,;]?(?:否则|(?:不满|不足)([0-9]+(?:\.[0-9]+)?)(?:元)?|其他)?(?:收取|收)?(?:运费)?([0-9]+(?:\.[0-9]+)?)(?:元)?(?:运费)?$"
    );
    let (col, base, threshold) = if let Some(c) = reverse.captures(&s) {
        if c.get(2).is_some_and(|v| v.as_str() != &c[1]) {
            return Err(UNKNOWN);
        }
        (field(g, "运费"), c[3].to_string(), c[1].to_string())
    } else if (s.contains("免")
        || s.contains("包邮")
        || s.to_ascii_lowercase().contains("freefrom")
        || s.contains("無料")
        || s.contains("무료"))
        && let Some(c) = reg.captures(&s)
    {
        (
            field(
                g,
                if c[1].eq_ignore_ascii_case("shippingcost") {
                    "shipping cost"
                } else {
                    &c[1]
                },
            ),
            c[2].to_string(),
            c[3].to_string(),
        )
    } else {
        return Ok(None);
    };
    let expr = match columns(g) {
        [Some(p), Some(q), _, _] => format!("[{p}]*[{q}]"),
        _ => known(g, &["小计", "商品金额", "subtotal", "小計", "소계"]).ok_or("column")?,
    };
    Ok(Some(Step::Shipping {
        column: col,
        expression: expr,
        base,
        threshold,
    }))
}
fn expression(g: &Grid, text: &str) -> String {
    let mut s = text
        .trim()
        .replace("乘以", "*")
        .replace("除以", "/")
        .replace("加上", "+")
        .replace("减去", "-")
        .replace("再加", "+")
        .replace("再减", "-")
        .replace("乘", "*")
        .replace('加', "+")
        .replace('减', "-")
        .replace('除', "/");
    s = s.replace(",+ ", "+").replace(",+", "+").replace(",-", "-");
    if s.chars().all(|c| !c.is_ascii_alphabetic()) {
        s = s.replace(' ', "")
    }
    if s.contains('[') {
        return s;
    }
    let mut word = String::new();
    let mut out = String::new();
    for c in s.chars().chain(['\0']) {
        if ['*', '/', '+', '-', '×', '÷', '(', ')', '%', '\0'].contains(&c) {
            if !word.trim().is_empty() {
                out.push_str(&field(g, &word))
            }
            word.clear();
            if c != '\0' {
                out.push(c)
            }
        } else {
            word.push(c)
        }
    }
    out
}
pub(crate) fn simplify(s: &str) -> &str {
    let re = pattern!(
        r"(?i)^(?:(?:请你|请|帮我|麻烦你|给我|你来|轻划|先|再|然后|接着|最后|同时|帮忙|请帮忙|我想|我要|我需要|please |then )[, ]*)+"
    );
    re.find(s).map_or(s, |m| &s[m.end()..])
}
fn single(g: &Grid, lang: usize, s: &str) -> Result<Step> {
    let word = s.trim().trim_end_matches(['。', '.', '!', '？']).trim();
    let t = word
        .strip_prefix("把")
        .or_else(|| word.strip_prefix("将"))
        .unwrap_or(word)
        .trim();
    let compact = t.replace(' ', "");
    let c = compact.as_str();
    if [
        "清理空格",
        "去掉空格",
        "清理首尾空格",
        "删除首尾空格",
        "去掉首尾空格",
        "去除首尾空格",
        "去掉前后空格",
        "trim",
        "trimspaces",
        "trimwhitespace",
        "前後の空白を削除",
        "앞뒤공백제거",
    ]
    .iter()
    .any(|&x| x.eq_ignore_ascii_case(c))
    {
        return Ok(Step::Trim { column: None });
    }
    if let Some(m)=pattern!(r"^(?:删掉|删除|清理|去除|去掉|清除|整理)(.+?)(?:的)?(?:首尾|两边|两侧|前后|多余|前后的|首尾的)?(?:空格|空白)$").captures(c)
        .or_else(||pattern!(r"(?i)^trim (?:spaces (?:in|from) )?(.+)$").captures(t))
        .or_else(||pattern!(r"^(.+?)の前後の空白を削除$").captures(t))
        .or_else(||pattern!(r"^(.+?) 앞뒤 공백 제거$").captures(t)){
        return Ok(Step::Trim{column:Some(field(g,&m[1]))})
    }
    if let Some(m) =
        pattern!(r"^(.+?)(?:的)?(?:首尾|两边|两侧|前后|多余)?(?:空格|空白)(?:去掉|清除|删除)$")
            .captures(c)
    {
        return Ok(Step::Trim {
            column: Some(field(g, &m[1])),
        });
    }
    if let Some(m) = pattern!(
        r"(?i)^([a-z]{1,3})([1-9][0-9]{0,6})\s*(?:=|改为|改成|设置成|设为|填入|填上)\s*(.+)$"
    )
    .captures(t)
    {
        let column = format!("@{}", &m[1]);
        return Ok(Step::Set {
            value: value_for(g, &column, &m[3])?,
            column,
            row: m[2].parse().map_err(|_| "row")?,
        });
    }
    if let Some(m) = pattern!(
        r"^第([1-9][0-9]{0,6})行(?:的)?\s*(.+?)(?:改为|改成|设置成|设为|填入|填上|设成)(.+)$"
    )
    .captures(t)
    {
        let column = field(g, &m[2]);
        return Ok(Step::Set {
            value: value_for(g, &column, &m[3])?,
            column,
            row: m[1].parse().map_err(|_| "row")?,
        });
    }
    if let Some(m)=pattern!(r"^(.+?)(?:等于|为|是|=)(.+?)(?:的|这一行的|那行的)(.+?)(?:改为|改成|设为|填入|填上|设成)(.+)$").captures(t)
        .or_else(||pattern!(r"(?i)^where (.+?)\s*=\s*(.+?)(?:,)? set (.+?) to (.+)$").captures(t))
        .or_else(||pattern!(r"^(.+?)が(.+?)の行の(.+?)を(.+?)に変更$").captures(t))
        .or_else(||pattern!(r"^(.+?)(?:가|이) (.+?)(?:인) 행의 (.+?)(?:을|를) (.+?)(?:으)?로 변경$").captures(t)) {
        let column=field(g,&m[3]);
        return Ok(Step::Match {
            key:field(g,&m[1]),
            equals:m[2].trim().to_string(),
            value:value_for(g,&column,&m[4])?,
            column,
        });
    }
    if let Some(m)=pattern!(r"^(?:新增|新建|增加|加)(?:一列|一栏)\s*([^,;=]+?)\s*[, ]?(?:统一|全部|都)?(?:填入|填成|填上|设为|设置为|填)(.+)$").captures(t)
        .or_else(||pattern!(r"(?i)^add column (.+?) with (.+)$").captures(t))
        .or_else(||pattern!(r"^(.+?)列を追加して(.+?)で埋める$").captures(t))
        .or_else(||pattern!(r"^(.+?) 열 추가 후 (.+?)(?:으)?로 채우기$").captures(t)) {
        let column=m[1].trim().to_string();
        return Ok(Step::AddColumn {value:value_for(g,&column,&m[2])?,column})
    }
    if let Some(m)=pattern!(r"^(?:空白的?|空着的|缺失的?|空的)\s*(.+?)\s*(?:统一)?(?:补成|补为|填上|填入|填充为|填成|填为|改成|设为|设置为|填)(.+)$").captures(t)
        .or_else(||pattern!(r"^(.+?)\s*(?:的|里|中)?(?:空白格|空白项|空白|空格|为空的|缺失值|为空|空值|没填的)(?:的|处)?\s*(?:统一)?(?:补成|补为|填上|填入|填充为|填成|填为|改成|设为|设置为|填|补)(.+)$").captures(t))
        .or_else(||pattern!(r"(?i)^fill (?:blank |empty |blanks in )(.+?) (?:with|using) (.+)$").captures(t))
        .or_else(||pattern!(r"^(.+?)の空欄を(.+?)で埋める$").captures(t))
        .or_else(||pattern!(r"^(.+?) 빈칸을 (.+?)(?:으)?로 채우기$").captures(t)){
        let column=field(g,&m[1]);
        return Ok(Step::Fill{value:value_for(g,&column,&m[2])?,column})
    }
    if let Some(m) = pattern!(r"^(.+?)(?:里的|中的|的)(.+?)(?:替换成|替换为|换成|改成)(.+)$")
        .captures(t)
        .or_else(|| pattern!(r"(?i)^replace (.+?): (.+?) (?:with|->) (.+)$").captures(t))
    {
        return Ok(Step::Replace {
            column: field(g, &m[1]),
            from: m[2].into(),
            to: m[3].into(),
        });
    }
    if let Some(m) = pattern!(r"^(?:标记|标出|找出|检查)(.+?)(?:的)?(?:重复项|重复值|重复|重复行)$")
        .captures(c)
        .or_else(|| pattern!(r"(?i)^mark duplicates in (.+)$").captures(t))
        .or_else(|| pattern!(r"^(.+?)の重複を確認$").captures(t))
        .or_else(|| pattern!(r"^(.+?) 중복 표시$").captures(t))
    {
        return Ok(Step::Duplicates {
            column: ["查重", "Check", "確認", "확인"][lang].into(),
            source: field(g, &m[1]),
            label: DUPLICATE[lang].into(),
        });
    }
    if let Some(m) = pattern!(
        r"^(.+?)(?:全部|统一)?(上涨|提高|增加|上调|降低|减少|下降|下调)([0-9]+(?:\.[0-9]+)?)(%)?$"
    )
    .captures(c)
    {
        let col = field(g, &m[1]);
        let sign = if matches!(&m[2], "降低" | "减少" | "下降" | "下调") {
            "-"
        } else {
            "+"
        };
        let expr = if m.get(4).is_some() {
            format!("[{col}]*(1{sign}{}%)", &m[3])
        } else {
            format!("[{col}]{sign}{}", &m[3])
        };
        return Ok(Step::Calculate {
            column: col,
            expression: expr,
        });
    }
    let spoken = spoken_amounts(c);
    if let Some(m) =
        pattern!(r"^(.+?)(?:统一|全部|都)?打([1-9](?:\.[0-9]|[0-9])?)折$").captures(&spoken)
    {
        let column = field(g, &m[1]);
        // "满三件打九折" names a registered operation, not a column 满3件.
        g.lookup(&g.draft, &column)?;
        let n = m[2].replace('.', "");
        let pct = if n.len() == 1 { format!("{n}0") } else { n };
        return Ok(Step::Calculate {
            expression: format!("[{column}]*{pct}%"),
            column,
        });
    }
    if let Some(m) =
        pattern!(r"^(.+?)(?:改成|改为|设为|设置为|按)?每(?:件|个)([0-9]+(?:\.[0-9]+)?)(?:元|块)?$")
            .captures(&spoken)
    {
        let quantity = known(g, QTY).ok_or("column")?;
        return Ok(Step::Calculate {
            column: field(g, &m[1]),
            expression: format!("[{quantity}]*{}", &m[2]),
        });
    }
    if let Some(m) =
        pattern!(r"^(.+?)\s*(?:全部|统一)?(?:设置为|设为|改成|改为|设成|填成)\s*(?:每单)?(.+)$")
            .captures(t)
            .or_else(|| pattern!(r"(?i)^set (.+?) to (.+)$").captures(t))
    {
        let column = field(g, &m[1]);
        let raw = m[2].trim();
        if raw.contains(['*', '×', '+', '乘', '加', '/', '除', '÷'])
            && !raw.starts_with(['“', '「', '"'])
        {
            // A spoken calculation still needs a known target or an explicit
            // formula. Never infer a new column from a mistyped imperative.
            g.lookup(&g.draft, &column)?;
            return Ok(Step::Calculate {
                column,
                expression: expression(g, raw),
            });
        }
        return Ok(Step::Assign {
            value: value_for(g, &column, raw)?,
            column,
        });
    }
    // Short dictation often loses the comma between a result name and
    // a spoken expression. Only infer the boundary at a known input column.
    if let Some(m)=pattern!(r"^(?:(?:计算|算一下|算出|新增|加上|新建|添加|增加|加|生成)(?:一列)?(实付金额|实付|总价|利润|小计|金额|销售额|应付)?)?((?:单价|售价|价格|数量|成本|销售额)(?:乘以|乘|加上|加|减去|减|除以|除).+)$").captures(c) {
        return Ok(Step::Calculate{column:m.get(1).map_or("计算结果",|a|a.as_str()).to_owned(),expression:expression(g,&m[2])})
    }
    if let Some(m)=pattern!(r"^(?:计算|算一下|算出|新增|加上|新建|添加|增加|加|生成)?(?:一列|一个|一栏)?\s*([^=,:;]{1,50}?)\s*(?:等于|=|:|为|是|,用|,按照|,按|,)\s*(.+)$").captures(t)
        .or_else(||pattern!(r"(?i)^(?:calculate|compute|add) (.+?) (?:as|using) (.+)$").captures(t)){
        let target=field(g,&m[1]);
        let expression=expression(g,m[2].trim().trim_start_matches('用'));
        if super::compute::ordinary_number(&expression){
            return Ok(Step::Assign{column:target,value:expression})
        }
        return Ok(Step::Calculate{column:target,expression})
    }
    let plain=pattern!(r"(?i)^(?:计算一下|计算|算一下|算出|增加|加上|添加|加|生成|新增|calculate|compute|add)(?:一列|一个|一栏)?").replace(c,"");
    if [
        "实付",
        "实付金额",
        "应付",
        "应付金额",
        "订单总额",
        "总价",
        "含运费总价",
        "到手价",
        "total",
        "支払額",
        "결제액",
        "小计",
        "销售额",
        "商品金额",
        "subtotal",
        "小計",
        "소계",
    ]
    .iter()
    .any(|x| x.eq_ignore_ascii_case(&plain))
    {
        let [Some(p), Some(q), ship, _] = columns(g) else {
            return Err("column");
        };
        let mut expr = format!("[{p}]*[{q}]");
        if !["小计", "销售额", "商品金额", "subtotal", "小計", "소계"]
            .iter()
            .any(|x| x.eq_ignore_ascii_case(&plain))
            && let Some(c) = ship
        {
            expr.push_str(&format!("+[{c}]"))
        }
        return Ok(Step::Calculate {
            column: plain.to_string(),
            expression: expr,
        });
    }
    Err(UNKNOWN)
}

pub(crate) fn spoken_name(input: &str) -> String {
    let text = normalize(input);
    let s = simplify(&text);
    let s = pattern!(r"(?i)^(?:运行(?:插件)?|执行(?:插件)?|调用(?:插件)?|run |use |実行 |실행 )")
        .replace(s, "");
    spoken_amounts(s.trim())
        .to_ascii_lowercase()
        .split_whitespace()
        .collect()
}

pub fn parse(command: &str, g: &Grid, reg: &Registry, lang: usize) -> Result<Plan> {
    if !visible(command, 2048) || command.trim().is_empty() {
        return Err("invalid");
    }
    let normalized = normalize(command);
    let s = simplify(&normalized);
    let s=pattern!(r"(?i)^(?:把|将)?(?:当前(?:的)?(?:excel|表格|表|工作表|工作簿)|这张表格?|这个表格?|excel(?:表格|表)?)(?:里的|中的|上的|里面的|的|里|中|上|里面|,|，|\s)+").replace(s,"");
    let s = simplify(&s);
    if pattern!(r"(?i)(不要|别改|别把|别将|别动|不改|不需要|不用|请勿|不想|禁止|do not|don't|instead of|しないで|하지 마)")
        .is_match(s)
    {
        return Err(UNKNOWN);
    }
    if pattern!(r"(?i)^(?:运行|执行|调用|run |use |実行 |실행 )").is_match(s) {
        return reg.command(command.trim(), lang).ok_or(UNKNOWN);
    }
    // An extension must not shadow a built-in sentence. A matching title
    // or ID is a fallback only when the offline grammar has no such action.
    let native = local_steps(s, g, lang);
    if matches!(native, Err(UNKNOWN | "column"))
        && let Some(plan) = reg.command(command.trim(), lang)
    {
        return Ok(plan);
    }
    native
}
fn local_steps(s: &str, g: &Grid, lang: usize) -> Result<Plan> {
    if let Some(step) = shipping(s, g)? {
        return Ok(Plan::single(step));
    }
    let mut steps = Vec::new();
    let multi=pattern!(r"(?i)(?:[,; ]*(?:然后|接着|最后|并且|再把|再将|再帮我|同时|并把|并将| and then | then )[,; ]*|;+|, *(?:再|把|将|接着) *)").replace_all(s,";");
    for op in multi.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let s = simplify(op);
        if let Some(step) = shipping(s, g)? {
            steps.push(step)
        } else {
            steps.push(single(g, lang, s)?)
        }
    }
    let plan = Plan { steps };
    plan.validate()?;
    Ok(plan)
}
