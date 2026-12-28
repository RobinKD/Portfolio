//! Fictitious short sales and what they cost, for the tests that need them.

use portfolio_core::domain::{Account, Asset, Transaction, TransactionKind};

use crate::common::buy;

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
