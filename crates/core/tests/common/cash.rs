//! Fictitious known balances, deposits and withdrawals, for the tests that need them.

use portfolio_core::domain::{Account, CashEntry, CashEntryId, CashKind, Currency};

use crate::common::{date, dec};

/// The kind by its code. The amount is a number and its currency, such as `100 EUR`.
pub fn cash(account: &Account, kind: &str, day: &str, amount: &str) -> CashEntry {
    let (number, currency) = amount.split_once(' ').unwrap();
    CashEntry {
        id: CashEntryId::random(),
        account: account.id,
        kind: CashKind::from_code(kind, dec(number)).unwrap().unwrap(),
        date: date(day),
        currency: Currency::from_code(currency).unwrap(),
        note: None,
    }
}
