//! Fictitious entities shared by the integration tests.

use std::{cell::Cell, num::NonZeroU32};

use jiff::{Timestamp, civil::Date};
use portfolio_core::{
    Clock, Store,
    domain::{
        Account, AccountId, Amount, Asset, AssetId, AssetKind, Currency, ExchangeRate, Name,
        Origin, PricePoint, Quantity, Rate, Split, Transaction, TransactionId, TransactionKind,
    },
};
use rust_decimal::Decimal;

/// Clock that starts at 2024-01-01T00:00:01Z and advances one second per call.
pub fn clock() -> Clock {
    let seconds = Cell::new(1_704_067_200);
    Box::new(move || {
        seconds.set(seconds.get() + 1);
        Timestamp::from_second(seconds.get()).unwrap()
    })
}

pub fn date(text: &str) -> Date {
    text.parse().unwrap()
}

pub fn dec(text: &str) -> Decimal {
    text.parse().unwrap()
}

pub fn account(name: &str) -> Account {
    Account {
        id: AccountId::random(),
        name: Name::new(name).unwrap(),
        currency: Currency::Eur,
    }
}

pub fn asset(name: &str, currency: Currency) -> Asset {
    Asset {
        id: AssetId::random(),
        name: Name::new(name).unwrap(),
        symbol: Some(Name::new("TEST").unwrap()),
        kind: AssetKind::Etf,
        currency,
    }
}

pub fn buy(
    account: &Account,
    asset: &Asset,
    day: &str,
    quantity: &str,
    price: &str,
) -> Transaction {
    Transaction {
        id: TransactionId::random(),
        account: account.id,
        asset: asset.id,
        kind: TransactionKind::Buy,
        date: date(day),
        time: None,
        quantity: Quantity::new(dec(quantity)).unwrap(),
        unit_price: Amount::new(dec(price)).unwrap(),
        price_currency: asset.currency,
        fee: Amount::new(dec("0")).unwrap(),
        fee_currency: asset.currency,
        note: None,
    }
}

pub fn sell(
    account: &Account,
    asset: &Asset,
    day: &str,
    quantity: &str,
    price: &str,
) -> Transaction {
    Transaction {
        kind: TransactionKind::Sell,
        ..buy(account, asset, day, quantity, price)
    }
}

pub fn split(asset: &Asset, day: &str, numerator: u32, denominator: u32) -> Split {
    Split {
        asset: asset.id,
        date: date(day),
        numerator: NonZeroU32::new(numerator).unwrap(),
        denominator: NonZeroU32::new(denominator).unwrap(),
    }
}

pub fn price(asset: &Asset, day: &str, price: &str) -> PricePoint {
    PricePoint {
        asset: asset.id,
        date: date(day),
        price: Amount::new(dec(price)).unwrap(),
        origin: Origin::Manual,
    }
}

pub fn rate(day: &str, usd_per_eur: &str) -> ExchangeRate {
    ExchangeRate {
        date: date(day),
        usd_per_eur: Rate::new(dec(usd_per_eur)).unwrap(),
        origin: Origin::Manual,
    }
}

/// Adds an account and an asset to the store.
pub fn add_holding(store: &mut Store, currency: Currency) -> (Account, Asset) {
    let (account, asset) = (account("Broker"), asset("Share", currency));
    store.add_account(&account).unwrap();
    store.add_asset(&asset).unwrap();
    (account, asset)
}
