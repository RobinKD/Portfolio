//! Checking the alerts without the application, which may be open at the same time.
#![cfg(test)]

#[path = "common/alerts.rs"]
mod alerts;
mod common;

use std::{collections::BTreeMap, path::Path, thread};

use alerts::{alert, day_rule, gain_rule, price_rule, value_rule};
use common::{account, asset, buy, clock, date, dec, price, rate, sell, split};
use portfolio_core::{
    AlertNeeds, Answers, PriceHistory, PriceRequest, Recorded, Store,
    domain::{Amount, Asset, Currency, Listing, Name, Side, Source, Transaction, TransactionKind},
};
use rusqlite::Connection;

use Currency::{Eur, Usd};
use Side::{Above, Below};

const TODAY: &str = "2024-06-10";

fn open(path: &Path) -> Store {
    Store::open_current(path, clock()).unwrap().unwrap()
}

fn link(store: &mut Store, asset: &Asset) {
    let listing = Listing {
        source: Source::Yahoo,
        symbol: Name::new("TEST").unwrap(),
    };
    store.link_asset(asset.id, &listing).unwrap();
}

/// The whole history of an asset with one price for each day.
fn answer(store: &Store, asset: &Asset, prices: &[(&str, &str)]) -> (PriceRequest, PriceHistory) {
    let request = store.price_request(asset.id, date(TODAY)).unwrap().unwrap();
    let closes = prices
        .iter()
        .map(|(day, price)| (date(day), Amount::new(dec(price)).unwrap()));
    let history = PriceHistory {
        closes: closes.collect(),
        ..PriceHistory::default()
    };
    (request, history)
}

#[test]
fn only_what_the_alerts_look_at_is_needed() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let broker = account("Broker");
    store.add_account(&broker).unwrap();
    let [held, dollars, sold, other] = [
        ("Held", Eur),
        ("Dollars", Usd),
        ("Sold", Usd),
        ("Other", Eur),
    ]
    .map(|(name, currency)| asset(name, currency));
    for asset in [&held, &dollars, &sold, &other] {
        store.add_asset(asset).unwrap();
    }
    let needs = |store: &Store| store.alert_needs(date(TODAY)).unwrap();
    let add = |store: &mut Store, rule| {
        let alert = alert(rule);
        store.add_alert(&alert).unwrap();
        alert
    };
    for transaction in [
        buy(&broker, &held, "2024-01-02", "1", "10"),
        buy(&broker, &sold, "2024-01-02", "1", "10"),
        sell(&broker, &sold, "2024-01-03", "1", "10"),
    ] {
        store.add_transaction(&transaction).unwrap();
    }
    assert_eq!(needs(&store), None);

    let mut paused = add(&mut store, price_rule(&other, Above, "1", TODAY));
    let expected = AlertNeeds {
        assets: [other.id].into(),
        ..AlertNeeds::default()
    };
    assert_eq!(needs(&store), Some(expected));
    paused.paused = true;
    store.update_alert(&paused).unwrap();
    assert_eq!(needs(&store), None);

    // In one currency, the value of the portfolio and a gain need no rate.
    add(&mut store, value_rule(Above, "1", Eur));
    add(&mut store, gain_rule(&held, Below, "1"));
    let mut expected = AlertNeeds {
        assets: [held.id].into(),
        ..AlertNeeds::default()
    };
    assert_eq!(needs(&store), Some(expected.clone()));
    let mut purchase = buy(&broker, &held, "2024-01-02", "1", "10");
    purchase.price_currency = Usd;
    store.add_transaction(&purchase).unwrap();
    expected.currencies.insert(Eur);
    assert_eq!(needs(&store), Some(expected.clone()));
    store.delete_transaction(purchase.id).unwrap();
    let purchase = buy(&broker, &dollars, "2024-01-02", "1", "10");
    store.add_transaction(&purchase).unwrap();
    add(&mut store, day_rule(&sold, Below, "1"));
    expected.assets.extend([dollars.id, sold.id]);
    assert_eq!(needs(&store), Some(expected));
}

#[test]
fn a_short_sale_in_another_currency_needs_its_rate() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (broker, share) = common::add_holding(&mut store, Eur);
    store
        .add_alert(&alert(value_rule(Above, "1", Eur)))
        .unwrap();
    let mut sale = Transaction {
        kind: TransactionKind::ShortSell,
        ..buy(&broker, &share, "2024-01-02", "1", "10")
    };
    store.add_transaction(&sale).unwrap();
    for currency in [None, Some(Usd)] {
        sale.price_currency = currency.unwrap_or(Eur);
        store.update_transaction(&sale).unwrap();
        let expected = AlertNeeds {
            assets: [share.id].into(),
            currencies: currency.map(|_| Eur).into_iter().collect(),
        };
        assert_eq!(store.alert_needs(date(TODAY)).unwrap(), Some(expected));
    }
}

#[test]
fn answers_are_recorded_and_checked_together() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("portfolio.db");
    let mut app = Store::open(&path, clock()).unwrap();
    let (broker, share) = common::add_holding(&mut app, Usd);
    let purchase = buy(&broker, &share, "2024-06-03", "10", "100");
    app.add_transaction(&purchase).unwrap();
    app.set_price(&price(&share, "2024-06-05", "100")).unwrap();
    link(&mut app, &share);
    let gone = asset("Gone", Eur);
    app.add_asset(&gone).unwrap();
    link(&mut app, &gone);
    for rule in [
        price_rule(&share, Above, "120", TODAY),
        value_rule(Above, "2000", Eur),
        value_rule(Above, "1", Usd),
    ] {
        app.add_alert(&alert(rule)).unwrap();
    }
    assert_eq!(app.check_alerts(date(TODAY)).unwrap(), []);

    let mut background = open(&path);
    let prices = vec![
        answer(
            &background,
            &share,
            &[("2024-06-07", "110"), (TODAY, "125")],
        ),
        answer(&background, &gone, &[(TODAY, "1")]),
    ];
    for (request, history) in &prices {
        let judged = background.judge_prices(request, history).unwrap();
        assert_eq!(judged, Recorded::Saved);
    }
    assert_eq!(app.prices(share.id).unwrap().len(), 1);
    // Both currencies need rates, and recording the first must not refuse the second.
    let rates = [Eur, Usd].map(|currency| {
        let request = background.rate_request(currency, date(TODAY)).unwrap();
        let rates = BTreeMap::from([(date(TODAY), rate(TODAY, "0.5").usd_per_eur)]);
        request.map(|request| (request, rates))
    });
    let answers = Answers {
        prices,
        rates: rates.into_iter().flatten().collect(),
    };
    // The user goes on in the meantime.
    app.delete_asset(gone.id).unwrap();
    let fired = background.record_and_check(&answers, date(TODAY)).unwrap();
    let values: Vec<_> = fired
        .iter()
        .map(|fired| fired.fired.value.normalize().to_string())
        .collect();
    // The value in euros was unknown until now, so its alert only starts to look.
    assert_eq!(values, ["125"]);
    assert_eq!(app.prices(share.id).unwrap().len(), 3);
    assert_eq!(app.exchange_rates().unwrap().len(), 1);
    assert_eq!(app.check_alerts(date(TODAY)).unwrap(), []);
    let unseen = app.alert_statuses(date(TODAY)).unwrap();
    assert_eq!(unseen.iter().filter(|s| s.unseen.is_some()).count(), 1);
}

#[test]
fn an_adjusted_history_asks_for_the_whole_one_and_records_nothing() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let share = asset("Share", Eur);
    store.add_asset(&share).unwrap();
    link(&mut store, &share);
    let days = [("2024-06-06", "100"), ("2024-06-07", "100"), (TODAY, "100")];
    let (request, history) = answer(&store, &share, &days);
    let recorded = store.record_prices(&request, &history).unwrap();
    assert_eq!(recorded, Recorded::Saved);

    let halved = [("2024-06-06", "50"), ("2024-06-07", "50"), (TODAY, "50")];
    let (request, mut history) = answer(&store, &share, &halved);
    let judged = store.judge_prices(&request, &history).unwrap();
    assert_eq!(judged, Recorded::WholeNeeded);
    history = PriceHistory {
        splits: vec![split(&share, TODAY, 2, 1)],
        ..PriceHistory::default()
    };
    let judged = store.judge_prices(&request, &history).unwrap();
    assert_eq!(judged, Recorded::WholeNeeded);
    let answers = Answers {
        prices: vec![(request.clone(), history.clone())],
        ..Answers::default()
    };
    let _ = store.record_and_check(&answers, date(TODAY)).unwrap();
    assert_eq!(store.prices(share.id).unwrap()[2].price.get(), dec("100"));
    assert_eq!(
        store.judge_prices(&request.whole(), &history).unwrap(),
        Recorded::Saved
    );
}

#[test]
fn two_checks_at_once_tell_an_alert_once() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("portfolio.db");
    let mut app = Store::open(&path, clock()).unwrap();
    let share = asset("Share", Eur);
    app.add_asset(&share).unwrap();
    app.set_price(&price(&share, TODAY, "100")).unwrap();
    app.add_alert(&alert(price_rule(&share, Above, "120", TODAY)))
        .unwrap();
    assert_eq!(app.check_alerts(date(TODAY)).unwrap(), []);
    app.set_price(&price(&share, TODAY, "130")).unwrap();
    let told: usize = thread::scope(|scope| {
        let check = || {
            let mut store = open(&path);
            let fired = store.record_and_check(&Answers::default(), date(TODAY));
            fired.unwrap().len()
        };
        let checks: Vec<_> = (0..4).map(|_| scope.spawn(check)).collect();
        checks.into_iter().map(|check| check.join().unwrap()).sum()
    });
    assert_eq!(told, 1);
}

#[test]
fn a_missing_older_or_newer_file_is_left_alone() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("portfolio.db");
    let opened = || Store::open_current(&path, clock()).unwrap().is_some();
    assert!(!opened());
    assert!(!path.exists());
    drop(Store::open(&path, clock()).unwrap());
    let mut background = open(&path);
    let raw = Connection::open(&path).unwrap();
    let newest = i64::from(Store::SCHEMA_VERSION);
    for version in [0, newest - 1, newest + 1] {
        raw.pragma_update(None, "user_version", version).unwrap();
        assert!(!opened());
        // The application was updated during the check.
        let fired = background.record_and_check(&Answers::default(), date(TODAY));
        assert_eq!(fired.unwrap(), []);
        let found: i64 = raw
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(found, version);
    }
    assert!(!folder.path().join("backups").exists());
}
