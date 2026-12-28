//! Fictitious alerts for the tests that need them.

use portfolio_core::domain::{
    Alert, AlertId, AlertRule, Asset, Currency, Percent, PriceThreshold, Side, Sum,
};

use crate::common::{date, dec};

pub fn alert(rule: AlertRule) -> Alert {
    Alert {
        id: AlertId::random(),
        rule,
        paused: false,
        note: None,
    }
}

/// A price entered on this day.
pub fn price_rule(asset: &Asset, side: Side, price: &str, day: &str) -> AlertRule {
    AlertRule::Price {
        asset: asset.id,
        side,
        threshold: PriceThreshold {
            price: Sum::new(dec(price)).unwrap(),
            currency: asset.currency,
            entered_on: date(day),
        },
    }
}

pub fn day_rule(asset: &Asset, side: Side, percent: &str) -> AlertRule {
    AlertRule::DayChange {
        asset: asset.id,
        side,
        percent: Percent::new(dec(percent)).unwrap(),
    }
}

pub fn gain_rule(asset: &Asset, side: Side, percent: &str) -> AlertRule {
    AlertRule::Gain {
        asset: asset.id,
        side,
        percent: Percent::new(dec(percent)).unwrap(),
    }
}

pub fn value_rule(side: Side, amount: &str, currency: Currency) -> AlertRule {
    AlertRule::Value {
        side,
        amount: Sum::new(dec(amount)).unwrap(),
        currency,
    }
}
