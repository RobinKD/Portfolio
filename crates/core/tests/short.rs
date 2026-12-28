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

/// Holdings, cash and total, in euros.
fn worth(store: &Store, scope: Scope, day: &str) -> [Decimal; 3] {
    let worth = store.net_worth(scope, date(day), Currency::Eur);
    let worth = worth.unwrap().unwrap();
    [worth.holdings, worth.cash, worth.total]
}

fn know(store: &mut Store, account: &Account, day: &str, amount: &str) {
    let known = cash(account, "balance", day, amount);
    store.add_cash(&[known]).unwrap();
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

    // The broker holds the 1000 received back: only the fee leaves the cash.
    know(&mut store, &account, "2024-01-05", "5000 EUR");
    let found = worth(&store, WHOLE, "2024-01-20");
    assert_eq!(found, ["200", "4995", "5195"].map(dec));

    // Above the price of the sale, the value falls below zero.
    store
        .set_price(&price(&share, "2024-01-20", "130"))
        .unwrap();
    let result = performance(&store, WHOLE, "2024-01-01", "2024-01-20");
    assert_eq!(result.market_value, dec("-300"));
    assert_eq!(result.unrealised_percent(), Some(dec("-30")));
    let found = worth(&store, WHOLE, "2024-01-20");
    assert_eq!(found, ["-300", "4995", "4695"].map(dec));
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
    assert_eq!(found, ["120", "1000", "1120"].map(dec));
    // With it, the gain of the units bought back is in the cash: 10000 + 400 - 320.
    let known = cash(&account, "balance", "2024-01-05", "10000 EUR");
    store.add_cash(&[known]).unwrap();
    let found = worth(&store, Scope::Account(account.id), "2024-01-20");
    assert_eq!(found, ["120", "10080", "10200"].map(dec));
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
    assert_eq!(found, ["200", "4987", "5187"].map(dec));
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

#[test]
fn the_money_of_a_short_sale_comes_with_the_buy_back() {
    // The same wherever the balance starts: the day before the sale, on its day, or after it.
    for (day, known) in [
        ("2024-01-09", "5000 EUR"),
        ("2024-01-10", "4995 EUR"),
        ("2024-01-12", "4995 EUR"),
    ] {
        let (mut store, account, share) = sold_short();
        let mut sale = store.transactions(WHOLE).unwrap().remove(0);
        sale.fee = Amount::new(dec("5")).unwrap();
        store.update_transaction(&sale).unwrap();
        know(&mut store, &account, day, known);
        let found = worth(&store, WHOLE, "2024-01-20");
        assert_eq!(found, ["200", "4995", "5195"].map(dec), "{day}");

        // 3 of 10 units release 300, then the others exactly what remains.
        for (day, quantity, price) in [("2024-01-18", "3", "90"), ("2024-01-20", "7", "80")] {
            let back = buy_back(&account, &share, day, quantity, price);
            store.add_transaction(&back).unwrap();
        }
        let found = worth(&store, WHOLE, "2024-01-19");
        assert_eq!(found[1], dec("5025"));
        let found = worth(&store, WHOLE, "2024-01-20");
        assert_eq!(found, ["0", "5165", "5165"].map(dec), "{day}");

        // A balance known on the day of the buy back already has everything of the day.
        know(&mut store, &account, "2024-01-20", "5100 EUR");
        let entry = store.cash_entries(WHOLE).unwrap().pop().unwrap();
        let gap = store.cash_gap(&entry).unwrap().unwrap();
        assert_eq!(
            (gap.computed, gap.difference, gap.estimated),
            (dec("5165"), dec("-65"), false)
        );
        let found = worth(&store, WHOLE, "2024-01-20");
        assert_eq!(found, ["0", "5100", "5100"].map(dec));
    }
}

#[test]
fn a_full_buy_back_releases_all_of_several_sales_and_a_split() {
    let (mut store, account, share) = sold_short();
    know(&mut store, &account, "2024-01-05", "5000 EUR");
    let more = short_sell(&account, &share, "2024-01-11", "1", "0.01");
    store.add_transaction(&more).unwrap();
    // 11 units become 11/3: no buy back takes a round part.
    store.set_split(&split(&share, "2024-01-12", 1, 3)).unwrap();
    store
        .set_price(&price(&share, "2024-01-12", "240"))
        .unwrap();
    for day in ["2024-01-13", "2024-01-14"] {
        let back = buy_back(&account, &share, day, "1", "240");
        store.add_transaction(&back).unwrap();
    }
    let left = store.units(account.id, share.id, date("2024-01-15"));
    let left = left.unwrap().quantity.to_string();
    let back = buy_back(&account, &share, "2024-01-15", &left, "240");
    store.add_transaction(&back).unwrap();
    // 5000 + 1000.01 - 240 x 11/3, without a residue of the parts released.
    let [holdings, found, total] = worth(&store, WHOLE, "2024-01-20");
    assert_eq!((holdings, found.round_dp(20)), (dec("0"), dec("5120.01")));
    assert_eq!(total, found);
}

/// Ten units of an asset in dollars, sold short at 100 when a euro is worth 1.25 dollars, and worth
/// 80 when it is worth 1.6.
fn sold_short_in_dollars() -> (Store, Account, Asset) {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, share) = add_holding(&mut store, Currency::Usd);
    for (day, usd_per_eur, close) in [("2024-01-10", "1.25", "100"), ("2024-01-20", "1.6", "80")] {
        store.set_exchange_rate(&rate(day, usd_per_eur)).unwrap();
        store.set_price(&price(&share, day, close)).unwrap();
    }
    let sale = short_sell(&account, &share, "2024-01-10", "10", "100");
    store.add_transaction(&sale).unwrap();
    (store, account, share)
}

#[test]
fn the_money_held_back_is_worth_what_its_currency_is_worth_today() {
    // Buying everything back never changes the net worth, whichever currency is known.
    for (known, cash_before, total, estimated) in [
        ("1000 USD", "625", "750", false),
        ("1000 EUR", "1000", "1125", true),
    ] {
        let (mut store, account, share) = sold_short_in_dollars();
        know(&mut store, &account, "2024-01-05", known);
        // 1000 / 1.25 - 800 / 1.6 in the position, and 1000 / 1.6 - 1000 / 1.25 for the rate.
        let found = store.net_worth(WHOLE, date("2024-01-20"), Currency::Eur);
        let found = found.unwrap().unwrap();
        assert_eq!(
            [
                found.holdings,
                found.cash,
                found.short_exchange,
                found.total
            ],
            ["300", cash_before, "-175", total].map(dec)
        );
        // In dollars, nothing changed since the sale.
        let found = store.net_worth(WHOLE, date("2024-01-20"), Currency::Usd);
        assert_eq!(found.unwrap().unwrap().short_exchange, dec("0"));

        let back = buy_back(&account, &share, "2024-01-20", "10", "80");
        store.add_transaction(&back).unwrap();
        assert_eq!(
            worth(&store, WHOLE, "2024-01-20"),
            ["0", total, total].map(dec)
        );
        let balance = store.cash_balances(date("2024-01-20")).unwrap().remove(0);
        assert_eq!(balance.estimated, estimated);
    }
}

#[test]
fn each_currency_of_the_sales_is_released_apart() {
    let (mut store, account, share) = sold_short_in_dollars();
    let mut more = short_sell(&account, &share, "2024-01-11", "10", "90");
    more.price_currency = Currency::Eur;
    store.add_transaction(&more).unwrap();
    know(&mut store, &account, "2024-01-15", "100 USD");
    know(&mut store, &account, "2024-01-15", "100 EUR");
    // Half of the units: half of 1000 dollars and of 900 euros, for a cost of 800 dollars.
    let back = buy_back(&account, &share, "2024-01-20", "10", "80");
    store.add_transaction(&back).unwrap();
    let balances = store.cash_balances(date("2024-01-20")).unwrap();
    let found = balances
        .into_iter()
        .map(|found| (found.currency, found.amount.unwrap()));
    assert_eq!(
        found.collect::<Vec<_>>(),
        [(Currency::Eur, dec("550")), (Currency::Usd, dec("-200"))]
    );
}
