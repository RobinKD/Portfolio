//! What a notification says about an alert, without the page. The rules and the numbers are written
//! like in the page: `tests/app/notices.json` holds examples that both are tested with.

use portfolio_core::domain::{Alert, AlertRule, Currency, Side};
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};

/// Longer names and notes are cut: a notification shows a few lines.
const MAX_LENGTH: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    En,
    Fr,
}

/// Texts of the notifications of one check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notices {
    pub alerts: Vec<Notice>,
    /// For all of them together.
    pub group: &'static str,
    /// Instead of the others on a locked screen: it says nothing about the portfolio.
    pub hidden: &'static str,
}

impl Notices {
    pub(crate) fn new(alerts: Vec<Notice>, language: Language) -> Self {
        let (group, hidden) = match language {
            Language::En => ("Alerts reached", "An alert is reached"),
            Language::Fr => ("Alertes atteintes", "Une alerte est atteinte"),
        };
        Self {
            alerts,
            group,
            hidden,
        }
    }
}

/// An alert that fired.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notice {
    /// Of the alert.
    pub id: String,
    pub title: String,
    pub text: String,
}

impl Notice {
    /// `adjusted` is the threshold in units of today, if splits changed it.
    #[must_use]
    pub fn new(
        alert: &Alert,
        asset: Option<&str>,
        adjusted: Option<Decimal>,
        value: Decimal,
        language: Language,
    ) -> Self {
        let threshold = adjusted.unwrap_or_else(|| alert.rule.threshold());
        let rule = rule_text(&alert.rule, threshold, language);
        let (colon, reached) = match language {
            Language::En => (":", "Reached"),
            Language::Fr => (" :", "Atteinte"),
        };
        let value = value_text(&alert.rule, threshold, value, language);
        let mut text = format!("{reached}{colon} {value}");
        if let Some(note) = &alert.note {
            text = format!("{text}\n{}", cut(note));
        }
        Self {
            id: alert.id.to_string(),
            title: match asset {
                Some(asset) => format!("{}{colon} {rule}", cut(asset)),
                None => rule,
            },
            text,
        }
    }
}

fn cut(text: &str) -> String {
    text.chars().take(MAX_LENGTH).collect()
}

fn rule_text(rule: &AlertRule, threshold: Decimal, language: Language) -> String {
    use Language::{En, Fr};
    use Side::{Above, Below};
    let shown = match rule.currency() {
        Some(currency) => money(threshold, currency, language),
        None => percent(&decimal(threshold, 0, language), language),
    };
    let (before, after) = match (rule, rule.side(), language) {
        (AlertRule::Price { .. }, Above, En) => ("price at or above ", ""),
        (AlertRule::Price { .. }, Below, En) => ("price at or below ", ""),
        (AlertRule::Price { .. }, Above, Fr) => ("cours de ", " ou plus"),
        (AlertRule::Price { .. }, Below, Fr) => ("cours de ", " ou moins"),
        (AlertRule::DayChange { .. }, Above, En) => ("up ", " or more in a day"),
        (AlertRule::DayChange { .. }, Below, En) => ("down ", " or more in a day"),
        (AlertRule::DayChange { .. }, Above, Fr) => ("hausse du jour de ", " ou plus"),
        (AlertRule::DayChange { .. }, Below, Fr) => ("baisse du jour de ", " ou plus"),
        (AlertRule::Gain { .. }, Above, En) => ("gain of ", " or more since purchase"),
        (AlertRule::Gain { .. }, Below, En) => ("loss of ", " or more since purchase"),
        (AlertRule::Gain { .. }, Above, Fr) => ("gain depuis l’achat de ", " ou plus"),
        (AlertRule::Gain { .. }, Below, Fr) => ("perte depuis l’achat de ", " ou plus"),
        (AlertRule::Value { .. }, Above, En) => ("Portfolio worth ", " or more"),
        (AlertRule::Value { .. }, Below, En) => ("Portfolio worth ", " or less"),
        (AlertRule::Value { .. }, Above, Fr) => ("Portefeuille d’une valeur de ", " ou plus"),
        (AlertRule::Value { .. }, Below, Fr) => ("Portefeuille d’une valeur de ", " ou moins"),
    };
    format!("{before}{shown}{after}")
}

/// What the alert looks at: a price with every digit, and otherwise as many digits as the threshold,
/// without ever seeming to be on its other side.
fn value_text(rule: &AlertRule, threshold: Decimal, value: Decimal, language: Language) -> String {
    if let AlertRule::Price { threshold, .. } = rule {
        return money(value, threshold.currency, language);
    }
    let rounding = match rule.side() {
        Side::Above => RoundingStrategy::ToNegativeInfinity,
        Side::Below => RoundingStrategy::ToPositiveInfinity,
    };
    let digits = threshold.normalize().scale().max(2);
    let value = value.round_dp_with_strategy(digits, rounding);
    if let Some(currency) = rule.currency() {
        return money(value, currency, language);
    }
    let sign = if value > Decimal::ZERO { "+" } else { "" };
    percent(&format!("{sign}{}", decimal(value, 2, language)), language)
}

fn percent(number: &str, language: Language) -> String {
    match language {
        Language::En => format!("{number}%"),
        Language::Fr => format!("{number}\u{a0}%"),
    }
}

/// An amount, which is never below zero here.
fn money(value: Decimal, currency: Currency, language: Language) -> String {
    let symbol = match currency {
        Currency::Eur => "€",
        Currency::Usd => "$",
    };
    let number = decimal(value, 2, language);
    match language {
        Language::En => format!("{symbol}{number}"),
        Language::Fr => format!("{number}\u{a0}{symbol}"),
    }
}

/// Every digit, with zeros up to `least` of them after the separator.
fn decimal(value: Decimal, least: u32, language: Language) -> String {
    let (thousands, separator) = match language {
        Language::En => (',', '.'),
        Language::Fr => ('\u{202f}', ','),
    };
    let mut value = value.normalize();
    if value.scale() < least {
        value.rescale(least);
    }
    let text = value.abs().to_string();
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let mut shown = String::new();
    if value < Decimal::ZERO {
        shown.push('-');
    }
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            shown.push(thousands);
        }
        shown.push(digit);
    }
    if !fraction.is_empty() {
        shown.push(separator);
        shown.push_str(fraction);
    }
    shown
}
