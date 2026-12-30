use super::{PRICE, QTY, SHIPPING, UNKNOWN};
use crate::{Result, compute::decimal, grid::Grid};

fn digit(c: char) -> Option<u32> {
    match c {
        '两' => Some(2),
        '〇' => Some(0),
        _ => "零一二三四五六七八九"
            .chars()
            .position(|x| x == c)
            .map(|x| x as u32),
    }
}

/// Reject incomplete colloquialisms such as 一百二. Its common readings are
/// 102 and 120. We should never decide which amount the speaker meant.
fn cjk_number(s: &str) -> Option<String> {
    if s.is_empty() || s.chars().count() > 15 {
        return None;
    }
    if s.chars().all(|c| digit(c).is_some()) {
        return Some(
            s.chars()
                .filter_map(|c| char::from_digit(digit(c)?, 10))
                .collect(),
        );
    }
    let mut total = 0;
    let mut unit = None;
    let mut prev = 10_000;
    let mut zero = false;
    for c in s.chars() {
        if let Some(d) = digit(c) {
            if unit.is_some() {
                return None;
            }
            if d == 0 {
                if prev == 10_000 || prev == 10 || zero {
                    return None;
                }
                zero = true;
            } else {
                unit = Some(d)
            }
            continue;
        }
        let scale = match c {
            '十' => 10,
            '百' => 100,
            '千' => 1000,
            _ => return None,
        };
        if scale >= prev || (zero && prev == scale * 10) {
            return None;
        }
        let n = match unit.take() {
            Some(n) => n,
            None if prev == 10_000 && scale == 10 => 1,
            _ => return None,
        };
        prev = scale;
        total += n * scale;
        zero = false;
    }
    if (zero && unit.is_none()) || (!zero && prev > 10 && unit.is_some()) {
        return None;
    }
    Some((total + unit.unwrap_or_default()).to_string())
}

pub(super) fn spoken(s: &str) -> Option<String> {
    if let Some((left, right)) = s.split_once('点') {
        if right.is_empty() || !right.chars().all(|c| digit(c).is_some()) {
            return None;
        }
        return Some(format!("{}.{}", cjk_number(left)?, cjk_number(right)?));
    }
    cjk_number(s)
}

// English dictation often keeps short numbers in words. Only apply this
// grammar in a numeric slot, never to a SKU, a label or the whole utterance.
fn english_integer(text: &str) -> Option<String> {
    let small = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    let tens = [
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    let low = |word: &str| small.iter().position(|&s| s == word);
    let tens = |word: &str| tens.iter().position(|&s| s == word).map(|n| 20 + n * 10);
    if !text.starts_with(|c: char| c.is_ascii_alphabetic())
        || text.ends_with('-')
        || text.contains("--")
    {
        return None;
    }
    let normalized = text.to_ascii_lowercase().replace('-', " ");
    let words = normalized.split_whitespace().collect::<Vec<_>>();
    let (hundreds, rest) = match words.as_slice() {
        [one, "hundred", "and", rest @ ..] if !rest.is_empty() => {
            (low(one)?.checked_mul(100)?, rest)
        }
        [one, "hundred", rest @ ..] => (low(one)?.checked_mul(100)?, rest),
        words => (0, words),
    };
    if hundreds > 900 || (rest.len() != words.len() && hundreds == 0) {
        return None;
    }
    let tail = match rest {
        [] if hundreds > 0 => 0,
        [one] => low(one).or_else(|| tens(one))?,
        [ten, one] => tens(ten)? + low(one).filter(|n| (1..=9).contains(n))?,
        _ => return None,
    };
    Some((hundreds + tail).to_string())
}
pub(crate) fn amount(s: &str) -> String {
    let s = s.trim();
    let v = [
        "块钱", "元", "块", "円", "원", "件", "个", "개", " pcs", " dollars", " dollar",
    ]
    .iter()
    .find_map(|suffix| s.strip_suffix(suffix))
    .unwrap_or(s)
    .trim();
    if let Some(n) = spoken(v).or_else(|| english_integer(v)) {
        return n;
    }
    if decimal(v).is_ok() {
        v.to_owned()
    } else {
        s.to_owned()
    }
}

/// An instruction aimed at a known money / quantity field must produce a
/// number. A product name ending in "元" or an identifier like 0012 stays text.
pub(crate) fn value_for(g: &Grid, target: &str, value: &str) -> Result<String> {
    let v = value.trim();
    for (open, close) in [('“', '”'), ('「', '」'), ('"', '"')] {
        if let Some(literal) = v.strip_prefix(open).and_then(|s| s.strip_suffix(close)) {
            return Ok(literal.to_string());
        }
    }
    let name = g
        .lookup(&g.draft, target)
        .ok()
        .map_or(target, |i| g.name_at(&g.draft, i));
    if [PRICE, QTY, SHIPPING]
        .iter()
        .any(|labels| labels.iter().any(|x| x.eq_ignore_ascii_case(name)))
    {
        let n = amount(v);
        decimal(&n)?;
        return Ok(n);
    }
    if v.is_empty()
        || v.contains([';', ','])
        || v.contains("改成")
        || v.contains("改为")
        || v.contains("填成")
    {
        return Err(UNKNOWN);
    }
    Ok(v.to_string())
}

pub(super) fn spoken_amounts(s: &str) -> String {
    pattern!(r"([〇零一二两三四五六七八九十百千点]{1,16})(元|块|包邮|免运费|免邮|件|个|折|%)")
        .replace_all(s, |c: &regex::Captures<'_>| {
            spoken(&c[1])
                .map(|n| format!("{n}{}", &c[2]))
                .unwrap_or_else(|| c[0].to_string())
        })
        .into_owned()
}
pub(super) fn row_numbers(s: &str) -> String {
    pattern!(r"第([〇零一二两三四五六七八九十百千]{1,10})行")
        .replace_all(s, |c: &regex::Captures<'_>| {
            cjk_number(&c[1])
                .map(|n| format!("第{n}行"))
                .unwrap_or_else(|| c[0].to_string())
        })
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cjk_numbers_are_unambiguous() {
        for (s, expected) in [
            ("元", "元"),
            ("平安一元", "平安一元"),
            ("二零二六", "2026"),
            ("三块钱", "3"),
            ("十二件", "12"),
            ("一百零二", "102"),
            ("两千九百零四元", "2904"),
            ("八点零五元", "8.05"),
            ("一百二", "一百二"),
            ("一百二三", "一百二三"),
            ("十十", "十十"),
            ("100元", "100"),
        ] {
            assert_eq!(amount(s), expected, "{s}");
        }
    }
}
