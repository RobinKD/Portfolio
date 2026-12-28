//! Fetched prices and rates: what is asked for, and what an answer may change.
#![cfg(test)]

mod common;

use std::collections::BTreeMap;

use common::{add_holding, asset, buy, clock, date, dec, price, rate, sell, split};
use jiff::ToSpan;
use portfolio_core::{
    Error, Period, PriceHistory, PriceRequest, Recorded, Scope, Store,
    domain::{
        Account, Amount, Asset, AssetId, Currency, Listing, Name, Origin, Rate, Source, Split,
        Transaction, TransactionKind,
    },
};
use rusqlite::Connection;

const TODAY: &str = "2024-06-28";

fn listing(symbol: &str) -> Listing {
    Listing {
        source: Source::Yahoo,
        symbol: Name::new(symbol).unwrap(),
    }
}

/// A share bought on 2024-06-03 and linked.
fn linked(currency: Currency) -> (Store, Account, Asset) {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, asset) = add_holding(&mut store, currency);
    let purchase = buy(&account, &asset, "2024-06-03", "10", "1000");
    store.add_transaction(&purchase).unwrap();
    store.link_asset(asset.id, &listing("SHR")).unwrap();
    (store, account, asset)
}

fn request(store: &Store, asset: AssetId) -> PriceRequest {
    store.price_request(asset, date(TODAY)).unwrap().unwrap()
}

fn history(closes: &[(&str, &str)], splits: &[Split]) -> PriceHistory {
    let closes = closes
        .iter()
        .map(|(day, close)| (date(day), Amount::new(dec(close)).unwrap()));
    PriceHistory {
        closes: closes.collect(),
        splits: splits.to_vec(),
        ..PriceHistory::default()
    }
}

fn save(store: &mut Store, asset: &Asset, closes: &[(&str, &str)], splits: &[Split]) {
    let request = request(store, asset.id);
    let recorded = store.record_prices(&request, &history(closes, splits));
    assert_eq!(recorded.unwrap(), Recorded::Saved);
}

/// Day, price and whether it was fetched.
fn prices(store: &Store, asset: &Asset) -> Vec<(String, String, bool)> {
    let prices = store.prices(asset.id).unwrap().into_iter();
    let row = |p: portfolio_core::domain::PricePoint| {
        let fetched = p.origin == Origin::Fetched;
        (p.date.to_string(), p.price.get().to_string(), fetched)
    };
    prices.map(row).collect()
}

fn row(day: &str, price: &str, fetched: bool) -> (String, String, bool) {
    (day.to_owned(), price.to_owned(), fetched)
}

#[test]
fn asks_for_everything_once_then_for_the_last_days() {
    let (mut store, account, asset) = linked(Currency::Eur);
    assert_eq!(request(&store, asset.id).from(), date("2024-05-24"));
    let closes = [("2024-05-24", "9"), ("2024-06-27", "10")];
    save(&mut store, &asset, &closes, &[]);
    let latest = request(&store, asset.id);
    assert_eq!(latest.from(), date("2024-06-20"));
    assert_eq!(latest.whole().from(), date("2024-05-24"));

    // An older purchase needs older prices.
    let older = buy(&account, &asset, "2023-01-20", "1", "5");
    store.add_transaction(&older).unwrap();
    assert_eq!(request(&store, asset.id).from(), date("2023-01-10"));

    let other = common::asset("Other", Currency::Eur);
    store.add_asset(&other).unwrap();
    assert_eq!(store.price_request(other.id, date(TODAY)).unwrap(), None);
    store.link_asset(other.id, &listing("OTH")).unwrap();
    assert_eq!(request(&store, other.id).from(), date("2024-06-18"));
}

#[test]
fn a_followed_asset_needs_a_year_once() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let asset = asset("Followed", Currency::Eur);
    store.add_asset(&asset).unwrap();
    store.link_asset(asset.id, &listing("FOL")).unwrap();
    save(&mut store, &asset, &[("2024-06-27", "10")], &[]);
    assert_eq!(request(&store, asset.id).from(), date("2024-06-20"));

    // An answer to what was asked before the mark is not enough.
    let before = request(&store, asset.id);
    store.watch_asset(asset.id, true).unwrap();
    let outdated = store.record_prices(&before, &history(&[], &[])).unwrap();
    assert_eq!(outdated, Recorded::Outdated);
    assert_eq!(request(&store, asset.id).from(), date("2023-06-18"));
    let closes = [("2023-06-19", "8"), ("2024-06-27", "10")];
    save(&mut store, &asset, &closes, &[]);
    assert_eq!(request(&store, asset.id).from(), date("2024-06-20"));
    let later = store.price_request(asset.id, date("2024-07-05")).unwrap();
    assert_eq!(later.unwrap().from(), date("2024-06-20"));

    // Neither the end of it nor a new mark asks again for what is known.
    for watched in [false, true] {
        store.watch_asset(asset.id, watched).unwrap();
        assert_eq!(request(&store, asset.id).from(), date("2024-06-20"));
    }
    assert_eq!(prices(&store, &asset).len(), 2);
    // No amount is converted for it.
    let rates = store.rate_request(Currency::Usd, date(TODAY)).unwrap();
    assert_eq!(rates, None);
}

#[test]
fn a_followed_asset_that_is_held_needs_the_oldest_of_both() {
    let (mut store, account, asset) = linked(Currency::Eur);
    store.watch_asset(asset.id, true).unwrap();
    assert_eq!(request(&store, asset.id).from(), date("2023-06-18"));
    let older = buy(&account, &asset, "2023-01-20", "1", "5");
    store.add_transaction(&older).unwrap();
    assert_eq!(request(&store, asset.id).from(), date("2023-01-10"));
}

#[test]
fn a_year_never_replaces_the_history_of_a_position() {
    for kind in [TransactionKind::Buy, TransactionKind::ShortSell] {
        let mut store = Store::open_in_memory(clock()).unwrap();
        let (account, asset) = add_holding(&mut store, Currency::Eur);
        store.link_asset(asset.id, &listing("SHR")).unwrap();
        store.watch_asset(asset.id, true).unwrap();
        save(&mut store, &asset, &[("2024-06-27", "10")], &[]);

        // An older date than the year that was fetched, and nothing is held since long ago.
        let open = Transaction {
            kind,
            ..buy(&account, &asset, "2020-03-02", "5", "4")
        };
        let end = Transaction {
            kind: match kind {
                TransactionKind::Buy => TransactionKind::Sell,
                _ => TransactionKind::BuyBack,
            },
            ..buy(&account, &asset, "2021-03-02", "5", "4")
        };
        store.add_transaction(&open).unwrap();
        store.add_transaction(&end).unwrap();
        assert_eq!(request(&store, asset.id).from(), date("2020-02-21"));
        let closes = [("2020-03-02", "4"), ("2024-06-27", "10")];
        save(&mut store, &asset, &closes, &[]);

        // A split asks for everything again, still from the first transaction.
        for watched in [true, false, true] {
            store.watch_asset(asset.id, watched).unwrap();
            let whole = request(&store, asset.id).whole();
            assert_eq!(whole.from(), date("2020-02-21"));
            let recorded = store.record_prices(&whole, &history(&closes, &[]));
            assert_eq!(recorded.unwrap(), Recorded::Saved);
            assert_eq!(prices(&store, &asset).len(), 2);
        }
    }
}

#[test]
fn what_the_user_entered_or_deleted_stays() {
    let (mut store, _, asset) = linked(Currency::Eur);
    store.set_price(&price(&asset, "2024-06-04", "1")).unwrap();
    store.set_price(&price(&asset, "2024-06-05", "2")).unwrap();
    store.delete_price(asset.id, date("2024-06-05")).unwrap();
    let days = [
        "2024-06-03",
        "2024-06-04",
        "2024-06-05",
        "2024-06-06",
        "2024-06-07",
    ];
    let closes = days.map(|day| (day, "10"));
    save(&mut store, &asset, &closes, &[]);
    // Deleting or replacing a fetched price is a decision of the user too.
    store.delete_price(asset.id, date("2024-06-06")).unwrap();
    store.set_price(&price(&asset, "2024-06-07", "3")).unwrap();
    save(&mut store, &asset, &closes, &[]);
    let expected = [
        row("2024-06-03", "10", true),
        row("2024-06-04", "1", false),
        row("2024-06-07", "3", false),
    ];
    assert_eq!(prices(&store, &asset), expected);
}

#[test]
fn identical_values_change_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("portfolio.db");
    let mut store = Store::open(&path, clock()).unwrap();
    let (_, asset) = add_holding(&mut store, Currency::Eur);
    store.link_asset(asset.id, &listing("SHR")).unwrap();
    let raw = Connection::open(&path).unwrap();
    let stamps = || -> Vec<String> {
        let sql = "SELECT updated_at FROM price UNION ALL SELECT updated_at FROM market_link";
        let mut statement = raw.prepare(sql).unwrap();
        let rows = statement.query_map([], |row| row.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    };
    let last_change = |store: &Store| store.summary().unwrap().last_change;
    let closes = [("2024-06-26", "10"), ("2024-06-27", "11")];
    save(&mut store, &asset, &closes, &[]);
    let (before, changed) = (stamps(), last_change(&store));
    save(&mut store, &asset, &closes, &[]);
    store.link_asset(asset.id, &listing("SHR")).unwrap();
    assert_eq!(stamps(), before);
    save(&mut store, &asset, &[("2024-06-27", "12")], &[]);
    let after = stamps();
    assert_eq!((&after[0], &after[2]), (&before[0], &before[2]));
    assert!(after[1] > before[1]);
    // The user changed nothing.
    assert_eq!(last_change(&store), changed);
}

#[test]
fn an_answer_to_an_old_question_is_not_recorded() {
    let answer = history(&[("2024-06-27", "10")], &[]);
    let changes: [fn(&mut Store, &Account, &Asset); 5] = [
        |store, _, asset| store.unlink_asset(asset.id).unwrap(),
        |store, _, asset| store.link_asset(asset.id, &listing("NEW")).unwrap(),
        |store, account, asset| {
            let older = buy(account, asset, "2023-01-20", "1", "5");
            store.add_transaction(&older).unwrap();
        },
        |store, _, asset| {
            let transactions = store.transactions(Scope::Portfolio).unwrap();
            store.delete_transaction(transactions[0].id).unwrap();
            store.delete_asset(asset.id).unwrap();
        },
        |store, _, asset| {
            store.unlink_asset(asset.id).unwrap();
            let mut asset = asset.clone();
            asset.currency = Currency::Usd;
            store.update_asset(&asset).unwrap();
            store.link_asset(asset.id, &listing("SHR")).unwrap();
        },
    ];
    for (index, change) in changes.into_iter().enumerate() {
        let (mut store, account, asset) = linked(Currency::Eur);
        let request = request(&store, asset.id);
        change(&mut store, &account, &asset);
        let recorded = store.record_prices(&request, &answer).unwrap();
        assert_eq!(recorded, Recorded::Outdated, "{index}");
        assert!(store.prices(asset.id).unwrap().is_empty(), "{index}");
    }
}

#[test]
fn another_listing_never_mixes_with_the_old_one() {
    let (mut store, _, asset) = linked(Currency::Eur);
    store.set_price(&price(&asset, "2024-06-04", "1")).unwrap();
    let old_split = split(&asset, "2024-06-10", 2, 1);
    save(&mut store, &asset, &[("2024-06-26", "10")], &[old_split]);
    let mut dollars = asset.clone();
    dollars.currency = Currency::Usd;
    assert!(matches!(
        store.update_asset(&dollars),
        Err(Error::CurrencyLinked)
    ));

    // Without a link, the last known prices stay.
    store.unlink_asset(asset.id).unwrap();
    assert_eq!(store.links().unwrap(), BTreeMap::new());
    assert_eq!(prices(&store, &asset).len(), 2);
    store.link_asset(asset.id, &listing("SHR")).unwrap();
    assert_eq!(request(&store, asset.id).from(), date("2024-06-19"));

    store.link_asset(asset.id, &listing("NEW")).unwrap();
    assert_eq!(prices(&store, &asset), [row("2024-06-04", "1", false)]);
    assert_eq!(store.pending_splits().unwrap(), []);
    assert_eq!(request(&store, asset.id).from(), date("2024-05-24"));
    // The deletion was not by hand: the new listing can have a price on the same day.
    save(&mut store, &asset, &[("2024-06-26", "20")], &[]);
    assert_eq!(prices(&store, &asset)[1], row("2024-06-26", "20", true));
}

#[test]
fn fetched_prices_do_not_survive_a_change_of_currency() {
    // A coin has the same identifier in every currency, and the two can be worth about the same.
    let (mut store, _, mut asset) = linked(Currency::Eur);
    store.set_price(&price(&asset, "2024-06-04", "1")).unwrap();
    let closes = [("2024-05-24", "100"), ("2024-06-27", "100")];
    save(&mut store, &asset, &closes, &[]);
    store.unlink_asset(asset.id).unwrap();
    asset.currency = Currency::Usd;
    store.update_asset(&asset).unwrap();
    store.link_asset(asset.id, &listing("SHR")).unwrap();
    assert_eq!(prices(&store, &asset), [row("2024-06-04", "1", false)]);
    assert_eq!(request(&store, asset.id).from(), date("2024-05-24"));
}

#[test]
fn a_new_split_is_reported_and_needs_the_whole_history() {
    let (mut store, _, asset) = linked(Currency::Eur);
    let before = [("2024-05-24", "1000"), ("2024-06-05", "1200")];
    save(&mut store, &asset, &before, &[]);
    let ten = split(&asset, "2024-06-10", 10, 1);
    let recent = history(&[("2024-06-10", "121")], &[ten]);
    let latest = request(&store, asset.id);
    let recorded = store.record_prices(&latest, &recent).unwrap();
    assert_eq!(recorded, Recorded::WholeNeeded);
    assert_eq!(prices(&store, &asset).len(), 2);

    // The day that the source no longer has is not adjusted: it goes.
    let adjusted = history(&[("2024-06-05", "120"), ("2024-06-10", "121")], &[ten]);
    let recorded = store.record_prices(&latest.whole(), &adjusted).unwrap();
    assert_eq!(recorded, Recorded::Saved);
    let expected = [
        row("2024-06-05", "120", true),
        row("2024-06-10", "121", true),
    ];
    assert_eq!(prices(&store, &asset), expected);

    let [pending] = store.pending_splits().unwrap()[..] else {
        panic!("one split expected");
    };
    assert_eq!(pending.split, ten);
    assert_eq!(
        (pending.held_before, pending.held_after),
        (dec("10"), dec("100"))
    );
    let value = |store: &Store| {
        let period = Period::new(date("2024-06-03"), date(TODAY)).unwrap();
        let result = store.performance(Scope::Portfolio, period, Currency::Eur);
        result.unwrap().market_value
    };
    assert_eq!(value(&store), dec("1210"));
    store.apply_reported_split(asset.id, ten.date).unwrap();
    assert_eq!(value(&store), dec("12100"));
    assert_eq!(store.pending_splits().unwrap(), []);
    assert_eq!(store.splits(asset.id).unwrap(), [ten]);
    // Known now: the last days are enough.
    save(&mut store, &asset, &[("2024-06-10", "121")], &[ten]);
}

#[test]
fn an_ignored_split_stays_ignored() {
    let (mut store, account, asset) = linked(Currency::Eur);
    let ten = split(&asset, "2024-06-10", 10, 1);
    save(&mut store, &asset, &[("2024-06-10", "121")], &[ten]);
    store.ignore_reported_split(asset.id, ten.date).unwrap();
    assert_eq!(store.pending_splits().unwrap(), []);
    // Also when the whole history is fetched again, even from another exchange a day later.
    let older = buy(&account, &asset, "2023-01-20", "1", "5");
    store.add_transaction(&older).unwrap();
    save(&mut store, &asset, &[("2024-06-10", "121")], &[ten]);
    store.link_asset(asset.id, &listing("NEW")).unwrap();
    let later = split(&asset, "2024-06-11", 20, 2);
    save(&mut store, &asset, &[("2024-06-10", "121")], &[later]);
    assert_eq!(store.pending_splits().unwrap(), []);
    // Another ratio is another split.
    store.link_asset(asset.id, &listing("SHR")).unwrap();
    let other = split(&asset, "2024-06-10", 5, 1);
    save(&mut store, &asset, &[("2024-06-10", "121")], &[other]);
    assert_eq!(store.pending_splits().unwrap()[0].split, other);
    assert!(matches!(
        store.ignore_reported_split(asset.id, date("2024-06-12")),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn only_splits_that_matter_are_reported() {
    let (mut store, _, asset) = linked(Currency::Eur);
    let account = &store.accounts().unwrap()[0];
    let sale = sell(account, &asset, "2024-06-19", "1", "100");
    store.add_transaction(&sale).unwrap();
    // Entered by the user a day later; before the purchase; not in effect yet.
    store
        .set_split(&split(&asset, "2024-06-11", 10, 1))
        .unwrap();
    let splits = [
        split(&asset, "2024-05-30", 3, 1),
        split(&asset, "2024-06-03", 2, 1),
        split(&asset, "2024-06-10", 10, 1),
        split(&asset, "2024-07-01", 4, 1),
    ];
    save(&mut store, &asset, &[("2024-06-10", "121")], &splits);
    assert_eq!(store.pending_splits().unwrap(), []);

    // A split of the user on the same day with another ratio is never replaced.
    let taken = split(&asset, "2024-06-20", 2, 1);
    store.set_split(&taken).unwrap();
    let reported = split(&asset, "2024-06-20", 3, 1);
    let latest = request(&store, asset.id).whole();
    let answer = history(&[("2024-06-10", "121")], &[splits[2], reported]);
    let recorded = store.record_prices(&latest, &answer).unwrap();
    assert_eq!(recorded, Recorded::Saved);
    // Bought before the 10-for-1 split.
    assert_eq!(store.pending_splits().unwrap()[0].held_after, dec("297"));
    assert!(matches!(
        store.apply_reported_split(asset.id, taken.date),
        Err(Error::DateTaken(_))
    ));
}

#[test]
fn prices_adjusted_without_a_report_need_the_whole_history() {
    let (mut store, _, asset) = linked(Currency::Eur);
    let closes = [("2024-06-25", "100"), ("2024-06-27", "100")];
    save(&mut store, &asset, &closes, &[]);
    let latest = request(&store, asset.id);
    let half = history(&[("2024-06-25", "50"), ("2024-06-28", "51")], &[]);
    let recorded = store.record_prices(&latest, &half).unwrap();
    assert_eq!(recorded, Recorded::WholeNeeded);
    // A correction, and a last price from before the close, are nothing special.
    let closes = [("2024-06-25", "100.5"), ("2024-06-27", "50")];
    save(&mut store, &asset, &closes, &[]);
}

#[test]
fn older_prices_than_the_source_gives_are_kept() {
    let (mut store, account, asset) = linked(Currency::Eur);
    let closes = [
        ("2024-05-24", "8"),
        ("2024-06-25", "10"),
        ("2024-06-27", "9"),
    ];
    save(&mut store, &asset, &closes, &[]);
    let older = buy(&account, &asset, "2020-01-20", "1", "5");
    store.add_transaction(&older).unwrap();
    let limited = [("2024-06-25", "10"), ("2024-06-28", "11")];
    save(&mut store, &asset, &limited, &[]);
    let days: Vec<_> = prices(&store, &asset).into_iter().map(|p| p.0).collect();
    assert_eq!(days, ["2024-05-24", "2024-06-25", "2024-06-28"]);
    // The source was asked for everything: once is enough.
    assert_eq!(request(&store, asset.id).from(), date("2024-06-21"));
}

#[test]
fn a_price_given_back_to_the_source_returns_with_the_next_update() {
    let (mut store, _, asset) = linked(Currency::Eur);
    let closes = ["2024-05-24", "2024-05-27", "2024-06-04", "2024-06-05"];
    let closes = closes.map(|day| (day, "10"));
    let recent = [("2024-06-20", "10"), ("2024-06-27", "10")];
    let all: Vec<_> = closes.into_iter().chain(recent).collect();
    save(&mut store, &asset, &all, &[]);
    store.set_price(&price(&asset, "2024-05-24", "1")).unwrap();
    store.set_price(&price(&asset, "2024-06-04", "2")).unwrap();
    store.delete_price(asset.id, date("2024-06-05")).unwrap();
    assert_eq!(
        store.deleted_prices(asset.id).unwrap(),
        [date("2024-06-05")]
    );
    // An answer that is on its way asked for the last days only.
    let before = request(&store, asset.id);
    assert_eq!(before.from(), date("2024-06-20"));
    for day in ["2024-06-04", "2024-06-05"] {
        store.restore_fetched_price(asset.id, date(day)).unwrap();
    }
    let answer = history(&recent, &[]);
    let recorded = store.record_prices(&before, &answer).unwrap();
    assert_eq!(recorded, Recorded::Outdated);

    // Until the update, the day has no price of its own, and nothing counts as deleted by hand.
    assert_eq!(store.deleted_prices(asset.id).unwrap(), []);
    let used = store.price_on(asset.id, date("2024-06-05")).unwrap();
    assert_eq!(used.unwrap().date, date("2024-05-27"));
    let again = request(&store, asset.id);
    assert_eq!(again.from(), date("2024-05-24"));
    assert_eq!(again, request(&store, asset.id), "asked until it is saved");
    save(&mut store, &asset, &all, &[]);
    let mut expected = all.clone().into_iter();
    let first = expected.next().map(|(day, _)| row(day, "1", false));
    let others = expected.map(|(day, close)| row(day, close, true));
    let expected: Vec<_> = first.into_iter().chain(others).collect();
    assert_eq!(prices(&store, &asset), expected);
    // Once is enough.
    assert_eq!(request(&store, asset.id).from(), date("2024-06-20"));

    // By hand again: the correction stays.
    store.set_price(&price(&asset, "2024-06-04", "3")).unwrap();
    save(&mut store, &asset, &all, &[]);
    assert_eq!(prices(&store, &asset)[2], row("2024-06-04", "3", false));
}

#[test]
fn a_day_that_the_source_does_not_have_stays_without_a_price() {
    let (mut store, _, asset) = linked(Currency::Eur);
    let closes = [("2024-06-05", "10"), ("2024-06-27", "11")];
    save(&mut store, &asset, &closes, &[]);
    // A Saturday.
    let saturday = price(&asset, "2024-06-08", "2");
    store.set_price(&saturday).unwrap();
    store
        .restore_fetched_price(asset.id, saturday.date)
        .unwrap();
    save(&mut store, &asset, &closes, &[]);
    let expected = closes.map(|(day, close)| row(day, close, true));
    assert_eq!(prices(&store, &asset), expected);
    assert_eq!(request(&store, asset.id).from(), date("2024-06-20"));
}

#[test]
fn a_day_before_the_purchases_is_fetched_again_too() {
    let (mut store, _, asset) = linked(Currency::Eur);
    let old = price(&asset, "2023-02-01", "2");
    store.set_price(&old).unwrap();
    assert_eq!(request(&store, asset.id).from(), date("2024-05-24"));
    store.restore_fetched_price(asset.id, old.date).unwrap();
    assert_eq!(request(&store, asset.id).from(), old.date);
    let closes = [("2023-02-01", "3"), ("2024-06-27", "11")];
    save(&mut store, &asset, &closes, &[]);
    assert_eq!(prices(&store, &asset)[0], row("2023-02-01", "3", true));
    assert_eq!(request(&store, asset.id).from(), date("2024-06-20"));
}

#[test]
fn only_a_price_by_hand_of_a_linked_asset_can_be_given_back() {
    let (mut store, _, asset) = linked(Currency::Eur);
    save(&mut store, &asset, &[("2024-06-05", "10")], &[]);
    let day = date("2024-06-05");
    let refused = |store: &mut Store, day| {
        let result = store.restore_fetched_price(asset.id, day);
        assert!(matches!(result, Err(Error::NotFound(_))), "{result:?}");
    };
    refused(&mut store, day);
    refused(&mut store, date("2024-06-06"));
    // Nothing would bring back a price: the one by hand stays.
    store.set_price(&price(&asset, "2024-06-05", "2")).unwrap();
    store.unlink_asset(asset.id).unwrap();
    refused(&mut store, day);
    assert_eq!(prices(&store, &asset), [row("2024-06-05", "2", false)]);
}

#[test]
fn rates_are_fetched_only_when_an_amount_is_converted() {
    let today = date(TODAY);
    let (mut store, account, _) = linked(Currency::Eur);
    assert_eq!(store.rate_request(Currency::Eur, today).unwrap(), None);
    let from = |store: &Store, currency| {
        let request = store.rate_request(currency, today).unwrap().unwrap();
        request.from.to_string()
    };
    assert_eq!(from(&store, Currency::Usd), "2024-05-24");
    // An asset without transactions needs no rate; one with an older purchase needs older ones.
    let dollars = asset("Dollars", Currency::Usd);
    store.add_asset(&dollars).unwrap();
    assert_eq!(store.rate_request(Currency::Eur, today).unwrap(), None);
    let purchase = buy(&account, &dollars, "2002-03-01", "1", "5");
    store.add_transaction(&purchase).unwrap();
    assert_eq!(from(&store, Currency::Eur), "2003-12-01");

    store.set_exchange_rate(&rate("2024-06-26", "9")).unwrap();
    store.set_exchange_rate(&rate("2024-06-25", "9")).unwrap();
    store.delete_exchange_rate(date("2024-06-25")).unwrap();
    let request = store.rate_request(Currency::Eur, today).unwrap().unwrap();
    let one = Rate::new(dec("1.07")).unwrap();
    // The source has no gap longer than a few holidays.
    let days = date("2003-12-01").series(7.days());
    let days = days.take_while(|&day| day < date("2024-06-25"));
    let last = ["2024-06-25", "2024-06-26", "2024-06-27"].map(date);
    let rates: BTreeMap<_, _> = days.chain(last).map(|day| (day, one)).collect();
    let recorded = store.record_rates(request, &rates).unwrap();
    assert_eq!(recorded, Recorded::Saved);
    let saved = store.exchange_rates().unwrap();
    assert_eq!(saved.len(), rates.len() - 1);
    let known = [&saved[..1], &saved[saved.len() - 2..]].concat();
    let saved: Vec<_> = known
        .iter()
        .map(|r| format!("{} {}", r.date, r.usd_per_eur.get()))
        .collect();
    assert_eq!(
        saved,
        ["2003-12-01 1.07", "2024-06-26 9", "2024-06-27 1.07"]
    );
    assert_eq!(from(&store, Currency::Eur), "2024-06-20");
    let recorded = store.record_rates(request, &rates).unwrap();
    assert_eq!(recorded, Recorded::Outdated);
}

#[test]
fn a_price_or_fee_in_the_other_currency_needs_rates() {
    let today = date(TODAY);
    let (mut store, account, share) = linked(Currency::Eur);
    let needed = |store: &Store| store.rate_request(Currency::Eur, today).unwrap().is_some();
    let mut purchase = buy(&account, &share, "2024-06-04", "1", "5");
    purchase.fee_currency = Currency::Usd;
    // Nothing converts a fee of zero.
    store.add_transaction(&purchase).unwrap();
    assert!(!needed(&store));
    purchase.fee = Amount::new(dec("1")).unwrap();
    store.update_transaction(&purchase).unwrap();
    assert!(needed(&store));
    purchase.fee_currency = Currency::Eur;
    purchase.price_currency = Currency::Usd;
    store.update_transaction(&purchase).unwrap();
    assert!(needed(&store));
}

#[test]
fn a_report_gives_the_same_results_as_each_scope_alone() {
    let (mut store, account, share) = linked(Currency::Usd);
    let second = common::account("Second");
    store.add_account(&second).unwrap();
    let purchase = buy(&second, &share, "2024-06-04", "2", "7");
    store.add_transaction(&purchase).unwrap();
    store.set_price(&price(&share, "2024-06-20", "8")).unwrap();
    store.set_exchange_rate(&rate("2024-06-01", "1.1")).unwrap();
    let period = Period::new(date("2024-06-04"), date(TODAY)).unwrap();
    store.set_price(&price(&share, "2024-06-03", "6")).unwrap();
    let report = store.report(period, Currency::Eur).unwrap();
    for scope in [
        Scope::Portfolio,
        Scope::Account(account.id),
        Scope::Asset(share.id),
        Scope::Holding(second.id, share.id),
    ] {
        let alone = store.performance(scope, period, Currency::Eur).unwrap();
        assert_eq!(report.performance(scope).unwrap(), alone);
    }
    assert_eq!(
        report.closing_price(share.id),
        Some(price(&share, "2024-06-20", "8"))
    );
}
