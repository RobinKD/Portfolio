//! Units sold short, computed by hand.
#![cfg(test)]

mod common;
#[path = "common/costs.rs"]
mod costs;
#[path = "common/cash.rs"]
mod entries;
#[path = "common/short.rs"]
mod short;

use common::{add_holding, asset, buy, clock, date, dec, price, rate, sell, split};
use costs::paid;
use entries::cash;
use portfolio_core::{
    Error, Performance, Period, Scope, Store,
    domain::{Account, Amount, Asset, Currency, IncomeKind},
};
use rust_decimal::Decimal;
use short::{buy_back, short_sell};

const WHOLE: Scope = Scope::Portfolio;

/// Ten units sold short at 100 euros on 10 January, then worth 80 euros on the 20th.
fn sold_short() -> (Store, Account, Asset) {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, share) = add_holding(&mut store, Currency::Eur);
    let sale = short_sell(&account, &share, "2024-01-10", "10", "100");
    store.add_transaction(&sale).unwrap();
    for (day, close) in [("2024-01-10", "100"), ("2024-01-20", "80")] {
        store.set_price(&price(&share, day, close)).unwrap();
    }
    (store, account, share)
}

fn performance(store: &Store, scope: Scope, start: &str, end: &str) -> Performance {
    let period = Period::new(date(start), date(end)).unwrap();
    store.performance(scope, period, Currency::Eur).unwrap()
}

/// Holdings, cash, short sales and total, in euros.
fn worth(store: &Store, scope: Scope, day: &str) -> [Decimal; 4] {
    let worth = store.net_worth(scope, date(day), Currency::Eur);
    let worth = worth.unwrap().unwrap();
    [worth.holdings, worth.cash, worth.short_sales, worth.total]
}

#[test]
fn a_short_sale_gains_when_the_price_falls() {
    let (mut store, account, share) = sold_short();
    let mut sale = store.transactions(WHOLE).unwrap().remove(0);
    sale.fee = Amount::new(dec("5")).unwrap();
    store.update_transaction(&sale).unwrap();
    let result = performance(&store, Scope::Asset(share.id), "2024-01-01", "2024-01-20");
    assert_eq!(result.short.sold, dec("1000"));
    assert_eq!(result.short.quantity, Some(dec("10")));
    assert_eq!(result.short.average_price, Some(dec("100")));
    assert_eq!(result.short.buy_back_cost, dec("800"));
    // What is owed is no purchase: neither units held nor invested capital.
    assert_eq!(
        (result.quantity, result.invested_capital),
        (Some(dec("0")), dec("0"))
    );
    assert_eq!(result.market_value, dec("200"));
    assert_eq!(result.unrealised_gain, dec("200"));
    assert_eq!(result.unrealised_percent(), Some(dec("20")));
    // The capital is 1000 on each of the 11 days: 195 / 1000.
    assert_eq!(result.net_gain, dec("195"));
    assert_eq!(result.return_percent, Some(dec("19.5")));

    // The cash has the 1000 received, which the short sales take away: 5000 + 200 - 5.
    let known = cash(&account, "balance", "2024-01-05", "5000 EUR");
    store.add_cash(&[known]).unwrap();
    let found = worth(&store, WHOLE, "2024-01-20");
    assert_eq!(found, ["200", "5995", "-1000", "5195"].map(dec));

    // Above the price of the sale, the value falls below zero.
    store
        .set_price(&price(&share, "2024-01-20", "130"))
        .unwrap();
    let result = performance(&store, WHOLE, "2024-01-01", "2024-01-20");
    assert_eq!(result.market_value, dec("-300"));
    assert_eq!(result.unrealised_percent(), Some(dec("-30")));
    let found = worth(&store, WHOLE, "2024-01-20");
    assert_eq!(found, ["-300", "5995", "-1000", "4695"].map(dec));
}

#[test]
fn a_part_can_be_bought_back() {
    let (mut store, account, share) = sold_short();
    let back = buy_back(&account, &share, "2024-01-15", "4", "80");
    store.add_transaction(&back).unwrap();
    let result = performance(&store, WHOLE, "2024-01-01", "2024-01-20");
    assert_eq!(
        (result.realised_gain, result.short.realised_gain),
        (dec("80"), dec("80"))
    );
    assert_eq!(
        (result.short.sold, result.short.buy_back_cost),
        (dec("600"), dec("480"))
    );
    assert_eq!(
        (result.unrealised_gain, result.net_gain),
        (dec("120"), dec("200"))
    );
    // 1000 on 6 days, then 600 on 5: 200 / (9000 / 11).
    assert_eq!(result.return_percent.unwrap().round_dp(6), dec("24.444444"));

    // Without known cash, only the gain on what is still owed counts. Another account makes the
    // net worth known.
    let other = common::account("Savings");
    store.add_account(&other).unwrap();
    let known = cash(&other, "balance", "2024-01-05", "1000 EUR");
    store.add_cash(&[known]).unwrap();
    let found = worth(&store, WHOLE, "2024-01-20");
    assert_eq!(found, ["120", "1000", "0", "1120"].map(dec));
    // With it, the gain of the units bought back is in the cash: 10000 + 1000 - 320.
    let known = cash(&account, "balance", "2024-01-05", "10000 EUR");
    store.add_cash(&[known]).unwrap();
    let found = worth(&store, Scope::Account(account.id), "2024-01-20");
    assert_eq!(found, ["120", "10680", "-600", "10200"].map(dec));
}

#[test]
fn a_later_period_starts_with_the_cost_to_buy_back() {
    let (mut store, _, share) = sold_short();
    store.set_price(&price(&share, "2024-01-15", "90")).unwrap();
    let result = performance(&store, WHOLE, "2024-01-16", "2024-01-20");
    assert_eq!(
        (result.start_value, result.market_value),
        (dec("100"), dec("200"))
    );
    assert_eq!(result.net_gain, dec("100"));
    assert_eq!(result.average_invested_capital, Some(dec("900")));
    // The return since the sale is the same in every period.
    assert_eq!(result.unrealised_percent(), Some(dec("20")));
}

#[test]
fn held_and_owed_assets_add_up() {
    let (mut store, account, _) = sold_short();
    let held = asset("Held", Currency::Eur);
    store.add_asset(&held).unwrap();
    let purchase = buy(&account, &held, "2024-01-10", "10", "50");
    store.add_transaction(&purchase).unwrap();
    store.set_price(&price(&held, "2024-01-20", "60")).unwrap();
    let result = performance(&store, WHOLE, "2024-01-01", "2024-01-20");
    assert_eq!(
        (result.market_value, result.invested_capital),
        (dec("800"), dec("500"))
    );
    assert_eq!(
        (result.unrealised_gain, result.short.sold),
        (dec("300"), dec("1000"))
    );
    // 300 / (500 + 1000)
    assert_eq!(result.unrealised_percent(), Some(dec("20")));
}

#[test]
fn each_short_sale_is_converted_on_its_day() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, share) = add_holding(&mut store, Currency::Usd);
    for (day, usd_per_eur, close) in [("2024-01-10", "1.25", "100"), ("2024-01-20", "1.6", "80")] {
        store.set_exchange_rate(&rate(day, usd_per_eur)).unwrap();
        store.set_price(&price(&share, day, close)).unwrap();
    }
    let sale = short_sell(&account, &share, "2024-01-10", "10", "100");
    store.add_transaction(&sale).unwrap();
    let result = performance(&store, WHOLE, "2024-01-01", "2024-01-20");
    // 1000 / 1.25 - 800 / 1.6
    assert_eq!(
        (result.short.sold, result.short.buy_back_cost),
        (dec("800"), dec("500"))
    );
    assert_eq!(result.unrealised_gain, dec("300"));
    // 200 dollars of today, and the dollars received that cost less today.
    let period = Period::new(date("2024-01-01"), date("2024-01-20")).unwrap();
    let report = store.report(period, Currency::Eur).unwrap();
    let parts = report.gain_parts(Scope::Asset(share.id), &result);
    let parts = parts.unwrap().unwrap();
    assert_eq!((parts.asset, parts.exchange_rate), (dec("125"), dec("175")));
}

#[test]
fn a_split_changes_the_units_owed() {
    let (mut store, account, share) = sold_short();
    store.set_split(&split(&share, "2024-01-15", 2, 1)).unwrap();
    store.set_price(&price(&share, "2024-01-20", "45")).unwrap();
    let result = performance(&store, Scope::Asset(share.id), "2024-01-01", "2024-01-20");
    assert_eq!(
        (result.short.quantity, result.short.average_price),
        (Some(dec("20")), Some(dec("50")))
    );
    assert_eq!(result.unrealised_gain, dec("100"));
    let back = buy_back(&account, &share, "2024-01-20", "20", "45");
    store.add_transaction(&back).unwrap();
    let result = performance(&store, Scope::Asset(share.id), "2024-01-01", "2024-01-20");
    assert_eq!(
        (result.short.quantity, result.realised_gain),
        (Some(dec("0")), dec("100"))
    );
}

#[test]
fn borrowing_costs_and_owed_dividends_are_paid() {
    let (mut store, account, share) = sold_short();
    let known = cash(&account, "balance", "2024-01-05", "5000 EUR");
    store.add_cash(&[known]).unwrap();
    for (kind, day, amount) in [
        (IncomeKind::BorrowFee(share.id), "2024-01-18", "3"),
        (IncomeKind::OwedDividend(share.id), "2024-01-12", "10"),
        // Billed after the period.
        (IncomeKind::BorrowFee(share.id), "2024-01-21", "100"),
    ] {
        store
            .add_income(&paid(&account, kind, day, amount))
            .unwrap();
    }
    let result = performance(&store, WHOLE, "2024-01-01", "2024-01-20");
    assert_eq!((result.short.costs, result.income), (dec("13"), dec("0")));
    assert_eq!(
        (result.unrealised_gain, result.net_gain),
        (dec("200"), dec("187"))
    );
    let found = worth(&store, WHOLE, "2024-01-20");
    assert_eq!(found, ["200", "5987", "-1000", "5187"].map(dec));
}

#[test]
fn an_asset_is_never_both_held_and_owed() {
    let (mut store, account, share) = sold_short();
    let add = |store: &mut Store, new| store.add_transaction(&new).unwrap_err();
    let new = buy(&account, &share, "2024-01-11", "1", "90");
    assert!(matches!(add(&mut store, new), Error::BuyWhileShort { .. }));
    let new = sell(&account, &share, "2024-01-11", "1", "90");
    assert!(matches!(add(&mut store, new), Error::Oversell { .. }));
    let new = buy_back(&account, &share, "2024-01-11", "11", "90");
    assert!(matches!(add(&mut store, new), Error::OverBuyBack { .. }));
    // Another account is independent.
    let other = common::account("Other");
    store.add_account(&other).unwrap();
    let new = buy(&other, &share, "2024-01-09", "5", "90");
    store.add_transaction(&new).unwrap();
    let new = short_sell(&other, &share, "2024-01-11", "1", "90");
    assert!(matches!(add(&mut store, new), Error::ShortWhileHeld { .. }));

    // On one day, what is owed can be bought back before units are bought, whatever the times say.
    let new = buy(&account, &share, "2024-01-12", "3", "90");
    let back = buy_back(&account, &share, "2024-01-12", "10", "90");
    store.add_transaction(&back).unwrap();
    store.add_transaction(&new).unwrap();
    let units = store
        .units(account.id, share.id, date("2024-01-12"))
        .unwrap();
    assert_eq!((units.quantity, units.short), (dec("3"), false));
}
