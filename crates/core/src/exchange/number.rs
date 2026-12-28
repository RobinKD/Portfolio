//! Numbers as banks, brokers and spreadsheets write them.

use rust_decimal::Decimal;

use super::Detected;
use crate::domain::{Currency, code_enum};

code_enum!(
    /// What separates the whole part of a number from its decimals.
    DecimalSign {
        Point = "point",
        Comma = "comma",
    }
);

impl DecimalSign {
    const fn char(self) -> char {
        match self {
            Self::Point => '.',
            Self::Comma => ',',
        }
    }

    const fn other(self) -> Self {
        match self {
            Self::Point => Self::Comma,
            Self::Comma => Self::Point,
        }
    }

    /// What the numbers of a column show about it. Cells that are no numbers count for nothing.
    pub fn detect<'a>(cells: impl Iterator<Item = &'a str>) -> Detected<Self> {
        let signs = [Self::Point, Self::Comma];
        let readings = cells.filter_map(|cell| {
            let number = WrittenNumber::new(cell)?;
            let [point, comma] = signs.map(|sign| number.read(sign));
            // 12 is the same in both, unlike 1,234.
            (point != comma).then_some((point.is_some(), comma.is_some()))
        });
        Detected::of(readings, signs)
    }
}

/// Longest number to look at: more digits are refused anyway.
const MAX_LENGTH: usize = 100;
/// The longest first, because one contains another.
const CURRENCIES: [(&str, Currency); 6] = [
    ("US$", Currency::Usd),
    ("$US", Currency::Usd),
    ("EUR", Currency::Eur),
    ("USD", Currency::Usd),
    ("\u{20ac}", Currency::Eur),
    ("$", Currency::Usd),
];

/// A cell that starts and ends like a number, with its sign and its currency taken off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenNumber {
    digits: String,
    negative: bool,
    pub currency: Option<Currency>,
}

impl WrittenNumber {
    /// `None` if there is anything else than one number, one sign and one currency. Parentheses
    /// are a minus sign, as in accounting.
    #[must_use]
    pub fn new(cell: &str) -> Option<Self> {
        if cell.len() > MAX_LENGTH {
            return None;
        }
        let mut rest = cell.trim();
        let (mut negative, mut currency) = (None, None);
        loop {
            if let Some((after, sign)) = strip_sign(rest) {
                if negative.replace(sign).is_some() {
                    return None;
                }
                rest = after.trim();
            } else if let Some((after, code)) = strip_currency(rest) {
                if currency.replace(code).is_some() {
                    return None;
                }
                rest = after.trim();
            } else {
                break;
            }
        }
        let is_number = rest.starts_with(|c: char| c.is_ascii_digit() || c == '.' || c == ',')
            && rest.contains(|c: char| c.is_ascii_digit());
        is_number.then(|| Self {
            digits: rest.to_owned(),
            negative: negative.unwrap_or(false),
            currency,
        })
    }

    /// The exact value, with this decimal sign. `None` if it cannot be written like that: thousands
    /// have three digits each, and at most 28 digits are kept.
    #[must_use]
    pub fn read(&self, sign: DecimalSign) -> Option<Decimal> {
        let (number, exponent) = match self.digits.split_once(['e', 'E']) {
            Some((number, exponent)) => (number, Some(exponent.parse::<i8>().ok()?)),
            None => (self.digits.as_str(), None),
        };
        let (whole, fraction) = number.split_once(sign.char()).unwrap_or((number, ""));
        if !fraction.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let whole = ungrouped(whole, sign.other().char())?;
        let whole = if whole.is_empty() { "0" } else { &whole };
        let point = if fraction.is_empty() { "" } else { "." };
        let mut value = Decimal::from_str_exact(&format!("{whole}{point}{fraction}")).ok()?;
        if let Some(exponent) = exponent {
            value = Decimal::from_scientific(&format!("{value}e{exponent}")).ok()?;
        }
        Some(if self.negative { -value } else { value })
    }
}

fn strip_sign(text: &str) -> Option<(&str, bool)> {
    let minus = ['-', '\u{2212}'];
    if let Some(inner) = text.strip_prefix('(') {
        return Some((inner.strip_suffix(')')?, true));
    }
    let stripped = text.strip_prefix(minus).or(text.strip_suffix(minus));
    stripped
        .map(|rest| (rest, true))
        .or_else(|| text.strip_prefix('+').map(|rest| (rest, false)))
}

fn strip_currency(text: &str) -> Option<(&str, Currency)> {
    CURRENCIES.into_iter().find_map(|(code, currency)| {
        let split = text.len().checked_sub(code.len())?;
        if let Some(start) = text.get(..code.len())
            && start.eq_ignore_ascii_case(code)
        {
            return Some((text.get(code.len()..)?, currency));
        }
        let is_end = text.get(split..)?.eq_ignore_ascii_case(code);
        is_end.then_some((text.get(..split)?, currency))
    })
}

/// The digits of a whole number without what separates its thousands. `None` if the groups are not
/// those of thousands.
fn ungrouped(whole: &str, other_sign: char) -> Option<String> {
    let is_space = |c: char| c.is_whitespace() || c == '\'' || c == '\u{2019}';
    let Some(separator) = whole.chars().find(|c| !c.is_ascii_digit()) else {
        return Some(whole.to_owned());
    };
    if separator != other_sign && !is_space(separator) {
        return None;
    }
    let mut groups = whole.split(separator);
    let first = groups.next()?;
    let is_digits = |group: &str| group.chars().all(|c| c.is_ascii_digit());
    let grouped = (1..=3).contains(&first.len())
        && !first.starts_with('0')
        && is_digits(first)
        && groups.all(|group| group.len() == 3 && is_digits(group));
    grouped.then(|| whole.split(separator).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str, sign: DecimalSign) -> Option<String> {
        let value = WrittenNumber::new(text)?.read(sign)?;
        Some(value.to_string())
    }

    #[test]
    fn reads_the_numbers_of_both_languages() {
        for (text, point, comma) in [
            ("12", Some("12"), Some("12")),
            ("1234.50", Some("1234.50"), None),
            ("1234,50", None, Some("1234.50")),
            ("200 000", Some("200000"), Some("200000")),
            ("1\u{202f}234\u{a0}567,8", None, None),
            ("1\u{202f}234\u{202f}567,8", None, Some("1234567.8")),
            ("1'234.5", Some("1234.5"), None),
            ("1,234", Some("1234"), Some("1.234")),
            ("1.234", Some("1.234"), Some("1234")),
            ("1.234.567", None, Some("1234567")),
            ("1,234.56", Some("1234.56"), None),
            ("1.234,56", None, Some("1234.56")),
            ("0,123", None, Some("0.123")),
            (".5", Some("0.5"), None),
            ("5,", None, Some("5")),
            ("-12", Some("-12"), Some("-12")),
            ("12-", Some("-12"), Some("-12")),
            ("\u{2212}3", Some("-3"), Some("-3")),
            ("(1 000)", Some("-1000"), Some("-1000")),
            ("+7", Some("7"), Some("7")),
            ("1.5E-05", Some("0.000015"), None),
            ("1,5e3", None, Some("1500")),
            ("\u{20ac} 12.5", Some("12.5"), None),
            ("- $12.5", Some("-12.5"), None),
            ("1 234,50 \u{20ac}", None, Some("1234.50")),
            ("12 eur", Some("12"), Some("12")),
        ] {
            assert_eq!(read(text, DecimalSign::Point).as_deref(), point, "{text}");
            assert_eq!(read(text, DecimalSign::Comma).as_deref(), comma, "{text}");
        }
        let written = WrittenNumber::new("US$ 5").unwrap();
        assert_eq!(written.currency, Some(Currency::Usd));
    }

    #[test]
    fn refuses_what_is_no_exact_number() {
        for text in [
            "",
            " ",
            "-",
            "abc",
            "12 %",
            "1 2",
            "12 34",
            "1..2",
            "--1",
            "-(1)",
            "(1",
            "1)",
            "\u{20ac}5\u{20ac}",
            "1e999",
            "1e-40",
            "12.03.2024",
            "1/2",
            "NaN",
            "0x10",
            "\u{661}",
            "1.23456789012345678901234567890123",
            "99999999999999999999999999999999",
            "1 £",
        ] {
            for sign in [DecimalSign::Point, DecimalSign::Comma] {
                assert_eq!(read(text, sign), None, "{text:?}");
            }
        }
        assert_eq!(WrittenNumber::new(&"1".repeat(101)), None);
    }

    #[test]
    fn asks_only_when_the_cells_do_not_tell() {
        let detect = |cells: &[&str]| DecimalSign::detect(cells.iter().copied());
        assert_eq!(detect(&["12", "", "Total"]), Detected::Irrelevant);
        assert_eq!(detect(&["1,234", "7"]), Detected::Ambiguous);
        assert_eq!(
            detect(&["1,234", "1,5"]),
            Detected::Sure(DecimalSign::Comma)
        );
        assert_eq!(
            detect(&["1,234", "1,234.5"]),
            Detected::Sure(DecimalSign::Point)
        );
        assert_eq!(detect(&["1,5", "1.5"]), Detected::Ambiguous);
    }
}
