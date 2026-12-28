//! Fictitious dividends and interest, for the tests that need them.

use portfolio_core::domain::{
    Account, Amount, Asset, Currency, Income, IncomeId, IncomeKind, Payment,
};

use crate::common::{date, dec};

/// A dividend of this gross amount and tax, in the currency of the asset.
pub fn dividend(account: &Account, asset: &Asset, day: &str, gross: &str, tax: &str) -> Income {
    Income {
        kind: IncomeKind::Dividend(asset.id),
        currency: asset.currency,
        ..interest(account, day, gross, tax)
    }
}

/// Interest of the account alone, in euros.
pub fn interest(account: &Account, day: &str, gross: &str, tax: &str) -> Income {
    let amount = |text| Amount::new(dec(text)).unwrap();
    Income {
        id: IncomeId::random(),
        account: account.id,
        kind: IncomeKind::Interest(None),
        date: date(day),
        payment: Payment::new(amount(gross), amount(tax)).unwrap(),
        currency: Currency::Eur,
        note: None,
    }
}
