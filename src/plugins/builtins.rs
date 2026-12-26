//! Small local tools. The host supplies the note path, never a plugin.
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::Path;

type Answer = Result<String, String>;
const INVALID: &str = "请检查数字、运算符和括号。";
const RANGE: &str = "计算结果超出范围或不是实数。";

fn display(n: f64) -> Answer {
    if !n.is_finite() {
        return Err(RANGE.into());
    }
    if n == 0.0 {
        return Ok("0".into());
    }
    if n.fract() == 0.0 && n.abs() < 1e16 {
        return Ok(n.to_string());
    }
    // Round away binary noise without formatting a very small value as 0.
    let exponent = n.abs().log10().floor() as i32;
    if !(-8..=12).contains(&exponent) {
        let s = format!("{n:.12e}");
        let (mantissa, power) = s.split_once('e').unwrap();
        return Ok(format!(
            "{}e{power}",
            mantissa.trim_end_matches('0').trim_end_matches('.')
        ));
    }
    let places = (12 - exponent).max(1) as usize;
    Ok(format!("{n:.places$}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned())
}

fn normalize(text: &str) -> Answer {
    if text.len() > 1024 {
        return Err("输入过长，请分段计算。".into());
    }
    Ok(text
        .trim()
        .chars()
        .map(|c| match c {
            '×' | '·' => '*',
            '÷' => '/',
            '−' => '-',
            '！'..='～' => char::from_u32(c as u32 - 0xfee0).unwrap(),
            c => c,
        })
        .collect())
}

// Take one unsigned decimal, optionally followed by a scientific exponent.
fn number(s: &mut &str) -> Result<f64, &'static str> {
    let start = *s;
    *s = s.trim_start_matches(|c: char| c.is_ascii_digit());
    if let Some(next) = s.strip_prefix('.') {
        *s = next.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    if let Some(next) = s.strip_prefix(['e', 'E']) {
        let rest = next.strip_prefix(['+', '-']).unwrap_or(next);
        *s = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    let n = start[..start.len() - s.len()]
        .parse::<f64>()
        .map_err(|_| INVALID)?;
    n.is_finite().then_some(n).ok_or(RANGE)
}

// A Pratt parser with a hard recursion limit. No commands, variables or eval.
fn expression(s: &mut &str, min: u8, depth: u8) -> Result<f64, &'static str> {
    if depth >= 48 {
        return Err("算式嵌套过深，请简化。");
    }
    *s = s.trim_start();
    let mut lhs = if let Some(next) = s.strip_prefix('(') {
        *s = next;
        let n = expression(s, 0, depth + 1)?;
        *s = s.strip_prefix(')').ok_or(INVALID)?;
        n
    } else if let Some(next) = s.strip_prefix(['+', '-']) {
        let sign = if s.starts_with('-') { -1.0 } else { 1.0 };
        *s = next;
        sign * expression(s, 5, depth + 1)?
    } else {
        number(s)?
    };
    loop {
        *s = s.trim_start();
        let op = s.as_bytes().first().copied();
        let (left, right) = match op {
            Some(b'+' | b'-') => (1, 2),
            Some(b'*' | b'/') => (3, 4),
            Some(b'^') => (6, 6),
            Some(b'%') => {
                lhs /= 100.0;
                *s = &s[1..];
                continue;
            }
            _ => break,
        };
        if left < min {
            break;
        }
        *s = &s[1..];
        let rhs = expression(s, right, depth + 1)?;
        lhs = match op {
            Some(b'+') => lhs + rhs,
            Some(b'-') => lhs - rhs,
            Some(b'*') => lhs * rhs,
            Some(b'/') if rhs == 0.0 => return Err("除数不能为零。"),
            Some(b'/') => lhs / rhs,
            _ => lhs.powf(rhs),
        };
        if !lhs.is_finite() {
            return Err(RANGE);
        }
    }
    Ok(lhs)
}

pub fn calculate(text: &str) -> Answer {
    let clean = normalize(text)?;
    let mut rest = clean.strip_suffix('=').unwrap_or(&clean);
    let n = expression(&mut rest, 0, 0)?;
    if !rest.is_empty() {
        return Err(INVALID.into());
    }
    display(n)
}

// Units in each row share a base. The first two are default conversion
// partners. All other units default to the first, except for the first row.
type Unit = (&'static str, &'static str, f64);
const UNITS: &[&[Unit]] = &[
    &[
        ("m", "米|公尺", 1.0),
        ("cm", "厘米|公分", 0.01),
        ("km", "千米|公里", 1000.0),
        ("mm", "毫米", 0.001),
        ("in", "英寸|inch|inches", 0.0254),
        ("ft", "英尺|foot|feet", 0.3048),
        ("yd", "码|yard", 0.9144),
        ("mi", "英里|mile|miles", 1609.344),
    ],
    &[
        ("kg", "千克|公斤", 1.0),
        ("g", "克", 0.001),
        ("mg", "毫克", 1e-6),
        ("t", "吨", 1000.0),
        ("斤", "市斤", 0.5),
        ("lb", "磅|英磅|lbs", 0.45359237),
        ("oz", "盎司", 0.028349523125),
    ],
    &[
        ("°C", "c|℃|摄氏度|摄氏", 1.0),
        ("°F", "f|℉|华氏度|华氏", 5.0 / 9.0),
        ("K", "开尔文|开", 1.0),
    ],
    &[
        ("L", "升|公升", 1.0),
        ("mL", "毫升|cm³|cm3|立方厘米", 0.001),
        ("m³", "m3|立方米", 1000.0),
    ],
    &[
        ("m²", "m2|平方米|平米", 1.0),
        ("ft²", "ft2|平方英尺", 0.09290304),
        ("km²", "km2|平方千米|平方公里", 1e6),
        ("ha", "公顷", 1e4),
        ("亩", "市亩", 2000.0 / 3.0),
    ],
    &[
        ("s", "秒|秒钟|sec", 1.0),
        ("min", "分|分钟", 60.0),
        ("ms", "毫秒", 0.001),
        ("h", "小时|时|hr", 3600.0),
        ("d", "天|日", 86400.0),
    ],
    &[
        ("km/h", "千米每小时|公里每小时|kmh|kph", 1.0),
        ("m/s", "米每秒", 3.6),
        ("mph", "英里每小时", 1.609344),
    ],
    &[
        ("B", "字节|byte|bytes", 1.0),
        ("KB", "千字节", 1e3),
        ("MB", "兆字节", 1e6),
        ("GB", "吉字节", 1e9),
        ("TB", "太字节", 1e12),
        ("KiB", "kib", 1024.0),
        ("MiB", "mib", 1048576.0),
        ("GiB", "gib", 1073741824.0),
        ("TiB", "tib", 1099511627776.0),
    ],
];

fn unit_matches(input: &str, &(symbol, aliases, _): &Unit) -> bool {
    input.eq_ignore_ascii_case(symbol)
        || aliases
            .split('|')
            .any(|alias| input.eq_ignore_ascii_case(alias))
}

fn zero(symbol: &str) -> f64 {
    match symbol {
        "°F" => 32.0,
        "K" => 273.15,
        _ => 0.0,
    }
}

pub fn convert(text: &str) -> Answer {
    const EXAMPLE: &str = "请输入数值和单位，例如 10 km 转 m、32°F 转 °C。";
    let clean = normalize(text)?.to_ascii_lowercase();
    let mut rest = clean.as_str();
    let sign = if rest.starts_with('-') { -1.0 } else { 1.0 };
    rest = rest.strip_prefix(['+', '-']).unwrap_or(rest);
    let value = sign * number(&mut rest).map_err(|_| EXAMPLE)?;
    let units = rest.trim();
    let (source, dest) = [
        "->",
        "→",
        "换算成",
        "换成",
        "转换为",
        "转为",
        "转",
        "到",
        "等于",
        "=",
        "to",
    ]
    .iter()
    .find_map(|sep| units.split_once(sep))
    .or_else(|| units.split_once(char::is_whitespace))
    .map_or((units, None), |(a, b)| (a.trim(), Some(b.trim())));
    let (units, &(from, _, scale)) = UNITS
        .iter()
        .find_map(|&group| {
            group
                .iter()
                .find(|u| unit_matches(source, u))
                .map(|u| (group, u))
        })
        .ok_or(EXAMPLE)?;
    let &(to, _, target) = if let Some(dest) = dest {
        units
            .iter()
            .find(|u| unit_matches(dest, u))
            .ok_or("请检查目标单位是否与原单位同类。")?
    } else if from == "in" || from == units[0].0 {
        &units[1]
    } else {
        &units[0]
    };
    let base = (value - zero(from)) * scale;
    if units[0].0 == "°C" && base < -273.15 - 1e-10 {
        return Err("温度不能低于绝对零度。".into());
    }
    let result = base / target + zero(to);
    let result = if result.abs() < 1e-12 && zero(to) != 0.0 {
        0.0
    } else {
        result
    };
    Ok(format!("{} {to}", display(result)?))
}

const MAX_NOTE: usize = 4096;
const READ_ERROR: &str = "无法读取便笺，请检查本机文件。";
const SAVE_ERROR: &str = "无法保存便笺，请检查目录写入权限。";

fn validate_note(value: &str) -> Result<(), String> {
    if value.len() > 4 * MAX_NOTE || value.chars().count() > MAX_NOTE {
        return Err("这条便笺超过 4096 个字符。".into());
    }
    if value.chars().any(char::is_control) {
        return Err("便笺只支持单行文字。".into());
    }
    Ok(())
}

pub fn read_note(path: &Path) -> Answer {
    let mut value = String::new();
    match File::open(path) {
        Ok(file) => file
            .take((4 * MAX_NOTE + 1) as u64)
            .read_to_string(&mut value)
            .map_err(|_| READ_ERROR)?,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(value),
        Err(_) => return Err(READ_ERROR.into()),
    };
    validate_note(&value)?;
    Ok(value)
}

pub fn note(path: &Path, text: &str) -> Answer {
    validate_note(text)?;
    if text.is_empty() {
        match fs::remove_file(path) {
            Ok(()) => (),
            Err(e) if e.kind() == ErrorKind::NotFound => (),
            Err(_) => return Err("无法清空本机便笺。".into()),
        }
        return Ok(String::new());
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|_| SAVE_ERROR)?;
    }
    // Same-directory atomic replacement. Never open a pre-existing temporary
    // file for writing, and only remove a file this call created.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| SAVE_ERROR)?
        .as_nanos();
    let temp = path.with_file_name(format!(".note-{}-{stamp}.tmp", std::process::id()));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temp).map_err(|_| SAVE_ERROR)?;
    let written = file.write_all(text.as_bytes());
    drop(file);
    if written.and_then(|_| fs::rename(&temp, path)).is_err() {
        let _ = fs::remove_file(temp);
        return Err(SAVE_ERROR.into());
    }
    Ok(text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_precedence_and_validation() {
        for (text, expected) in [
            ("0.1+0.2", "0.3"),
            ("-2^2", "-4"),
            ("(-2)^2", "4"),
            ("2^3^2", "512"),
            ("1 - 2 - 3", "-4"),
            ("（128＋32）× 85% =", "136"),
            ("9 / 3 ÷ 2", "1.5"),
            ("-.5e1 * 2^-1", "-2.5"),
            ("5e-20 / 5", "1e-20"),
            ("８．１＋１．９", "10"),
        ] {
            assert_eq!(calculate(text).unwrap(), expected, "{text}");
        }
        for text in [
            "",
            "1/0",
            "a=10",
            "1+2)",
            "1 2",
            "2(3)",
            "1e309",
            "(-2)^.5",
            "1e200*1e200",
            "1^",
            "()",
            "1.2.3",
            "1e",
            "%",
            "中",
        ] {
            assert!(calculate(text).is_err(), "{text}");
        }
        assert!(calculate(&"-".repeat(512)).is_err());
        assert!(calculate(&"9".repeat(8192)).is_err());
    }

    #[test]
    fn unit_dimensions_and_offsets() {
        for (text, expected) in [
            ("1 英寸", "2.54 cm"),
            ("1.5km 到 米", "1500 m"),
            ("100 cm -> m", "1 m"),
            ("1公斤 斤", "2 斤"),
            ("-40 摄氏度 转 华氏度", "-40 °F"),
            ("32°F 转 °C", "0 °C"),
            ("0K", "-273.15 °C"),
            ("100℃", "212 °F"),
            ("1.5L to mL", "1500 mL"),
            ("1m²→亩", "0.0015 亩"),
            ("60 min", "3600 s"),
            ("36 km/h to m/s", "10 m/s"),
            ("1 MiB = KiB", "1024 KiB"),
            ("1GB转MB", "1000 MB"),
        ] {
            assert_eq!(convert(text).unwrap(), expected, "{text}");
        }
        for text in [
            "10",
            "1米转克",
            "32F 转",
            "1lb to kg to g",
            "1e500kg",
            "NaN秒",
            "-1 K",
            "1 2m",
        ] {
            assert!(convert(text).is_err(), "{text}");
        }
    }

    #[test]
    fn one_note_replaces_atomically_and_clears() {
        let dir = Path::new("target").join(format!("snapling-note-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("note.txt");
        assert_eq!(read_note(&path).unwrap(), "");
        let full = "📝".repeat(MAX_NOTE);
        assert_eq!(note(&path, &full).unwrap(), full);
        assert!(note(&path, &(full.clone() + "x")).is_err());
        assert!(note(&path, "line\nbreak").is_err());
        assert_eq!(read_note(&path).unwrap(), full);
        note(&path, "备忘").unwrap();
        assert_eq!(read_note(&path).unwrap(), "备忘");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        assert_eq!(note(&path, "").unwrap(), "");
        assert!(!path.exists());
        note(&path, "").unwrap();
        fs::remove_dir(&dir).unwrap();
    }
}
