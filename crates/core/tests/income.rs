//! Dividends and interest: what they change in the results, computed by hand.
#![cfg(test)]

mod common;
#[path = "common/received.rs"]
mod received;

use common::{add_holding, asset, buy, clock, date, dec, price, rate, sell, split};
use portfolio_core::{
    Error, Missing, Performance, Period, Scope, Store,
    domain::{Account, AccountId, Amount, Asset, AssetId, Currency, Income, IncomeKind, Payment},
};
use received::{dividend, interest};
use rust_decimal::Decimal;

const START: &str = "2024-01-01";
const END: &str = "2024-01-10";

/// 10 units bought for 1000 on the first day, worth 1100 on the last one.
fn held(currency: Currency) -> (Store, Account, Asset) {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, asset) = add_holding(&mut store, currency);
    let purchase = buy(&account, &asset, START, "10", "100");
    store.add_transaction(&purchase).unwrap();
    for (day, value) in [(START, "100"), (END, "110")] {
        store.set_price(&price(&asset, day, value)).unwrap();
    }
    (store, account, asset)
}

fn result(store: &Store, scope: Scope, start: &str, end: &str) -> Performance {
    let period = Period::new(date(start), date(end)).unwrap();
    store.performance(scope, period, Currency::Eur).unwrap()
}

/// Income, tax, net gain and return.
fn figures(result: &Performance) -> [Option<Decimal>; 4] {
    let percent = result.return_percent;
    [
        Some(result.income),
        Some(result.income_tax),
        Some(result.net_gain),
        percent,
    ]
    .map(|figure| figure.map(|figure| figure.normalize()))
}

fn row(figures: [&str; 4]) -> [Option<Decimal>; 4] {
    figures.map(|figure| figure.parse().ok())
}

#[test]
fn a_payment_has_a_gross_amount_and_no_more_tax_than_that() {
    let payment = |gross, tax| {
        Payment::new(
            Amount::new(dec(gross)).unwrap(),
            Amount::new(dec(tax)).unwrap(),
        )
    };
    assert!(payment("0.01", "0.01").is_ok());
    assert!(matches!(payment("0", "0"), Err(Error::NotPositive(_))));
    assert!(matches!(payment("1", "1.01"), Err(Error::TaxAboveGross)));
}

#[test]
fn a_dividend_in_dollars_counts_with_the_rate_of_its_day() {
    let (mut store, account, asset) = held(Currency::Usd);
    for (day, value) in [(START, "1"), ("2024-01-05", "1.25"), (END, "1.1")] {
        store.set_exchange_rate(&rate(day, value)).unwrap();
    }
    let paid = dividend(&account, &asset, "2024-01-06", "50", "7.50");
    store.add_income(&paid).unwrap();
    // 42.50 / 1.25 and 7.50 / 1.25; the value and the cost are both 1000.
    for scope in [
        Scope::Portfolio,
        Scope::Account(account.id),
        Scope::Asset(asset.id),
        Scope::Holding(account.id, asset.id),
    ] {
        let result = result(&store, scope, START, END);
        assert_eq!(figures(&result), row(["34", "6", "34", "3.4"]));
        assert_eq!(result.invested_capital, dec("1000"));
        assert_eq!(result.average_invested_capital, Some(dec("1000")));
        let gains = result.realised_gain + result.unrealised_gain;
        assert_eq!(gains - result.fees + result.income, result.net_gain);
    }
    // The day before, and from the day after, there is nothing.
    let before = result(&store, Scope::Portfolio, START, "2024-01-05");
    let after = result(&store, Scope::Portfolio, "2024-01-07", END);
    assert!(before.income.is_zero() && after.income.is_zero());
    let day = result(&store, Scope::Portfolio, "2024-01-06", "2024-01-06");
    assert_eq!(day.income, dec("34"));
}

#[test]
fn a_dividend_paid_after_the_sale_still_counts() {
    let (mut store, account, asset) = held(Currency::Eur);
    store.set_split(&split(&asset, "2024-01-03", 2, 1)).unwrap();
    let sale = sell(&account, &asset, "2024-01-04", "20", "55");
    store.add_transaction(&sale).unwrap();
    let paid = dividend(&account, &asset, "2024-01-08", "20", "0");
    store.add_income(&paid).unwrap();
    // 100 of the sale and 20, on 1000 during 4 days.
    let whole = result(&store, Scope::Portfolio, START, END);
    assert_eq!(figures(&whole), row(["20", "0", "120", "12"]));
    // Nothing was invested in this period: no return can be told.
    let later = result(&store, Scope::Portfolio, "2024-01-05", END);
    assert_eq!(figures(&later), row(["20", "0", "20", "none"]));
}

#[test]
fn interest_belongs_to_its_account() {
    let (mut store, account, asset) = held(Currency::Eur);
    let savings = common::account("Savings");
    store.add_account(&savings).unwrap();
    let mut of_asset = interest(&account, "2024-01-03", "5", "1");
    of_asset.kind = IncomeKind::Interest(Some(asset.id));
    for income in [
        &interest(&account, "2024-01-02", "10", "3"),
        &interest(&savings, "2024-01-02", "2.5", "0"),
        &of_asset,
    ] {
        store.add_income(income).unwrap();
    }
    for (scope, expected) in [
        (Scope::Portfolio, ["13.5", "4", "113.5", "11.35"]),
        (Scope::Account(account.id), ["11", "4", "111", "11.1"]),
        (Scope::Account(savings.id), ["2.5", "0", "2.5", "none"]),
        (Scope::Asset(asset.id), ["4", "1", "104", "10.4"]),
        (
            Scope::Holding(account.id, asset.id),
            ["4", "1", "104", "10.4"],
        ),
        (
            Scope::Holding(savings.id, asset.id),
            ["0", "0", "0", "none"],
        ),
    ] {
        let result = result(&store, scope, START, END);
        assert_eq!(figures(&result), row(expected), "{scope:?}");
    }
    assert_eq!(store.incomes(Scope::Asset(asset.id)).unwrap(), [of_asset]);
}

#[test]
fn a_missing_rate_is_named_and_asked_for() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, _) = add_holding(&mut store, Currency::Eur);
    let mut paid = interest(&account, "2024-01-05", "10", "0");
    paid.currency = Currency::Usd;
    let today = date("2024-01-20");
    store
        .add_income(&interest(&account, "2023-01-05", "10", "0"))
        .unwrap();
    assert_eq!(store.rate_request(Currency::Eur, today).unwrap(), None);
    store.add_income(&paid).unwrap();
    // Only what needs a rate: the interest in euros is a year older.
    let request = store.rate_request(Currency::Eur, today).unwrap().unwrap();
    assert_eq!(request.from, date("2023-12-26"));
    let request = store.rate_request(Currency::Usd, today).unwrap().unwrap();
    assert_eq!(request.from, date("2022-12-26"));

    let period = Period::new(date(START), date(END)).unwrap();
    let performance = store.performance(Scope::Portfolio, period, Currency::Eur);
    let Err(Error::MissingData(missing)) = performance else {
        panic!("{performance:?}");
    };
    let day = date("2024-01-05");
    assert_eq!(missing, [Missing::ExchangeRate { date: day }]);
    // Before that day, nothing is missing.
    let series = store.series(Scope::Portfolio, period, Currency::Eur);
    let known: Vec<_> = series
        .unwrap()
        .points
        .iter()
        .map(|(_, p)| p.is_some())
        .collect();
    assert_eq!(known, (1..=10).map(|day| day < 5).collect::<Vec<_>>());
}

#[test]
fn income_is_changed_deleted_and_protects_what_it_refers_to() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, share) = add_holding(&mut store, Currency::Eur);
    let mut paid = dividend(&account, &share, "2024-01-05", "10.50", "0");
    paid.note = Some("first".to_owned());
    store.add_income(&paid).unwrap();
    assert_eq!(store.income(paid.id).unwrap(), paid);
    assert!(matches!(
        store.delete_account(account.id),
        Err(Error::InUse("account"))
    ));
    assert!(matches!(
        store.delete_asset(share.id),
        Err(Error::InUse("asset"))
    ));

    let other = asset("Other", Currency::Eur);
    store.add_asset(&other).unwrap();
    paid.kind = IncomeKind::Interest(None);
    store.update_income(&paid).unwrap();
    assert_eq!(store.incomes(Scope::Portfolio).unwrap(), [paid.clone()]);
    store.delete_asset(share.id).unwrap();

    for (account, asset) in [
        (account.id, share.id),
        (account.id, AssetId::random()),
        (AccountId::random(), other.id),
    ] {
        let kind = IncomeKind::Dividend(asset);
        let unknown = Income {
            account,
            kind,
            ..paid.clone()
        };
        assert!(matches!(
            store.update_income(&unknown),
            Err(Error::NotFound(_))
        ));
        assert!(matches!(
            store.add_income(&unknown),
            Err(Error::NotFound(_))
        ));
    }
    store.delete_income(paid.id).unwrap();
    assert!(matches!(
        store.delete_income(paid.id),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        store.update_income(&paid),
        Err(Error::NotFound(_))
    ));
    store.delete_account(account.id).unwrap();
}
