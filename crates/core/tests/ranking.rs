//! The best and the worst assets of a period.

#[cfg(test)]
mod common;
#[cfg(test)]
#[path = "common/received.rs"]
mod received;
#[cfg(test)]
#[path = "common/short.rs"]
mod short;

use std::collections::BTreeSet;

use common::{account, add_holding, asset, buy, clock, date, dec, price, rate, sell, split};
use portfolio_core::{
    Error, Performance, Period, RankedAsset, Ranking, RankingOrder, Scope, Store,
    domain::{Account, Asset, AssetId, Currency},
};
use received::{dividend, interest};
use rust_decimal::Decimal;
use short::{buy_back, short_sell};

#[cfg(test)]
fn ranking(store: &Store, scope: Scope, start: &str, end: &str) -> Ranking {
    let period = Period::new(date(start), date(end)).unwrap();
    let report = store.report(period, Currency::Eur).unwrap();
    report.ranking(scope).unwrap()
}

#[cfg(test)]
fn add_asset(store: &mut Store, name: &str) -> Asset {
    let asset = asset(name, Currency::Eur);
    store.add_asset(&asset).unwrap();
    asset
}

#[cfg(test)]
fn ids(ranked: &[&RankedAsset]) -> Vec<AssetId> {
    ranked.iter().map(|ranked| ranked.asset).collect()
}

/// Buys one unit of each new asset at 100, and gives it a price that makes this gain.
#[cfg(test)]
fn with_gains(gains: &[i64]) -> (Store, Vec<AssetId>) {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let broker = account("Broker");
    store.add_account(&broker).unwrap();
    let add = |gain: &i64| {
        let asset = add_asset(&mut store, &format!("Gain {gain}"));
        let bought = buy(&broker, &asset, "2024-01-10", "1", "100");
        store.add_transaction(&bought).unwrap();
        let close = (100 + gain).to_string();
        store
            .set_price(&price(&asset, "2024-01-31", &close))
            .unwrap();
        asset.id
    };
    let assets = gains.iter().map(add).collect();
    (store, assets)
}

#[test]
fn few_assets_are_split_at_zero_and_many_are_not() {
    let check = |gains: &[i64], best: &[usize], worst: &[usize], others: &[usize]| {
        let (store, assets) = with_gains(gains);
        let found = ranking(&store, Scope::Portfolio, "2024-01-01", "2024-01-31");
        let at = |places: &[usize]| places.iter().map(|&at| assets[at]).collect::<Vec<_>>();
        for order in [RankingOrder::NetGain, RankingOrder::Return] {
            let ends = found.ends(order);
            assert_eq!(ids(&ends.best), at(best), "best of {gains:?}");
            assert_eq!(ids(&ends.worst), at(worst), "worst of {gains:?}");
            assert_eq!(ids(&ends.others), at(others), "others of {gains:?}");
        }
    };
    check(&[], &[], &[], &[]);
    check(&[0], &[], &[], &[0]);
    check(&[5, -5, 0, 9, -9], &[3, 0], &[4, 1], &[2]);
    check(&[1, 2, 3], &[2, 1, 0], &[], &[]);
    let nine = [1, 2, 3, 4, 5, 6, 7, 8, -1];
    check(&nine, &[7, 6, 5, 4, 3], &[8], &[2, 1, 0]);
    let ten = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
    check(&ten, &[9, 8, 7, 6, 5], &[0, 1, 2, 3, 4], &[]);
    let eleven = [-1, -2, -3, -4, -5, -6, -7, -8, -9, -10, -11];
    check(&eleven, &[0, 1, 2, 3, 4], &[10, 9, 8, 7, 6], &[5]);
}

/// The first asset gains 30 on 200, in two accounts. The second one loses 20 on 100 and is sold in
/// full. The third one is sold short and gains 25. The fourth one was sold before the period, and the
/// fifth one is only watched.
#[cfg(test)]
fn varied() -> (Store, [Account; 2], [Asset; 5]) {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (first, held) = add_holding(&mut store, Currency::Eur);
    let second = account("Second");
    store.add_account(&second).unwrap();
    let [sold, owed, closed, watched] =
        ["Sold", "Owed", "Closed", "Watched"].map(|name| add_asset(&mut store, name));
    store.watch_asset(watched.id, true).unwrap();
    for trade in [
        buy(&first, &closed, "2023-05-02", "1", "10"),
        sell(&first, &closed, "2023-12-31", "1", "40"),
        buy(&first, &held, "2024-01-05", "1", "100"),
        buy(&second, &held, "2024-01-05", "1", "100"),
        buy(&second, &sold, "2024-01-05", "1", "100"),
        sell(&second, &sold, "2024-01-20", "1", "80"),
        short_sell(&first, &owed, "2024-01-05", "1", "100"),
        // After the period.
        buy(&first, &watched, "2024-02-01", "1", "100"),
    ] {
        store.add_transaction(&trade).unwrap();
    }
    for (asset, close) in [
        (&held, "115"),
        (&owed, "75"),
        (&watched, "7"),
        (&closed, "9"),
    ] {
        store.set_price(&price(asset, "2024-01-31", close)).unwrap();
    }
    (store, [first, second], [held, sold, owed, closed, watched])
}

#[test]
fn counts_each_asset_of_the_period_once() {
    let (mut store, [first, second], [held, sold, owed, closed, _]) = varied();
    // Nothing of it is left to split.
    store
        .set_split(&split(&closed, "2024-01-10", 2, 1))
        .unwrap();
    let interest = interest(&second, "2024-01-15", "5", "1");
    store.add_income(&interest).unwrap();
    let found = ranking(&store, Scope::Portfolio, "2024-01-01", "2024-01-31");
    let ends = found.ends(RankingOrder::NetGain);
    assert_eq!(ids(&ends.best), [held.id, owed.id]);
    assert_eq!(ids(&ends.worst), [sold.id]);
    assert!(ends.others.is_empty() && found.left_out.is_empty());
    let gains = ends.best.iter().chain(&ends.worst);
    let gains: Vec<_> = gains
        .map(|ranked| (ranked.performance.net_gain, ranked.short))
        .collect();
    let expected = [(dec("30"), false), (dec("25"), true), (dec("-20"), false)];
    assert_eq!(gains, expected);
    assert_eq!(found.assets_gain, Some(dec("35")));
    assert_eq!(found.interest, Some(dec("4")));
    assert_eq!(found.net_gain, Some(dec("39")));
    // By return: 25 on 100, 30 on 200, -20 on 100.
    let ends = found.ends(RankingOrder::Return);
    assert_eq!(ids(&ends.best), [owed.id, held.id]);
    assert_eq!(ends.best[1].performance.return_percent, Some(dec("15")));

    let of_first = ranking(&store, Scope::Account(first.id), "2024-01-01", "2024-01-31");
    let ends = of_first.ends(RankingOrder::NetGain);
    assert_eq!(ids(&ends.best), [owed.id, held.id]);
    assert_eq!(ends.best[1].performance.net_gain, dec("15"));
    assert_eq!(of_first.interest, Some(Decimal::ZERO));
    assert_eq!(of_first.net_gain, Some(dec("40")));

    // On its last day, an asset still counts.
    let older = ranking(&store, Scope::Portfolio, "2023-12-31", "2023-12-31");
    assert_eq!(older.assets.len() + older.left_out.len(), 1);
    let before = ranking(&store, Scope::Portfolio, "2023-01-01", "2023-05-01");
    assert!(before.assets.is_empty());
    assert_eq!(before.net_gain, Some(Decimal::ZERO));

    // Once bought back, what was owed stays marked for the period of the purchase only.
    let back = buy_back(&first, &owed, "2024-02-05", "1", "75");
    store.add_transaction(&back).unwrap();
    let short = |start, end| {
        let found = ranking(&store, Scope::Portfolio, start, end);
        let mut assets = found.assets.into_iter();
        let ranked = assets.find(|ranked| ranked.asset == owed.id);
        ranked.map(|ranked| ranked.short)
    };
    assert_eq!(short("2024-02-01", "2024-02-28"), Some(true));
    assert_eq!(short("2024-02-06", "2024-02-28"), None);
}

#[test]
fn what_has_no_return_or_no_result_is_told_apart() {
    let (mut store, [first, _], [held, _, _, closed, watched]) = varied();
    // Paid after the sale of everything: a gain without any capital.
    store
        .add_income(&dividend(&first, &closed, "2024-01-15", "3", "0"))
        .unwrap();
    let unknown = add_asset(&mut store, "Unknown");
    store
        .add_transaction(&buy(&first, &unknown, "2024-01-10", "1", "10"))
        .unwrap();
    let found = ranking(&store, Scope::Portfolio, "2024-01-01", "2024-01-31");
    let paid = found.assets.iter().find(|ranked| ranked.asset == closed.id);
    let paid = paid.unwrap();
    assert_eq!(paid.performance.net_gain, dec("3"));
    assert_eq!(paid.performance.return_percent, None);
    assert!(ids(&found.ends(RankingOrder::NetGain).best).contains(&closed.id));
    let by_return = found.ends(RankingOrder::Return);
    let mut listed = by_return.best;
    listed.extend(by_return.worst);
    listed.extend(by_return.others);
    assert_eq!(listed.len(), 3);
    assert!(!ids(&listed).contains(&closed.id));

    let [left_out] = found.left_out.as_slice() else {
        panic!("{:?}", found.left_out);
    };
    assert_eq!(left_out.asset, Some(unknown.id));
    assert!(matches!(left_out.error, Error::MissingData(_)));
    // The others keep their figures, but the total is not known.
    assert_eq!(found.assets_gain, Some(dec("38")));
    assert_eq!(found.net_gain, None);
    assert!(!found.assets.iter().any(|ranked| ranked.asset == watched.id));

    // Interest in dollars without a rate only leaves out itself.
    let mut dollars = interest(&first, "2024-01-15", "5", "0");
    dollars.currency = Currency::Usd;
    store.add_income(&dollars).unwrap();
    let found = ranking(&store, Scope::Portfolio, "2024-01-01", "2024-01-31");
    assert_eq!(found.interest, None);
    assert!(
        found
            .left_out
            .iter()
            .any(|left_out| left_out.asset.is_none())
    );
    assert_eq!(found.assets_gain, Some(dec("38")));
    store
        .set_exchange_rate(&rate("2024-01-10", "1.25"))
        .unwrap();
    let found = ranking(&store, Scope::Portfolio, "2024-01-01", "2024-01-31");
    assert_eq!(found.interest, Some(dec("4")));

    // The price of the end is more than a week old in March, and so is the one of the start.
    let found = ranking(&store, Scope::Portfolio, "2024-03-01", "2024-03-31");
    assert_eq!(found.old_prices[&held.id], date("2024-01-31"));
    assert_eq!(found.old_opening[&held.id], date("2024-01-31"));
}

#[test]
fn a_result_that_is_too_large_only_hides_its_own_asset() {
    let (mut store, [first, _], _) = varied();
    let huge = add_asset(&mut store, "Huge");
    let bought = buy(&first, &huge, "2024-01-10", "2", &Decimal::MAX.to_string());
    store.add_transaction(&bought).unwrap();
    let found = ranking(&store, Scope::Portfolio, "2024-01-01", "2024-01-31");
    let [left_out] = found.left_out.as_slice() else {
        panic!("{:?}", found.left_out);
    };
    assert_eq!(left_out.asset, Some(huge.id));
    assert!(matches!(left_out.error, Error::Overflow));
    assert_eq!((found.assets_gain, found.net_gain), (Some(dec("35")), None));
}

/// Takes the greatest value left again and again, instead of sorting.
#[cfg(test)]
fn take(values: &mut Vec<f64>, sign: f64, is_few: bool) -> Vec<f64> {
    let mut taken = Vec::new();
    while taken.len() < 5 && !values.is_empty() {
        let mut best = 0;
        for place in 1..values.len() {
            if values[place] * sign > values[best] * sign {
                best = place;
            }
        }
        if is_few && values[best] * sign <= 0.0 {
            break;
        }
        taken.push(values.swap_remove(best));
    }
    taken
}

/// The order only: `short_model.rs` compares the figures with a model of their own.
#[test]
fn random_rankings_match_an_independent_model() {
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut below = |limit: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        i64::try_from(state % limit).unwrap()
    };
    let (mut few, mut many) = (0, 0);
    for case in 0..400 {
        let mut store = Store::open_in_memory(clock()).unwrap();
        let accounts = [account("One"), account("Two")];
        for account in &accounts {
            store.add_account(account).unwrap();
        }
        let mut expected = Vec::new();
        for number in 0..below(16) {
            let asset = add_asset(&mut store, &format!("Asset {number}"));
            // Few different prices, so that some gains are equal or zero.
            let (cost, close) = (1 + below(4), 1 + below(4));
            let close_text = close.to_string();
            store
                .set_price(&price(&asset, "2024-01-31", &close_text))
                .unwrap();
            let mut units = 0;
            for account in &accounts {
                let bought = 1 + below(3);
                let (quantity, cost) = (bought.to_string(), cost.to_string());
                let trade = buy(account, &asset, "2024-01-10", &quantity, &cost);
                store.add_transaction(&trade).unwrap();
                units += bought;
            }
            let number = |value: i64| f64::from(i32::try_from(value).unwrap());
            let percent = number(100 * (close - cost)) / number(cost);
            expected.push((number(units * (close - cost)), percent));
        }
        let found = ranking(&store, Scope::Portfolio, "2024-01-01", "2024-01-31");
        let total: f64 = expected.iter().map(|(gain, _)| gain).sum();
        assert_eq!(found.net_gain, Some(dec(&total.to_string())));
        assert_eq!(found.assets_gain, found.net_gain);
        for order in [RankingOrder::NetGain, RankingOrder::Return] {
            let is_gain = order == RankingOrder::NetGain;
            let values = expected.iter();
            let mut values: Vec<f64> = values
                .map(|&(gain, percent)| if is_gain { gain } else { percent })
                .collect();
            let is_few = values.len() < 10;
            *(if is_few { &mut few } else { &mut many }) += 1;
            let best = take(&mut values, 1.0, is_few);
            let worst = take(&mut values, -1.0, is_few);
            values.sort_by(|a, b| b.total_cmp(a));
            let ends = found.ends(order);
            let mut seen = BTreeSet::new();
            let lists = [
                (&ends.best, best),
                (&ends.worst, worst),
                (&ends.others, values),
            ];
            for (list, expected) in lists {
                assert_eq!(list.len(), expected.len(), "case {case} {order:?}");
                for (ranked, expected) in list.iter().zip(expected) {
                    assert!(seen.insert(ranked.asset), "twice in case {case}");
                    let Performance {
                        net_gain,
                        return_percent,
                        ..
                    } = ranked.performance;
                    let value = if is_gain {
                        net_gain
                    } else {
                        return_percent.unwrap()
                    };
                    let value: f64 = value.to_string().parse().unwrap();
                    assert!((value - expected).abs() < 1e-9, "case {case} {order:?}");
                }
            }
        }
    }
    assert!(few > 100 && many > 100, "{few} {many}");
}
