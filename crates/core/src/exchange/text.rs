//! Text cells: made safe to show when they come from a file, and to open when they go to one.

/// Starts of a cell that a spreadsheet takes for a formula, also in their wide forms.
const FORMULA: [char; 11] = [
    '=', '+', '-', '@', '\t', '\r', '\n', '\u{ff1d}', '\u{ff0b}', '\u{ff0d}', '\u{ff20}',
];
const GUARD: char = '\'';

/// Text in one line, without what would hide or rearrange what is around it.
pub(super) fn one_line(text: &str) -> String {
    one_line_with(text, &[])
}

/// Like [`one_line`], but keeps some of the hidden characters.
pub(super) fn one_line_with(text: &str, kept: &[char]) -> String {
    let visible: String = text
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| kept.contains(c) || !is_hidden(*c))
        .collect();
    visible.trim().to_owned()
}

/// Like [`one_line`], but a note can have several.
pub(super) fn lines(text: &str) -> String {
    let lines: Vec<_> = text.lines().map(one_line).collect();
    lines.join("\n").trim().to_owned()
}

/// Puts an apostrophe before a text that a spreadsheet would run. [`unguard`] takes it away, so a
/// text that already starts like a guarded one gets one more.
pub(super) fn guard(text: &str) -> String {
    if is_formula(text) {
        format!("{GUARD}{text}")
    } else {
        text.to_owned()
    }
}

pub(super) fn unguard(text: &str) -> &str {
    match text.strip_prefix(GUARD) {
        Some(rest) if is_formula(rest) => rest,
        _ => text,
    }
}

fn is_formula(text: &str) -> bool {
    text.trim_start_matches(GUARD).starts_with(FORMULA)
}

/// Control characters, and those that take no place or change the direction of the text: the same
/// as for the texts of a source, in `portfolio-market`.
pub(crate) fn is_hidden(c: char) -> bool {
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
    fn hidden_characters_go_and_notes_keep_their_lines() {
        assert_eq!(
            one_line(" Caf\u{e9}\r\n\u{202e}Fund\u{200b} "),
            "Caf\u{e9}  Fund"
        );
        assert_eq!(one_line("\u{feff}\0"), "");
        assert_eq!(lines("\n first\u{7} \r\nsecond\t.\n"), "first\nsecond .");
    }

    #[test]
    fn a_guarded_text_comes_back_as_it_was() {
        for (text, guarded) in [
            ("=1+1", "'=1+1"),
            ("-5", "'-5"),
            ("@name", "'@name"),
            ("\ttab", "'\ttab"),
            ("\u{ff1d}1", "'\u{ff1d}1"),
            ("'=1", "''=1"),
            ("''+", "'''+"),
            ("'quoted'", "'quoted'"),
            ("a=1", "a=1"),
            ("", ""),
        ] {
            assert_eq!(guard(text), guarded);
            assert_eq!(unguard(guarded), text);
        }
    }
}
