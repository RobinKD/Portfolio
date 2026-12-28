//! Things without a market price and debts in the net worth, computed by hand.
#![cfg(test)]

mod common;
#[path = "common/cash.rs"]
mod entries;
#[path = "common/items.rs"]
mod items;

use common::{add_holding, buy, clock, date, dec, price, rate, sell, split};
use entries::cash;
use items::{add_item, item, value};
use jiff::{ToSpan, civil::Date};
use portfolio_core::{
    Error, Missing, NetWorth, Period, Scope, Store,
    domain::{Account, Amount, Asset, Currency, ItemKind, ManualItem, ManualValue},
};
use rust_decimal::Decimal;

/// 10 shares of 20 dollars in an account, with a rate of 1.25 from January and 1.6 from March.
fn portfolio() -> (Store, Account, Asset) {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, share) = add_holding(&mut store, Currency::Usd);
    for (day, value) in [("2024-01-01", "1.25"), ("2024-03-01", "1.6")] {
        store.set_exchange_rate(&rate(day, value)).unwrap();
    }
    let purchase = buy(&account, &share, "2024-01-05", "10", "20");
    store.add_transaction(&purchase).unwrap();
    store.set_price(&price(&share, "2024-01-05", "20")).unwrap();
    (store, account, share)
}

fn worth(store: &Store, day: &str, currency: Currency) -> Option<NetWorth> {
    store
        .net_worth(Scope::Portfolio, date(day), currency)
        .unwrap()
}

/// Holdings, cash, manual assets, debts and total.
fn parts(store: &Store, day: &str, currency: Currency) -> String {
    let worth = worth(store, day, currency).unwrap();
    let parts = [
        worth.holdings,
        worth.cash,
        worth.manual_assets,
        worth.debts,
        worth.total,
    ];
    parts.map(|part| part.normalize().to_string()).join(" ")
}

#[test]
fn an_item_counts_from_its_first_value_by_the_last_known_one() {
    let (mut store, account, _) = portfolio();
    let home = item("Home", ItemKind::RealEstate, Currency::Eur);
    let values = [("2024-01-10", "1000"), ("2024-02-10", "1200.50")];
    add_item(&mut store, &home, &values);
    let car = item("Car", ItemKind::Vehicle, Currency::Usd);
    add_item(&mut store, &car, &[("2024-02-10", "80")]);

    let eur = Currency::Eur;
    assert_eq!(worth(&store, "2024-01-09", eur), None);
    // 200 / 1.25 of shares. A value counts on its day, and does not move towards the next one.
    assert_eq!(parts(&store, "2024-01-10", eur), "160 0 1000 0 1160");
    assert_eq!(parts(&store, "2024-02-09", eur), "160 0 1000 0 1160");
    // 1200.5 + 80 / 1.25, then + 80 / 1.6.
    assert_eq!(parts(&store, "2024-02-10", eur), "160 0 1264.5 0 1424.5");
    assert_eq!(parts(&store, "2024-03-01", eur), "125 0 1250.5 0 1375.5");
    // 1200.5 x 1.6 + 80.
    let usd = Currency::Usd;
    assert_eq!(parts(&store, "2024-03-01", usd), "200 0 2000.8 0 2200.8");
    // It belongs to no account.
    let scope = Scope::Account(account.id);
    let of_account = store.net_worth(scope, date("2024-03-01"), eur);
    assert_eq!(of_account.unwrap(), None);
}

#[test]
fn the_wealth_is_known_without_anything_else_than_holdings() {
    let day = date("2024-03-01");
    let period = Period::new(day, day).unwrap();
    let wealth = |store: &Store| store.report(period, Currency::Eur).unwrap().wealth();
    let mut nothing = Store::open_in_memory(clock()).unwrap();
    assert_eq!(wealth(&nothing).unwrap().total, dec("0"));

    let (mut store, ..) = portfolio();
    assert_eq!(worth(&store, "2024-03-01", Currency::Eur), None);
    assert_eq!(wealth(&store).unwrap().total, dec("125"));
    let home = item("Home", ItemKind::RealEstate, Currency::Eur);
    add_item(&mut store, &home, &[("2024-01-10", "1000")]);
    let same = worth(&store, "2024-03-01", Currency::Eur).unwrap();
    assert_eq!(wealth(&store).unwrap(), same);

    // What is missing is named.
    let (account, share) = add_holding(&mut nothing, Currency::Eur);
    let purchase = buy(&account, &share, "2024-01-05", "10", "20");
    nothing.add_transaction(&purchase).unwrap();
    let Err(Error::MissingData(missing)) = wealth(&nothing) else {
        panic!("a price was missing")
    };
    let asset = share.id;
    assert_eq!(missing, [Missing::Price { asset, date: day }]);
}

#[test]
fn a_debt_is_taken_away_and_zero_ends_an_item() {
    let (mut store, account, _) = portfolio();
    store
        .add_cash(&[cash(&account, "balance", "2024-01-05", "40 EUR")])
        .unwrap();
    let mortgage = item("Mortgage", ItemKind::Mortgage, Currency::Eur);
    add_item(&mut store, &mortgage, &[("2024-01-10", "900")]);
    let loan = item("Loan", ItemKind::Loan, Currency::Usd);
    let values = [("2024-01-10", "100"), ("2024-02-01", "0")];
    add_item(&mut store, &loan, &values);

    let eur = Currency::Eur;
    // 900 + 100 / 1.25.
    assert_eq!(parts(&store, "2024-01-31", eur), "160 40 0 -980 -780");
    assert_eq!(parts(&store, "2024-02-01", eur), "160 40 0 -900 -700");
    let usd = Currency::Usd;
    assert_eq!(parts(&store, "2024-01-31", usd), "200 50 0 -1225 -975");

    // The same day again replaces the value. A later one can start the item again.
    for (day, amount) in [("2024-02-01", "30"), ("2024-02-05", "0")] {
        store.set_manual_value(&value(&loan, day, amount)).unwrap();
    }
    assert_eq!(parts(&store, "2024-02-01", eur), "160 40 0 -924 -724");
    assert_eq!(parts(&store, "2024-02-05", eur), "160 40 0 -900 -700");
}

#[test]
fn a_missing_rate_leaves_no_partial_total() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let home = item("Home", ItemKind::RealEstate, Currency::Eur);
    add_item(&mut store, &home, &[("2024-01-02", "1000")]);
    let debt = item("Debt", ItemKind::OtherDebt, Currency::Usd);
    let values = [("2024-01-04", "10"), ("2024-01-06", "0")];
    add_item(&mut store, &debt, &values);

    let day = date("2024-01-05");
    let result = store.net_worth(Scope::Portfolio, day, Currency::Eur);
    let Err(Error::MissingData(missing)) = result else {
        panic!("a rate is missing");
    };
    assert_eq!(missing, [Missing::ExchangeRate { date: day }]);
    let period = Period::new(date("2024-01-01"), date("2024-01-07")).unwrap();
    let input = store.series_input(Scope::Portfolio, period, period, Currency::Eur);
    let points = input.unwrap().compute_net_worth().unwrap().points;
    let totals: Vec<_> = points
        .into_iter()
        .map(|(_, worth)| worth.map(|worth| worth.total))
        .collect();
    // Nothing is owed any more on the last days, which need no rate.
    let known = |amount| Some(dec(amount));
    let end = known("1000");
    assert_eq!(totals, [known("0"), end, end, None, None, end, end]);
}

#[test]
fn rates_are_asked_from_the_first_value_in_the_other_currency() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let from = |store: &Store, displayed| {
        let request = store.rate_request(displayed, date("2024-06-01")).unwrap();
        request.map(|request| request.from.to_string())
    };
    let home = item("Home", ItemKind::RealEstate, Currency::Eur);
    let values = [("2024-03-20", "1000"), ("2024-02-20", "900")];
    add_item(&mut store, &home, &values);
    assert_eq!(from(&store, Currency::Eur), None);
    assert_eq!(from(&store, Currency::Usd).unwrap(), "2024-02-10");
}

#[test]
fn an_item_is_changed_and_deleted_with_its_values() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let mut car = item("Car", ItemKind::Vehicle, Currency::Usd);
    let first = value(&car, "2024-01-10", "5000");
    add_item(&mut store, &car, &[("2024-01-10", "5000")]);
    // Refused as a whole.
    let again = store.add_manual_item(&car, (date("2024-01-11"), first.amount));
    assert!(matches!(again, Err(Error::Sqlite(_))));
    assert_eq!(store.manual_values(car.id).unwrap(), [first]);

    car.kind = ItemKind::OtherAsset;
    car.note = Some("Sold to a friend".to_owned());
    store.update_manual_item(&car).unwrap();
    assert_eq!(store.manual_item(car.id).unwrap(), car);
    assert_eq!(store.manual_items().unwrap(), [car.clone()]);

    let second = value(&car, "2024-02-10", "4500.10");
    store.set_manual_value(&second).unwrap();
    let on = |store: &Store, day| store.manual_value_on(car.id, date(day)).unwrap();
    assert_eq!(on(&store, "2024-01-09"), None);
    assert_eq!(on(&store, "2024-02-09"), Some(first));
    assert_eq!(on(&store, "2024-02-10"), Some(second));
    store.delete_manual_value(car.id, second.date).unwrap();
    let gone = store.delete_manual_value(car.id, second.date);
    assert!(matches!(gone, Err(Error::NotFound("manual_value"))));
    assert_eq!(store.manual_values(car.id).unwrap(), [first]);

    store.delete_manual_item(car.id).unwrap();
    assert_eq!(store.manual_values(car.id).unwrap(), []);
    assert_eq!(worth(&store, "2024-02-10", Currency::Eur), None);
    for refused in [
        store.delete_manual_item(car.id),
        store.update_manual_item(&car),
        store.set_manual_value(&second),
    ] {
        assert!(matches!(refused, Err(Error::NotFound("manual_item"))));
    }
}

/// Numbers that look random and are the same in every run (xorshift).
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % limit
    }

    fn day(&mut self) -> Date {
        date("2024-01-01") + i64::try_from(self.below(80)).unwrap().days()
    }
}

/// What the items add to a day, found from all values without any order. `None` without a rate.
fn sum_of(
    recorded: &[(ManualItem, Vec<ManualValue>)],
    rates: &[(Date, Decimal)],
    day: Date,
    displayed: Currency,
) -> Option<Decimal> {
    let mut sum = Decimal::ZERO;
    for (item, values) in recorded {
        let known = values.iter().filter(|value| value.date <= day);
        // Several for one day: the last one recorded, which `max_by_key` returns, replaced the others.
        let Some(value) = known.max_by_key(|value| value.date) else {
            continue;
        };
        let mut amount = value.amount.get();
        if item.currency != displayed && !amount.is_zero() {
            let before = rates.iter().filter(|(date, _)| *date <= day);
            let (_, rate) = before.max_by_key(|(date, _)| *date)?;
            amount = match displayed {
                Currency::Usd => amount * rate,
                Currency::Eur => amount / rate,
            };
        }
        let owed = ["mortgage", "loan", "other_debt"].contains(&item.kind.code());
        sum += if owed { -amount } else { amount };
    }
    Some(sum)
}

/// The net worth of each day of a series is the one without the items plus their sum, and nothing
/// else changes.
#[test]
fn items_add_up_and_change_no_result() {
    const KINDS: [ItemKind; 7] = [
        ItemKind::RealEstate,
        ItemKind::Savings,
        ItemKind::Vehicle,
        ItemKind::OtherAsset,
        ItemKind::Mortgage,
        ItemKind::Loan,
        ItemKind::OtherDebt,
    ];
    let (mut known, mut unknown) = (0, 0);
    for seed in 1..=40 {
        let mut numbers = Numbers(seed * 7919);
        let mut store = Store::open_in_memory(clock()).unwrap();
        let (account, share) = add_holding(&mut store, Currency::Usd);
        for transaction in [
            buy(&account, &share, "2024-01-15", "3", "20"),
            sell(&account, &share, "2024-02-15", "2", "11"),
        ] {
            store.set_split(&split(&share, "2024-02-01", 2, 1)).unwrap();
            store.add_transaction(&transaction).unwrap();
        }
        store.set_price(&price(&share, "2024-01-15", "21")).unwrap();
        store
            .add_cash(&[cash(&account, "balance", "2024-01-20", "77.7 USD")])
            .unwrap();
        // The first days can lack a rate.
        let mut rates = Vec::new();
        for _ in 0..4 {
            let day = numbers.day();
            let usd = Decimal::new(10_000 + i64::try_from(numbers.below(5000)).unwrap(), 4);
            rates.retain(|(date, _)| *date != day);
            rates.push((day, usd));
            let rate = rate(&day.to_string(), &usd.to_string());
            store.set_exchange_rate(&rate).unwrap();
        }
        let period = Period::new(date("2024-01-01"), date("2024-03-20")).unwrap();
        let results = |store: &Store, currency| {
            let input = store.series_input(Scope::Portfolio, period, period, currency);
            let worths = input.unwrap().compute_net_worth().unwrap().points;
            let series = store.series(Scope::Portfolio, period, currency).unwrap();
            let of_account = store.net_worth(Scope::Account(account.id), period.end(), currency);
            (worths, series, format!("{of_account:?}"))
        };
        let currencies = [Currency::Eur, Currency::Usd];
        let before = currencies.map(|currency| results(&store, currency));
        let balances = store.cash_balances(period.end()).unwrap();

        let mut recorded = Vec::new();
        for _ in 0..5 {
            let kind = KINDS[usize::try_from(numbers.below(7)).unwrap()];
            let currency = currencies[usize::try_from(numbers.below(2)).unwrap()];
            let item = item("Item", kind, currency);
            let mut values = Vec::new();
            for index in 0..=numbers.below(5) {
                // One in five is sold or repaid.
                let digits = numbers.below(5).min(1) * numbers.below(1_000_000);
                let amount = Decimal::new(i64::try_from(digits).unwrap(), 2);
                let value = ManualValue {
                    item: item.id,
                    date: numbers.day(),
                    amount: Amount::new(amount).unwrap(),
                };
                if index == 0 {
                    let first = (value.date, value.amount);
                    store.add_manual_item(&item, first).unwrap();
                } else {
                    store.set_manual_value(&value).unwrap();
                }
                values.push(value);
            }
            recorded.push((item, values));
        }

        assert_eq!(store.cash_balances(period.end()).unwrap(), balances);
        for (currency, (worths, series, of_account)) in currencies.into_iter().zip(before) {
            let after = results(&store, currency);
            assert_eq!((after.1, after.2), (series, of_account));
            for ((day, found), (_, without)) in after.0.into_iter().zip(worths) {
                let sum = sum_of(&recorded, &rates, day, currency);
                let (Some(without), Some(sum)) = (without, sum) else {
                    assert_eq!(found, None, "seed {seed}, {day}");
                    unknown += 1;
                    continue;
                };
                let found = found.unwrap();
                assert_eq!(
                    (found.holdings, found.cash),
                    (without.holdings, without.cash)
                );
                let gap = (found.total - without.total - sum).abs();
                assert!(gap < Decimal::new(1, 15), "seed {seed}, {day}: {gap}");
                let own = found.manual_assets + found.debts - sum;
                assert!(own.abs() < Decimal::new(1, 15), "seed {seed}, {day}");
                assert!(found.manual_assets >= Decimal::ZERO && found.debts <= Decimal::ZERO);
                known += 1;
            }
        }
    }
    assert!(known > 4000 && unknown > 200, "{known} {unknown}");
}

#[test]
fn a_chart_of_an_item_has_steps_and_no_guess() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let car = item("Car", ItemKind::Vehicle, Currency::Usd);
    let values = [("2024-01-02", "50"), ("2024-01-04", "0")];
    add_item(&mut store, &car, &values);
    let period = |start, end| Period::new(date(start), date(end)).unwrap();
    let whole = period("2024-01-01", "2024-01-05");
    let amounts = |window| {
        let series = store.manual_series(car.id, whole, window).unwrap();
        assert_eq!(series.step, 1);
        let points = series.points.into_iter();
        let amounts = points.map(|(_, amount)| amount.map(|amount| amount.get().to_string()));
        amounts.collect::<Vec<_>>()
    };
    let some = |amount: &str| Some(amount.to_owned());
    let expected = [None, some("50"), some("50"), some("0"), some("0")];
    assert_eq!(amounts(whole), expected);
    // A value from before the window still applies.
    assert_eq!(amounts(period("2024-01-03", "2024-01-04")), expected[2..4]);
}
