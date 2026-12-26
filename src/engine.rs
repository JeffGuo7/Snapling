//! Script heuristics are local. A manual translation target always wins.
use crate::locale::{
    self,
    Language::{self, *},
};

pub fn detect(text: &str) -> Language {
    let (mut han, mut latin, mut kana, mut hangul) = (0, 0, 0, 0);
    for ch in text.chars() {
        match ch {
            '\u{3041}'..='\u{3096}' | '\u{30a1}'..='\u{30fa}' | '\u{ff66}'..='\u{ff9d}' => {
                kana += 1
            }
            '\u{ac00}'..='\u{d7af}' | '\u{1100}'..='\u{11ff}' | '\u{3130}'..='\u{318f}' => {
                hangul += 1
            }
            '\u{3400}'..='\u{9fff}' | '\u{20000}'..='\u{323af}' => han += 1,
            'a'..='z' | 'A'..='Z' => latin += 1,
            _ => {}
        }
    }
    if kana > 0 && kana >= hangul && (kana + han) * 5 >= latin {
        Ja
    } else if hangul > 0 && (hangul + han) * 5 >= latin {
        Ko
    } else if han > 0 && han * 5 >= latin {
        Zh
    } else {
        En
    }
}
pub fn direction(text: &str) -> (Language, Language) {
    let from = detect(text);
    (from, locale::prefs().destination(from))
}
pub fn label(text: &str) -> String {
    let (from, to) = direction(text);
    if from == to {
        format!("→ {}", to.name())
    } else {
        format!("{} → {}", from.name(), to.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language() {
        assert_eq!(direction("新しいファイルを作成"), (Ja, Zh));
        assert_eq!(direction("파일 열기"), (Ko, Zh));
        assert_eq!(detect("ﾆﾎﾝｺﾞ"), Ja);
        assert_eq!(detect("かな漢字转换"), Ja);
        assert_eq!(detect("Windows 설정"), Ko);
        assert_eq!(direction("便携版 Windows 软件"), (Zh, En));
        assert_eq!(direction("Middle mouse button"), (En, Zh));
        assert_eq!(direction("轻划"), (Zh, En));
        assert_eq!(direction("File\nOpen\nSave"), (En, Zh));
    }
}
