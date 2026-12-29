//! Months in a row with a purchase.

#[cfg(test)]
mod common;
#[cfg(test)]
#[path = "common/short.rs"]
mod short;

use std::collections::{BTreeMap, BTreeSet};

use common::{add_holding, asset, buy, clock, date, dec, price, rate, sell, split};
use jiff::{ToSpan, civil::Date};
use portfolio_core::{
    Missing, Scope, Store, Streaks,
    domain::{Account, Amount, Asset, Currency, Sum, Transaction},
};
use rust_decimal::Decimal;
use short::{buy_back, short_sell};

#[cfg(test)]
fn store() -> (Store, Account, Asset) {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, asset) = add_holding(&mut store, Currency::Eur);
    (store, account, asset)
}

#[cfg(test)]
fn streaks(store: &Store, goal: Option<&str>, today: &str) -> Streaks {
    let goal = goal.map(|goal| Sum::new(dec(goal)).unwrap());
    let scope = Scope::Portfolio;
    let found = store.streaks(scope, goal, Currency::Eur, date(today));
    let found = found.unwrap();
    assert_eq!(found.last_months.len(), 12);
    found
}

/// Months of the current streak, then those of the longest one with its first and last month.
#[cfg(test)]
fn summary(found: &Streaks) -> (u32, String) {
    let longest = found.longest.map(|streak| {
        let (first, last) = (
            streak.first.strftime("%Y-%m"),
            streak.last.strftime("%Y-%m"),
        );
        format!("{} {first} {last}", streak.months)
    });
    (
        found.current.map_or(0, |streak| streak.months),
        longest.unwrap_or_default(),
    )
}

#[test]
fn the_current_month_does_not_break_a_streak_before_it_ends() {
    let (mut store, account, asset) = store();
    for month in ["01", "02", "04", "05", "06"] {
        let bought = buy(&account, &asset, &format!("2025-{month}-10"), "1", "50");
        store.add_transaction(&bought).unwrap();
    }
    let longest = "3 2025-04 2025-06".to_owned();
    let found = streaks(&store, None, "2025-07-15");
    assert_eq!(summary(&found), (3, longest.clone()));
    let last = found.last_months.last().unwrap();
    assert_eq!((last.month, last.counts), (date("2025-07-01"), false));
    assert_eq!(last.amount, Some(Decimal::ZERO));
    assert_eq!(found.last_months[0].month, date("2024-08-01"));
    let counted = found.last_months.iter().filter(|month| month.counts);
    assert_eq!(counted.count(), 5);

    assert_eq!(summary(&streaks(&store, None, "2025-07-31")).0, 3);
    assert_eq!(summary(&streaks(&store, None, "2025-08-01")), (0, longest));

    // One of July goes on with it, and the one entered for a future day waits for it.
    for day in ["2025-07-31", "2025-08-01", "2025-08-20"] {
        let bought = buy(&account, &asset, day, "1", "50");
        store.add_transaction(&bought).unwrap();
    }
    let on = |day| summary(&streaks(&store, None, day));
    assert_eq!(on("2025-07-30"), (3, "3 2025-04 2025-06".to_owned()));
    assert_eq!(on("2025-07-31"), (4, "4 2025-04 2025-07".to_owned()));
    assert_eq!(on("2025-08-01"), (5, "5 2025-04 2025-08".to_owned()));
    assert_eq!(
        streaks(&store, None, "2025-08-19").last_months[11].purchases,
        1
    );
}

#[test]
fn a_goal_counts_all_purchases_of_the_month_without_fees() {
    let (mut store, account, asset) = store();
    let second = common::account("Second");
    store.add_account(&second).unwrap();
    store
        .set_exchange_rate(&rate("2025-03-01", "1.25"))
        .unwrap();
    store.set_exchange_rate(&rate("2025-03-20", "2")).unwrap();
    let purchase = |account: &Account, day, price| Transaction {
        fee: Amount::new(dec("9")).unwrap(),
        ..buy(account, &asset, day, "1", price)
    };
    let dollars = |day, price| Transaction {
        price_currency: Currency::Usd,
        ..purchase(&account, day, price)
    };
    for trade in [
        purchase(&account, "2025-01-31", "150"),
        purchase(&second, "2025-01-01", "60"),
        purchase(&account, "2025-02-28", "199.99"),
        // 200 euros at the rate of the day, whatever it is later.
        dollars("2025-03-10", "250"),
        // 199.996 euros, which are shown as 200.00.
        dollars("2025-04-10", "399.992"),
    ] {
        store.add_transaction(&trade).unwrap();
    }
    let found = streaks(&store, Some("200"), "2025-04-30");
    let months = found.last_months[8..].iter();
    let months: Vec<_> = months
        .map(|month| (month.amount.unwrap(), month.counts))
        .collect();
    let expected = [
        (dec("210"), true),
        (dec("199.99"), false),
        (dec("200"), true),
        (dec("199.996"), true),
    ];
    assert_eq!(months, expected);
    assert_eq!(summary(&found), (2, "2 2025-03 2025-04".to_owned()));
    // Both rates are more than a week older than the purchases they convert.
    let old: Vec<_> = found.old_rates.into_iter().collect();
    let expected = [("2025-03-10", "2025-03-01"), ("2025-04-10", "2025-03-20")];
    assert_eq!(old, expected.map(|(on, rate)| (date(on), date(rate))));

    let scope = Scope::Account(second.id);
    let own = store.streaks(scope, None, Currency::Eur, date("2025-04-30"));
    assert_eq!(summary(&own.unwrap()), (0, "1 2025-01 2025-01".to_owned()));
}

#[test]
fn only_purchases_count_even_free_ones() {
    let (mut store, account, held) = store();
    // Neither a later price nor a split changes what a purchase cost.
    store.set_price(&price(&held, "2024-02-29", "5")).unwrap();
    store.set_split(&split(&held, "2024-03-01", 2, 1)).unwrap();
    let owed = asset("Owed", Currency::Eur);
    store.add_asset(&owed).unwrap();
    for trade in [
        // The shortest month of a leap year, on its last day.
        buy(&account, &held, "2024-02-29", "2", "0"),
        sell(&account, &held, "2024-03-31", "1", "10"),
        short_sell(&account, &owed, "2024-03-31", "5", "10"),
        buy_back(&account, &owed, "2024-04-30", "5", "10"),
    ] {
        store.add_transaction(&trade).unwrap();
    }
    let on = |day| summary(&streaks(&store, None, day));
    let longest = || "1 2024-02 2024-02".to_owned();
    assert_eq!(on("2024-02-28"), (0, String::new()));
    assert_eq!(on("2024-02-29"), (1, longest()));
    assert_eq!(on("2024-03-31"), (1, longest()));
    assert_eq!(on("2024-04-30"), (0, longest()));
    let goal = streaks(&store, Some("0.01"), "2024-02-29");
    assert_eq!(summary(&goal), (0, String::new()));
}

#[test]
fn a_missing_rate_concerns_its_month_only() {
    let (mut store, account, asset) = store();
    let dollars = |day, price| Transaction {
        price_currency: Currency::Usd,
        ..buy(&account, &asset, day, "1", price)
    };
    let missing = |day| BTreeSet::from([Missing::ExchangeRate { date: date(day) }]);
    store.set_exchange_rate(&rate("2025-02-01", "1")).unwrap();
    for trade in [
        dollars("2025-01-10", "100"),
        buy(&account, &asset, "2025-01-11", "1", "50"),
        dollars("2025-02-01", "100"),
        // Too large once multiplied.
        Transaction {
            unit_price: Amount::new(Decimal::MAX).unwrap(),
            ..buy(&account, &asset, "2025-03-01", "10", "1")
        },
    ] {
        store.add_transaction(&trade).unwrap();
    }
    let found = streaks(&store, None, "2025-03-31");
    assert_eq!(summary(&found).0, 3);
    let amounts = found.last_months[9..].iter().map(|month| month.amount);
    let expected = [None, Some(dec("100")), None];
    assert_eq!(amounts.collect::<Vec<_>>(), expected);
    assert_eq!(found.missing, missing("2025-01-10"));
    // An amount too large to compute reaches any goal.
    let found = streaks(&store, Some("101"), "2025-03-31");
    assert_eq!(summary(&found), (1, "1 2025-03 2025-03".to_owned()));

    // What is known can be enough for the goal.
    assert_eq!(summary(&streaks(&store, Some("50"), "2025-02-28")).0, 2);
    let found = streaks(&store, Some("51"), "2025-02-28");
    assert_eq!(summary(&found).0, 1);

    // Later, it only matters if it can decide.
    let later = |goal| streaks(&store, goal, "2026-06-30").missing;
    assert_eq!(later(None), BTreeSet::new());
    assert_eq!(later(Some("50")), BTreeSet::new());
    assert_eq!(later(Some("51")), missing("2025-01-10"));
}

/// Every pair of months is tried, and each day of a month is looked at.
#[test]
fn random_purchases_match_an_independent_model() {
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut below = |limit: i32| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        i32::try_from(state % u64::try_from(limit).unwrap()).unwrap()
    };
    let mut lengths = BTreeSet::new();
    for case in 0..300 {
        let (mut store, account, asset) = store();
        let second = common::account("Second");
        store.add_account(&second).unwrap();
        let first_day = Date::constant(2023, 11, 1);
        let today = first_day + (60 + below(500)).days();
        let known_from = first_day + below(120).days();
        store
            .set_exchange_rate(&rate(&known_from.to_string(), "1.25"))
            .unwrap();
        let mut trades = Vec::new();
        for _ in 0..below(45) {
            let day = (first_day + below(600).days()).to_string();
            let price = (4 * (1 + below(50))).to_string();
            let own = if below(3) == 0 { &second } else { &account };
            let mut trade = buy(own, &asset, &day, "2", &price);
            if below(4) == 0 {
                trade.price_currency = Currency::Usd;
            }
            store.add_transaction(&trade).unwrap();
            trades.push(trade);
        }
        let goal = (below(3) > 0).then(|| Decimal::from(1 + below(300)));
        let scope = if below(2) == 0 {
            Scope::Portfolio
        } else {
            Scope::Account(account.id)
        };

        // By year and month: purchases, what is known of them, and whether that is all.
        let mut months: BTreeMap<String, (usize, Decimal, bool)> = BTreeMap::new();
        let mut day = first_day;
        while day <= today {
            let key = day.to_string()[..7].to_owned();
            let month = months.entry(key).or_insert((0, Decimal::ZERO, true));
            for trade in trades.iter().filter(|trade| trade.date == day) {
                if scope != Scope::Portfolio && trade.account != account.id {
                    continue;
                }
                month.0 += 1;
                let paid = trade.unit_price.get() * Decimal::TWO;
                if trade.price_currency == Currency::Eur {
                    month.1 += paid;
                } else if day >= known_from {
                    month.1 += paid * dec("0.8");
                } else {
                    month.2 = false;
                }
            }
            day = day.tomorrow().unwrap();
        }
        let counts: Vec<bool> = months
            .values()
            .map(|month| goal.map_or(month.0 > 0, |goal| month.1 >= goal))
            .collect();
        let is_streak = |from: usize, to: usize| counts[from..=to].iter().all(|counts| *counts);
        let last = counts.len() - 1;
        let mut longest = None;
        for to in 0..=last {
            for from in 0..=to {
                let is_longer = longest.is_none_or(|(a, b)| to - from >= b - a);
                if is_streak(from, to) && is_longer {
                    longest = Some((from, to));
                }
            }
        }
        let end = if counts[last] { last } else { last - 1 };
        let current = (0..=end).filter(|&from| is_streak(from, end)).count();
        let keys: Vec<_> = months.keys().collect();
        let longest =
            longest.map(|(from, to)| format!("{} {} {}", to - from + 1, keys[from], keys[to]));

        let goal = goal.map(|goal| Sum::new(goal).unwrap());
        let found = store.streaks(scope, goal, Currency::Eur, today).unwrap();
        let expected = (u32::try_from(current).unwrap(), longest.unwrap_or_default());
        assert_eq!(summary(&found), expected, "case {case}");
        lengths.insert(current);
        let shown = found.last_months.iter().rev().zip(months.values().rev());
        for (found, (purchases, amount, is_whole)) in shown {
            assert_eq!(found.purchases, *purchases, "case {case}");
            assert_eq!(found.amount, is_whole.then_some(*amount), "case {case}");
        }
    }
    assert!(lengths.len() > 4, "{lengths:?}");
}
