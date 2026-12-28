//! Fictitious costs of units sold short, for the tests that need them.

use portfolio_core::domain::{Account, Amount, Currency, Income, IncomeId, IncomeKind, Payment};

use crate::common::{date, dec};

/// A cost in euros.
pub fn paid(account: &Account, kind: IncomeKind, day: &str, amount: &str) -> Income {
    let number = |text| Amount::new(dec(text)).unwrap();
    Income {
        id: IncomeId::random(),
        account: account.id,
        kind,
        date: date(day),
        payment: Payment::new(number(amount), number("0")).unwrap(),
        currency: Currency::Eur,
        note: None,
    }
}
