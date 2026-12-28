//! Fictitious short sales and what they cost, for the tests that need them.

use portfolio_core::domain::{
    Account, Amount, Asset, Currency, Income, IncomeId, IncomeKind, Payment, Transaction,
    TransactionKind,
};

use crate::common::{buy, date, dec};

pub fn short_sell(
    account: &Account,
    asset: &Asset,
    day: &str,
    quantity: &str,
    price: &str,
) -> Transaction {
    Transaction {
        kind: TransactionKind::ShortSell,
        ..buy(account, asset, day, quantity, price)
    }
}

pub fn buy_back(
    account: &Account,
    asset: &Asset,
    day: &str,
    quantity: &str,
    price: &str,
) -> Transaction {
    Transaction {
        kind: TransactionKind::BuyBack,
        ..buy(account, asset, day, quantity, price)
    }
}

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
