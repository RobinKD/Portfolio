//! Text from an answer, made safe to show: a source must not be able to hide or rearrange what is
//! around it, or to fill the screen.

/// Longer than the name of any fund.
const MAX_NAME: usize = 120;
/// Longer than any symbol, identifier, exchange or currency.
const MAX_CODE: usize = 64;

/// A name in one line, cut if it is too long. `None` if nothing is left.
pub(crate) fn name(text: &str) -> Option<String> {
    let visible: String = text
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|&c| !is_hidden(c))
        .take(MAX_NAME)
        .collect();
    let trimmed = visible.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

/// A symbol or another code, which means something else once it is changed: all of it or nothing.
pub(crate) fn code(text: &str) -> Option<String> {
    let is_code = !text.is_empty()
        && text.chars().take(MAX_CODE + 1).count() <= MAX_CODE
        && text.trim() == text
        && !text.contains(is_hidden);
    is_code.then(|| text.to_owned())
}

/// Control characters, and those that take no place or change the direction of the text.
fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{ad}'
                | '\u{61c}'
                | '\u{180e}'
                | '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{feff}'
                | '\u{fff9}'..='\u{fffb}'
                | '\u{e0000}'..='\u{e007f}'
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_characters_and_endless_texts_are_not_shown() {
        assert_eq!(
            name(" Caf\u{e9}\n\u{202e}Fund\u{200b} ").unwrap(),
            "Caf\u{e9} Fund"
        );
        assert_eq!(name("\u{200f}\0 "), None);
        assert_eq!(name(&"x".repeat(1000)).unwrap().len(), MAX_NAME);
        assert_eq!(code("BRK-B").unwrap(), "BRK-B");
        for bad in ["", " A", "A\u{202e}B", "A\nB", &"x".repeat(65)] {
            assert_eq!(code(bad), None, "{bad:?}");
        }
    }
}
