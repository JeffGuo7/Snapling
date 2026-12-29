//! Small, non-executable grammar for column arithmetic. No references to
//! other workbooks, functions, variables, eval or spreadsheet formulas.
use super::Result;
use rust_decimal::{Decimal, RoundingStrategy};
use std::collections::BTreeSet;

const BAD: &str = "expression";
const NUMBER: &str = "number";

pub fn decimal(text: &str) -> Result<Decimal> {
    let s = text.trim();
    let s = s
        .strip_prefix(['¥', '￥', '$', '€', '₩', '£'])
        .unwrap_or(s)
        .trim_start();
    let s = s.strip_suffix('元').unwrap_or(s).trim_end();
    let sign = s.starts_with('-');
    let raw = s.strip_prefix(['-', '+']).unwrap_or(s);
    if raw.is_empty()
        || raw.len() > 32
        || !raw
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | ','))
    {
        return Err(NUMBER);
    }
    let (whole, frac) = raw.split_once('.').unwrap_or((raw, ""));
    if frac.contains([',', '.']) || frac.len() > 10 || (frac.is_empty() && whole.is_empty()) {
        return Err(NUMBER);
    }
    if whole.contains(',') {
        let mut groups = whole.split(',');
        if !(1..=3).contains(&groups.next().unwrap().len()) || groups.any(|p| p.len() != 3) {
            return Err(NUMBER);
        }
    }
    let clean = raw.replace(',', "");
    if clean.bytes().filter(u8::is_ascii_digit).count() > 15 {
        return Err(NUMBER);
    }
    let n = Decimal::from_str_exact(&clean).map_err(|_| NUMBER)?;
    Ok(if sign { -n } else { n })
}

pub fn ordinary_number(s: &str) -> bool {
    let raw = s.strip_prefix('-').unwrap_or(s);
    !raw.is_empty()
        && raw.as_bytes()[0].is_ascii_digit()
        && !raw.ends_with('.')
        && !(raw.starts_with('0') && raw.len() > 1 && !raw.starts_with("0."))
        && raw.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && decimal(s).is_ok()
}

pub fn rounded(n: Decimal, places: u32) -> Result<String> {
    let s = n
        .round_dp_with_strategy(places, RoundingStrategy::MidpointAwayFromZero)
        .normalize()
        .to_string();
    if ordinary_number(&s) {
        Ok(s)
    } else {
        Err(NUMBER)
    }
}
pub fn fixed(n: Decimal) -> Result<i64> {
    let value = n.checked_mul(Decimal::from(10000)).ok_or(NUMBER)?;
    if !value.fract().is_zero() {
        return Err(NUMBER);
    }
    value.try_into().map_err(|_| NUMBER)
}

enum Term {
    Column(usize),
    Number(Decimal),
    Binary(char),
    Negate,
    Percent,
}
pub struct Expression {
    terms: Vec<Term>,
    pub refs: BTreeSet<usize>,
}

struct Parser<'a, F> {
    rest: &'a str,
    lookup: F,
    expr: Expression,
}
impl<F: Fn(&str) -> Result<usize>> Parser<'_, F> {
    fn peek(&mut self) -> Option<char> {
        self.rest = self.rest.trim_start();
        self.rest.chars().next()
    }
    fn eat(&mut self, ch: char) -> bool {
        if self.peek() == Some(ch) {
            self.rest = &self.rest[ch.len_utf8()..];
            true
        } else {
            false
        }
    }
    fn parse(&mut self, min: u8, depth: u8) -> Result<()> {
        if depth > 16 || self.expr.terms.len() > 96 {
            return Err(BAD);
        }
        if self.eat('(') {
            self.parse(0, depth + 1)?;
            if !self.eat(')') {
                return Err(BAD);
            }
        } else if self.eat('-') {
            self.parse(3, depth + 1)?;
            self.expr.terms.push(Term::Negate);
        } else {
            let bracket = self.eat('[');
            let len = if bracket {
                self.rest.find(']').ok_or(BAD)?
            } else {
                self.rest
                    .find(['+', '-', '*', '/', '%', '(', ')', '[', ']'])
                    .unwrap_or(self.rest.len())
            };
            let token = self.rest[..len].trim();
            if token.is_empty() || token.len() > 240 {
                return Err(BAD);
            }
            self.rest = &self.rest[len..];
            if bracket && !self.eat(']') {
                return Err(BAD);
            }
            if !bracket && token.chars().all(|c| c.is_ascii_digit() || c == '.') {
                self.expr.terms.push(Term::Number(decimal(token)?));
            } else {
                let col = (self.lookup)(token)?;
                self.expr.refs.insert(col);
                self.expr.terms.push(Term::Column(col));
            }
        }
        if self.eat('%') {
            self.expr.terms.push(Term::Percent)
        }
        while let Some(op) = self.peek() {
            let power = match op {
                '+' | '-' => 1,
                '*' | '/' => 2,
                _ => break,
            };
            if power < min {
                break;
            }
            self.eat(op);
            self.parse(power + 1, depth + 1)?;
            self.expr.terms.push(Term::Binary(op));
        }
        Ok(())
    }
}
impl Expression {
    pub fn new(input: &str, lookup: impl Fn(&str) -> Result<usize>) -> Result<Self> {
        if input.len() > 512 || input.contains(['=', ';', '!', '\n', '\r', '\\', '"', '\0']) {
            return Err(BAD);
        }
        let s = input
            .replace(['×', '＊'], "*")
            .replace(['÷', '／'], "/")
            .replace('（', "(")
            .replace('）', ")")
            .replace('％', "%")
            .replace('＋', "+")
            .replace(['−', '－'], "-");
        let mut p = Parser {
            rest: &s,
            lookup,
            expr: Self {
                terms: vec![],
                refs: BTreeSet::new(),
            },
        };
        p.parse(0, 0)?;
        if p.peek().is_some() || p.expr.terms.len() > 96 || p.expr.refs.is_empty() {
            Err(BAD)
        } else {
            Ok(p.expr)
        }
    }
    /// Render the validated postfix tree, without copying expressions,
    /// names, or user text into a spreadsheet formula. # is a row slot.
    pub(crate) fn row_template(&self) -> Result<String> {
        let mut stack: Vec<String> = Vec::with_capacity(8);
        for term in &self.terms {
            let item = match *term {
                Term::Column(c) => format!("{}#", crate::grid::letters(c)),
                Term::Number(n) => n.normalize().to_string(),
                Term::Negate => format!("(-{})", stack.pop().ok_or(BAD)?),
                Term::Percent => format!("({}/100)", stack.pop().ok_or(BAD)?),
                Term::Binary(op @ ('+' | '-' | '*' | '/')) => {
                    let right = stack.pop().ok_or(BAD)?;
                    let left = stack.pop().ok_or(BAD)?;
                    format!("({left}{op}{right})")
                }
                _ => return Err(BAD),
            };
            stack.push(item)
        }
        stack.pop().ok_or(BAD)
    }
    pub fn eval(&self, read: impl Fn(usize) -> Result<Decimal>) -> Result<Decimal> {
        let mut stack: Vec<Decimal> = Vec::with_capacity(8);
        for part in &self.terms {
            let n = match *part {
                Term::Column(i) => read(i)?,
                Term::Number(q) => q,
                Term::Negate => -stack.pop().ok_or(BAD)?,
                Term::Percent => stack
                    .pop()
                    .ok_or(BAD)?
                    .checked_div(Decimal::ONE_HUNDRED)
                    .ok_or(NUMBER)?,
                Term::Binary(op) => {
                    let right = stack.pop().ok_or(BAD)?;
                    let left = stack.pop().ok_or(BAD)?;
                    match op {
                        '+' => left.checked_add(right),
                        '-' => left.checked_sub(right),
                        '*' => left.checked_mul(right),
                        '/' if right.is_zero() => return Err("zero"),
                        '/' => left.checked_div(right),
                        _ => return Err(BAD),
                    }
                    .ok_or(NUMBER)?
                }
            };
            stack.push(n);
        }
        stack.pop().ok_or(BAD)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn calc(s: &str) -> Result<String> {
        let p = Expression::new(s, |s| match s {
            "单价" => Ok(0),
            "数量" => Ok(1),
            "a-b" => Ok(2),
            _ => Err("column"),
        })?;
        rounded(p.eval(|i| decimal(["0.1", "3", "0.005"][i]))?, 2)
    }
    #[test]
    fn decimal_money_rounding_and_references() {
        assert_eq!(calc("单价 × 数量 + 0.2"), Ok("0.5".into()));
        assert_eq!(calc("-(单价*数量 + [a-b])"), Ok("-0.31".into()));
        assert_eq!(calc("数量*(1-10%)"), Ok("2.7".into()));
        assert_eq!(calc("数量/单价/2"), Ok("15".into()));
        assert_eq!(fixed(decimal("￥1,225.011元").unwrap()), Ok(12250110));
        assert!(fixed(decimal("0.00001").unwrap()).is_err());
        assert!(!ordinary_number("0012"));
    }
    #[test]
    fn invalid_input_and_precision_loss_stop_the_action() {
        assert_eq!(calc("数量/0"), Err("zero"));
        for text in [
            "",
            "1+1",
            "=SUM(A1)",
            "单价+'外部'!A1",
            "数量++2",
            "未知*2",
            "单价/1.2.3",
            "[单价",
            "单价//2",
            &"(".repeat(400),
        ] {
            assert!(calc(text).is_err(), "{text}");
        }
        for text in ["NaN", "1e4", "1,0", "10%", "1,,234", "0000123456789012"] {
            assert!(decimal(text).is_err());
        }
    }
}
