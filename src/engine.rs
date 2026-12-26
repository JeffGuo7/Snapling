//! Infer the translation direction without loading a model or sending data.
pub fn direction(s: &str) -> &'static str {
    let han = s
        .chars()
        .filter(|c| matches!(c, '\u{3400}'..='\u{9fff}'))
        .count();
    let latin = s.chars().filter(|c| c.is_ascii_alphabetic()).count();
    if han > 0 && han * 5 >= latin {
        "zh-en"
    } else {
        "en-zh"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language() {
        assert_eq!(direction("便携版 Windows 软件"), "zh-en");
        assert_eq!(direction("Middle mouse button"), "en-zh");
        assert_eq!(direction("轻划"), "zh-en");
        assert_eq!(direction("File\nOpen\nSave"), "en-zh");
    }
}
