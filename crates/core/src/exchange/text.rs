//! Text cells of a file.

/// Starts of a cell that a spreadsheet takes for a formula, also in their wide forms.
const FORMULA: [char; 11] = [
    '=', '+', '-', '@', '\t', '\r', '\n', '\u{ff1d}', '\u{ff0b}', '\u{ff0d}', '\u{ff20}',
];
const GUARD: char = '\'';

/// Puts an apostrophe before a text that a spreadsheet would run. A text
/// that already starts like that gets one more, so that taking one away always gives it back.
pub(super) fn guard(text: &str) -> String {
    if is_formula(text) {
        format!("{GUARD}{text}")
    } else {
        text.to_owned()
    }
}

fn is_formula(text: &str) -> bool {
    text.trim_start_matches(GUARD).starts_with(FORMULA)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spreadsheet_does_not_run_a_guarded_text() {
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
        }
    }
}
