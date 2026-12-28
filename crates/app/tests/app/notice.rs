//! Texts of the notifications. The interface has the same examples in `ui/tests/background.test.ts`.

use portfolio_app::{Language, Notice};
use portfolio_core::domain::{
    Alert, AlertId, AlertRule, AssetId, Currency, Percent, PriceThreshold, Side, Sum,
};
use rust_decimal::Decimal;
use serde::Deserialize;

#[derive(Deserialize)]
struct Example {
    language: Language,
    rule: Rule,
    adjusted: Option<String>,
    value: String,
    title: String,
    shown: String,
}

#[derive(Deserialize)]
struct Rule {
    kind: String,
    side: String,
    threshold: String,
    currency: Option<String>,
}

fn decimal(text: &str) -> Decimal {
    text.parse().unwrap()
}

impl Rule {
    fn read(&self) -> AlertRule {
        let asset = AssetId::random();
        let side = Side::from_code(&self.side).unwrap();
        let threshold = decimal(&self.threshold);
        let currency = || Currency::from_code(self.currency.as_deref().unwrap()).unwrap();
        let percent = || Percent::new(threshold).unwrap();
        match self.kind.as_str() {
            "price" => AlertRule::Price {
                asset,
                side,
                threshold: PriceThreshold {
                    price: Sum::new(threshold).unwrap(),
                    currency: currency(),
                    entered_on: "2025-03-31".parse().unwrap(),
                },
            },
            "day_change" => AlertRule::DayChange {
                asset,
                side,
                percent: percent(),
            },
            "gain" => AlertRule::Gain {
                asset,
                side,
                percent: percent(),
            },
            _ => AlertRule::Value {
                side,
                amount: Sum::new(threshold).unwrap(),
                currency: currency(),
            },
        }
    }
}

#[test]
fn an_alert_is_told_with_the_words_and_numbers_of_the_page() {
    let examples: Vec<Example> = serde_json::from_str(include_str!("notices.json")).unwrap();
    assert_eq!(examples.len(), 16);
    for example in examples {
        let mut alert = Alert {
            id: AlertId::random(),
            rule: example.rule.read(),
            paused: false,
            note: None,
        };
        let asset = alert.rule.asset().map(|_| "World");
        let adjusted = example.adjusted.as_deref().map(decimal);
        let told = |alert: &Alert| {
            let value = decimal(&example.value);
            Notice::new(alert, asset, adjusted, value, example.language)
        };
        let expected = match example.language {
            Language::En => format!("Reached: {}", example.shown),
            Language::Fr => format!("Atteinte : {}", example.shown),
        };
        assert_eq!(told(&alert).title, example.title);
        assert_eq!(told(&alert).text, expected);
        assert_eq!(told(&alert).id, alert.id.to_string());
        alert.note = Some("é".repeat(300));
        let expected = format!("{expected}\n{}", "é".repeat(200));
        assert_eq!(told(&alert).text, expected);
    }
}
