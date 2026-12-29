//! Merging portfolios: the same rows on every device, whatever the order, and nothing lost.
#![cfg(test)]

#[path = "common/alerts.rs"]
mod alerts;
mod common;
#[path = "common/costs.rs"]
mod costs;
#[path = "common/cash.rs"]
mod entries;
#[path = "common/items.rs"]
mod items;
#[path = "common/received.rs"]
mod received;
#[path = "common/short.rs"]
mod short;

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
    },
    time::Instant,
};

use alerts::{alert, day_rule, gain_rule, price_rule, value_rule};
use common::{account, add_holding, asset, buy, clock, date, dec, price, rate, sell, split};
use costs::paid;
use entries::cash;
use items::{add_item, item, value};
use jiff::Timestamp;
use portfolio_core::{
    AutomaticBackups, Backup, BlockedSale, Edit, Effect, Entity, Error, Kind, Merge, NoBalance,
    Period, PriceHistory, Problem, Reason, ReceivedDividend, Recorded, Result, Scope, Store,
    domain::{
        Account, Amount, Asset, AssetId, Currency, IncomeKind, ItemKind, Listing, Name, Origin,
        Payment, Quantity, Side, Source, Transaction, TransactionKind,
    },
};
use received::{dividend, interest};
use rusqlite::{Connection, types::Value};
use short::{buy_back, short_sell};
use tempfile::TempDir;

const TODAY: &str = "2024-06-28";
/// 2024-07-01T00:00:00Z.
const START: i64 = 1_719_792_000;

/// A device with its own file. Each change happens at a time the test chooses.
struct Device {
    folder: TempDir,
    store: Store,
    seconds: Arc<AtomicI64>,
}

impl Device {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let seconds = Arc::new(AtomicI64::new(START));
        let store = open(folder.path(), &seconds);
        Self {
            folder,
            store,
            seconds,
        }
    }

    /// Another device that starts from a backup of this one.
    fn copy(&self) -> Self {
        let mut copy = Self::new();
        copy.at(self.seconds.load(Ordering::Relaxed));
        let backup = self.backup();
        let clock = Arc::clone(&copy.seconds);
        copy.store = Store::restore(&copy.path(), &backup, clock_of(&clock)).unwrap();
        copy
    }

    fn path(&self) -> PathBuf {
        self.folder.path().join("portfolio.db")
    }

    /// Sets the clock to this second.
    fn at(&mut self, second: i64) -> &mut Store {
        self.seconds.store(second, Ordering::Relaxed);
        &mut self.store
    }

    fn backup(&self) -> Backup {
        Backup::of_database(&self.path(), self.folder.path()).unwrap()
    }

    #[track_caller]
    fn merge(&mut self, other: &Self) -> Merge {
        let preview = self.store.preview_merge(&other.backup()).unwrap();
        let merged = self.store.merge(&self.path(), &other.backup()).unwrap();
        assert_eq!(merged, preview);
        merged
    }

    /// Every row that devices exchange, as stored.
    fn rows(&self) -> Vec<String> {
        let db = Connection::open(self.path()).unwrap();
        let tables: Vec<String> = db
            .prepare(
                "SELECT name FROM sqlite_schema WHERE type = 'table' AND name != 'alert_state'",
            )
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(rusqlite::Result::unwrap)
            .collect();
        let mut rows = Vec::new();
        for table in tables {
            let mut statement = db.prepare(&format!("SELECT * FROM \"{table}\"")).unwrap();
            let columns = statement.column_count();
            let found = statement.query_map([], |row| {
                let values =
                    (0..columns).map(|i| row.get::<_, Value>(i).map(|value| format!("{value:?}")));
                let values = values.collect::<rusqlite::Result<Vec<_>>>()?;
                Ok(format!("{table}: {}", values.join(", ")))
            });
            rows.extend(found.unwrap().map(rusqlite::Result::unwrap));
        }
        rows.sort();
        rows
    }

    /// The key of every row, its last change, and whether it is live, for tables with an `id`.
    fn entered(&self) -> BTreeMap<String, (String, bool)> {
        let db = Connection::open(self.path()).unwrap();
        let sql = "SELECT id, updated_at, deleted_at IS NULL FROM \"transaction\"
                   UNION ALL SELECT id, updated_at, deleted_at IS NULL FROM income
                   UNION ALL SELECT id, updated_at, deleted_at IS NULL FROM cash_entry
                   UNION ALL SELECT id, updated_at, deleted_at IS NULL FROM alert
                       WHERE asset_id IS NULL";
        let mut statement = db.prepare(sql).unwrap();
        let rows = statement.query_map([], |row| Ok((row.get(0)?, (row.get(1)?, row.get(2)?))));
        rows.unwrap().map(rusqlite::Result::unwrap).collect()
    }
}

fn open(folder: &Path, seconds: &Arc<AtomicI64>) -> Store {
    Store::open(folder.join("portfolio.db"), clock_of(seconds)).unwrap()
}

fn clock_of(seconds: &Arc<AtomicI64>) -> portfolio_core::Clock {
    let seconds = Arc::clone(seconds);
    let readings = AtomicI64::new(0);
    // No two changes happen at the same time, like in the application.
    Box::new(move || {
        let start = seconds.load(Ordering::Relaxed) * 1_000_000;
        Timestamp::from_microsecond(start + readings.fetch_add(1, Ordering::Relaxed)).unwrap()
    })
}

/// Merges both ways, and checks that both sides then hold the same.
#[track_caller]
fn exchange(a: &mut Device, b: &mut Device) -> (Merge, Merge) {
    let before = b.copy();
    let into_a = a.merge(b);
    let into_b = b.merge(a);
    assert_eq!(a.rows(), b.rows());
    // The other order gives the same.
    let mut other = before;
    other.merge(a);
    assert_eq!(other.rows(), a.rows());
    assert!(a.merge(b).counts.is_empty());
    (into_a, into_b)
}

fn count(merge: &Merge, kind: Kind, effect: Effect) -> usize {
    merge.counts.get(&(kind, effect)).copied().unwrap_or(0)
}

fn listing(symbol: &str) -> Listing {
    Listing {
        source: Source::Yahoo,
        symbol: Name::new(symbol).unwrap(),
    }
}

fn amount(text: &str) -> Amount {
    Amount::new(dec(text)).unwrap()
}

fn closes(days: &[(&str, &str)]) -> PriceHistory {
    let days = days.iter().map(|(day, close)| (date(day), amount(close)));
    PriceHistory {
        closes: days.collect(),
        ..PriceHistory::default()
    }
}

/// An update of the prices of an asset, which the source answers in this way.
#[track_caller]
fn fetch(store: &mut Store, asset: AssetId, history: &PriceHistory) {
    let mut request = store.price_request(asset, date(TODAY)).unwrap().unwrap();
    if store.record_prices(&request, history).unwrap() == Recorded::WholeNeeded {
        request = request.whole();
        assert_eq!(
            store.record_prices(&request, history).unwrap(),
            Recorded::Saved
        );
    }
}

/// The price of a day and whether it was fetched, if the day has one of its own.
fn price_of(store: &Store, asset: AssetId, day: &str) -> Option<(String, bool)> {
    let prices = store.prices(asset).unwrap().into_iter();
    let mut prices = prices.filter(|price| price.date == date(day));
    let price = prices.next()?;
    Some((
        price.price.get().to_string(),
        price.origin == Origin::Fetched,
    ))
}

/// Two devices with the same account, and the same asset bought and linked.
fn pair() -> (Device, Device, Account, Asset) {
    let mut a = Device::new();
    let (account, asset) = add_holding(&mut a.store, Currency::Eur);
    let purchase = buy(&account, &asset, "2024-06-03", "10", "100");
    a.store.add_transaction(&purchase).unwrap();
    a.store.link_asset(asset.id, &listing("SHR")).unwrap();
    let b = a.copy();
    (a, b, account, asset)
}

#[test]
fn the_latest_change_wins_and_the_result_says_what_changed() {
    let (mut a, mut b, account, asset) = pair();
    let purchase = a.store.transactions(Scope::Portfolio).unwrap().remove(0);
    let mut here = purchase.clone();
    here.unit_price = amount("101");
    a.at(START + 10).update_transaction(&here).unwrap();
    let mut there = purchase.clone();
    there.unit_price = amount("102");
    b.at(START + 20).update_transaction(&there).unwrap();
    let added = buy(&account, &asset, "2024-06-04", "1", "1");
    b.store.add_transaction(&added).unwrap();
    let renamed = Account {
        name: Name::new("Renamed").unwrap(),
        ..account
    };
    a.at(START + 30).update_account(&renamed).unwrap();

    let (into_a, into_b) = exchange(&mut a, &mut b);
    let found = a.store.transaction(purchase.id).unwrap();
    assert_eq!(found.unit_price, amount("102"));
    assert_eq!(a.store.account(account.id).unwrap(), renamed);
    assert_eq!(into_a.counts.len(), 2);
    assert_eq!(count(&into_a, Kind::Transaction, Effect::Added), 1);
    let [change] = &into_a.changes[..] else {
        panic!("one change expected: {into_a:?}");
    };
    assert_eq!(
        (change.kind, change.effect),
        (Kind::Transaction, Effect::Replaced)
    );
    assert_eq!(change.old, Some(Entity::Transaction(here)));
    assert_eq!(change.new, Some(Entity::Transaction(there)));
    let names: Vec<_> = change.names.iter().map(Name::as_str).collect();
    assert_eq!(names, ["Renamed", "Share"]);
    assert_eq!(count(&into_b, Kind::Account, Effect::Replaced), 1);
    assert_eq!(into_b.counts.len(), 1);
    assert_eq!((into_a.problems.len(), into_a.lookalikes.len()), (0, 0));
}

#[test]
fn a_deletion_wins_over_an_older_change_only() {
    let (mut a, mut b, _, _) = pair();
    let purchase = a.store.transactions(Scope::Portfolio).unwrap().remove(0);
    b.at(START + 10).update_transaction(&purchase).unwrap();
    a.at(START + 20).delete_transaction(purchase.id).unwrap();
    let (_, into_b) = exchange(&mut a, &mut b);
    assert_eq!(count(&into_b, Kind::Transaction, Effect::Deleted), 1);
    assert_eq!(b.store.transactions(Scope::Portfolio).unwrap(), []);

    let (mut a, mut b, _, _) = pair();
    let purchase = a.store.transactions(Scope::Portfolio).unwrap().remove(0);
    a.at(START + 10).delete_transaction(purchase.id).unwrap();
    b.at(START + 20).update_transaction(&purchase).unwrap();
    let (into_a, _) = exchange(&mut a, &mut b);
    assert_eq!(count(&into_a, Kind::Transaction, Effect::BroughtBack), 1);
}

#[test]
fn the_latest_change_of_an_alert_wins() {
    let (mut a, _, _, asset) = pair();
    let first = alert(price_rule(&asset, Side::Above, "120", TODAY));
    let value = alert(value_rule(Side::Below, "50", Currency::Eur));
    a.store.add_alert(&first).unwrap();
    a.store.add_alert(&value).unwrap();
    let mut b = a.copy();
    let mut here = first.clone();
    here.rule = price_rule(&asset, Side::Above, "130", TODAY);
    a.at(START + 10).update_alert(&here).unwrap();
    let mut there = first.clone();
    there.paused = true;
    b.at(START + 20).update_alert(&there).unwrap();
    a.at(START + 30).delete_alert(value.id).unwrap();
    b.store.watch_asset(asset.id, true).unwrap();

    let (into_a, into_b) = exchange(&mut a, &mut b);
    assert_eq!(a.store.alerts().unwrap(), std::slice::from_ref(&there));
    assert_eq!(a.store.watched_assets().unwrap(), [asset.id]);
    let [change] = &into_a.changes[..] else {
        panic!("one change expected: {into_a:?}");
    };
    assert_eq!(change.old, Some(Entity::Alert(here)));
    assert_eq!(change.new, Some(Entity::Alert(there)));
    assert_eq!(change.names, std::slice::from_ref(&asset.name));
    assert_eq!(into_a.counts.len(), 2);
    assert_eq!(count(&into_a, Kind::Alert, Effect::Replaced), 1);
    assert_eq!(count(&into_a, Kind::Watched, Effect::Added), 1);
    assert_eq!(into_b.counts.len(), 1);
    assert_eq!(count(&into_b, Kind::Alert, Effect::Deleted), 1);
}

#[test]
fn the_latest_of_following_an_asset_and_no_longer_wins() {
    for (last_here, watched) in [(10, true), (30, false)] {
        let (mut a, _, _, asset) = pair();
        a.store.watch_asset(asset.id, true).unwrap();
        let mut b = a.copy();
        a.at(START + last_here)
            .watch_asset(asset.id, false)
            .unwrap();
        b.at(START + 5).watch_asset(asset.id, false).unwrap();
        b.at(START + 20).watch_asset(asset.id, true).unwrap();
        exchange(&mut a, &mut b);
        for device in [&a, &b] {
            let expected = if watched { vec![asset.id] } else { Vec::new() };
            assert_eq!(device.store.watched_assets().unwrap(), expected);
            assert_eq!(device.store.assets().unwrap().len(), 1);
        }
    }
}

#[test]
fn an_alert_goes_and_comes_back_with_its_asset() {
    let mut a = Device::new();
    let (account, asset) = add_holding(&mut a.store, Currency::Eur);
    let rule = day_rule(&asset, Side::Above, "5");
    a.store.add_alert(&alert(rule)).unwrap();
    a.store.watch_asset(asset.id, true).unwrap();
    let mut b = a.copy();
    // Both knew them: the deletion holds.
    a.at(START + 10).delete_asset(asset.id).unwrap();
    let mut c = b.copy();
    exchange(&mut a, &mut b);
    assert_eq!(b.store.assets().unwrap(), []);
    assert_eq!(b.store.alerts().unwrap(), []);
    assert_eq!(b.store.watched_assets().unwrap(), []);
    // A purchase made meanwhile brings back the asset, and what was deleted with it.
    let purchase = buy(&account, &asset, "2024-06-04", "1", "1");
    c.at(START + 5).add_transaction(&purchase).unwrap();
    let (into_a, _) = exchange(&mut a, &mut c);
    assert_eq!(count(&into_a, Kind::Alert, Effect::BroughtBack), 1);
    assert_eq!(count(&into_a, Kind::Watched, Effect::BroughtBack), 1);
    assert_eq!(a.store.alerts().unwrap()[0].rule, rule);
    assert_eq!(a.store.watched_assets().unwrap(), [asset.id]);

    // So does an alert or a mark that the other device did not know, like a price entered by hand.
    for is_alert in [true, false] {
        let mut a = Device::new();
        let (_, asset) = add_holding(&mut a.store, Currency::Eur);
        let mut b = a.copy();
        a.at(START + 10).delete_asset(asset.id).unwrap();
        if is_alert {
            let new = alert(day_rule(&asset, Side::Above, "5"));
            b.at(START + 5).add_alert(&new).unwrap();
        } else {
            b.at(START + 5).watch_asset(asset.id, true).unwrap();
        }
        let (into_a, _) = exchange(&mut a, &mut b);
        assert_eq!(count(&into_a, Kind::Asset, Effect::BroughtBack), 1);
        let shown = (a.store.alerts().unwrap(), a.store.watched_assets().unwrap());
        assert_eq!(
            (shown.0.len(), shown.1.len()),
            (is_alert.into(), (!is_alert).into())
        );
    }
}

#[test]
fn what_a_device_told_stays_on_this_device() {
    let (mut a, _, _, asset) = pair();
    let today = date(TODAY);
    a.store.set_price(&price(&asset, TODAY, "100")).unwrap();
    let rule = price_rule(&asset, Side::Above, "120", TODAY);
    a.store.add_alert(&alert(rule)).unwrap();
    let mut b = a.copy();
    assert_eq!(a.store.check_alerts(today).unwrap(), []);
    b.at(START + 10)
        .set_price(&price(&asset, TODAY, "125"))
        .unwrap();
    // Reached when this device first sees it.
    assert_eq!(b.store.check_alerts(today).unwrap(), []);
    // What a check records is no difference between two devices.
    let rows = a.rows();
    a.merge(&b);
    assert_eq!(a.store.check_alerts(today).unwrap().len(), 1);
    b.merge(&a);
    assert!(a.merge(&b).counts.is_empty());
    assert_eq!(b.store.check_alerts(today).unwrap(), []);
    assert_ne!(a.rows(), rows);
    let unseen = |device: &Device| device.store.alert_statuses(today).unwrap()[0].unseen;
    assert!(unseen(&a).is_some());
    assert_eq!(unseen(&b), None);
}

/// Otherwise, the next merge would no longer give the same everywhere.
#[test]
fn a_check_changes_nothing_that_a_merge_derived() {
    let (mut a, mut b, account, asset) = pair();
    let purchase = a.store.transactions(Scope::Portfolio).unwrap().remove(0);
    a.at(START + 20).delete_transaction(purchase.id).unwrap();
    a.store.delete_asset(asset.id).unwrap();
    let added = buy(&account, &asset, "2024-06-04", "3", "100");
    b.at(START + 10).add_transaction(&added).unwrap();
    b.store
        .add_alert(&alert(value_rule(Side::Below, "50", Currency::Eur)))
        .unwrap();
    a.merge(&b);
    let rows = a.rows();
    assert!(rows.iter().any(|row| row.contains("1Z\"")));
    a.store.check_alerts(date(TODAY)).unwrap();
    let alert = a.store.alerts().unwrap().remove(0);
    a.store.dismiss_alert(alert.id, date(TODAY)).unwrap();
    assert_eq!(a.rows(), rows);
}

/// Of version 5: it has no alerts, so it can take none away.
#[test]
fn a_backup_without_alerts_deletes_none() {
    let (mut a, _, _, asset) = pair();
    let path = a.folder.path().join("old.db");
    a.store.back_up(&path).unwrap();
    let old = Connection::open(&path).unwrap();
    old.execute_batch(
        "DROP TABLE alert_state; DROP TABLE alert; DROP TABLE watched_asset;
         DROP TABLE asset_tag; DROP TABLE transaction_tag; DROP TABLE income_tag; DROP TABLE tag;
         DROP TABLE account_note; DROP TABLE asset_note; PRAGMA user_version = 5",
    )
    .unwrap();
    drop(old);
    let kept = alert(day_rule(&asset, Side::Above, "5"));
    a.store.add_alert(&kept).unwrap();
    a.store.watch_asset(asset.id, true).unwrap();
    let old = Backup::of_database(&path, a.folder.path()).unwrap();
    let merge = a.store.merge(&a.path(), &old).unwrap();
    assert!(merge.counts.is_empty());
    assert_eq!(a.store.alerts().unwrap(), [kept]);
    assert_eq!(a.store.watched_assets().unwrap(), [asset.id]);
}

#[test]
fn a_change_after_a_merge_is_later_even_with_a_slow_clock() {
    let (mut a, mut b, account, asset) = pair();
    let named = |name: &str| Account {
        name: Name::new(name).unwrap(),
        ..account.clone()
    };
    // An hour ahead, which the other side is told.
    b.at(START + 3600).update_account(&named("Ahead")).unwrap();
    b.store
        .set_price(&price(&asset, "2024-06-03", "9"))
        .unwrap();
    a.at(START + 60);
    let (into_a, into_b) = exchange(&mut a, &mut b);
    assert_eq!(into_a.ahead.map(Timestamp::as_second), Some(START + 3600));
    assert_eq!(into_b.ahead, None);

    a.at(START + 70).update_account(&named("Later")).unwrap();
    a.store.delete_price(asset.id, date("2024-06-03")).unwrap();
    exchange(&mut a, &mut b);
    assert_eq!(b.store.accounts().unwrap(), [named("Later")]);
    assert_eq!(price_of(&b.store, asset.id, "2024-06-03"), None);

    // What was changed once on the wrong clock wins until it is changed again.
    a.at(START + 80).update_asset(&asset).unwrap();
    b.at(START + 90)
        .update_asset(&Asset {
            symbol: None,
            ..asset.clone()
        })
        .unwrap();
    exchange(&mut a, &mut b);
    assert_eq!(a.store.asset(asset.id).unwrap().symbol, None);

    // A few minutes are not worth a warning.
    let (a, mut b, ..) = pair();
    for (seconds, warned) in [(299, false), (301, true)] {
        let new = common::asset("New", Currency::Eur);
        b.at(START + seconds).add_asset(&new).unwrap();
        let preview = a.store.preview_merge(&b.backup()).unwrap();
        assert_eq!(preview.ahead.is_some(), warned);
    }
}

#[test]
fn what_is_still_used_comes_back_with_all_that_describes_it() {
    let (mut a, mut b, account, asset) = pair();
    a.store
        .set_split(&split(&asset, "2024-06-10", 2, 1))
        .unwrap();
    a.store
        .set_price(&price(&asset, "2024-06-11", "50"))
        .unwrap();
    let home = item("Home", ItemKind::RealEstate, Currency::Eur);
    add_item(&mut a.store, &home, &[("2024-01-01", "100")]);
    b.merge(&a);
    // On one device, everything is deleted; on the other, something is added meanwhile.
    let purchase = a.store.transactions(Scope::Portfolio).unwrap().remove(0);
    a.at(START + 20).delete_transaction(purchase.id).unwrap();
    a.store.delete_asset(asset.id).unwrap();
    a.store.delete_account(account.id).unwrap();
    a.store.delete_manual_item(home.id).unwrap();
    let added = buy(&account, &asset, "2024-06-04", "3", "100");
    b.at(START + 10).add_transaction(&added).unwrap();
    b.store
        .set_manual_value(&value(&home, "2024-02-01", "110"))
        .unwrap();

    let (into_a, into_b) = exchange(&mut a, &mut b);
    for (kind, number) in [
        (Kind::Account, 1),
        (Kind::Asset, 1),
        (Kind::Item, 1),
        (Kind::Split, 1),
        (Kind::Price, 1),
        (Kind::ItemValue, 1),
        (Kind::Link, 1),
    ] {
        assert_eq!(
            count(&into_a, kind, Effect::BroughtBack),
            number,
            "{kind:?}"
        );
        // This side is told too that the other one deleted it.
        assert_eq!(
            count(&into_b, kind, Effect::BroughtBack),
            number,
            "{kind:?}"
        );
    }
    assert_eq!(
        a.store.transactions(Scope::Portfolio).unwrap(),
        std::slice::from_ref(&added)
    );
    let held = a
        .store
        .held_quantity(account.id, asset.id, date(TODAY))
        .unwrap();
    assert_eq!(held, dec("6"));
    assert_eq!(a.store.manual_values(home.id).unwrap().len(), 2);

    // It does not vanish with what brought it back, if this happens after the merge.
    a.at(START + 100).delete_transaction(added.id).unwrap();
    exchange(&mut a, &mut b);
    assert_eq!(b.store.accounts().unwrap(), [account]);
    assert_eq!(b.store.splits(asset.id).unwrap().len(), 1);
}

#[test]
fn what_was_edited_after_its_deletion_elsewhere_keeps_what_describes_it() {
    let (mut a, mut b, _, asset) = pair();
    a.store
        .set_split(&split(&asset, "2024-06-10", 2, 1))
        .unwrap();
    b.merge(&a);
    let purchase = a.store.transactions(Scope::Portfolio).unwrap().remove(0);
    a.at(START + 10).delete_transaction(purchase.id).unwrap();
    a.store.delete_asset(asset.id).unwrap();
    b.at(START + 20).update_asset(&asset).unwrap();
    exchange(&mut a, &mut b);
    assert_eq!(a.store.splits(asset.id).unwrap().len(), 1);
    assert_eq!(a.store.links().unwrap().len(), 1);
}

#[test]
fn what_comes_back_has_the_last_values_of_the_user() {
    let (mut a, _, account, asset) = pair();
    let split_day = date("2024-06-10");
    a.store
        .set_split(&split(&asset, "2024-06-10", 2, 1))
        .unwrap();
    for day in ["2024-06-11", "2024-06-12"] {
        a.store.set_price(&price(&asset, day, "50")).unwrap();
    }
    let mut b = a.copy();
    // Corrected on one device, then deleted with its asset on the other, which did not know.
    a.at(START + 10)
        .set_split(&split(&asset, "2024-06-10", 3, 1))
        .unwrap();
    a.store.delete_price(asset.id, date("2024-06-11")).unwrap();
    for purchase in b.store.transactions(Scope::Portfolio).unwrap() {
        b.at(START + 20).delete_transaction(purchase.id).unwrap();
    }
    b.store.delete_asset(asset.id).unwrap();
    a.at(START + 30)
        .add_transaction(&buy(&account, &asset, "2024-06-04", "1", "1"))
        .unwrap();
    exchange(&mut a, &mut b);
    let splits = b.store.splits(asset.id).unwrap();
    assert_eq!((splits[0].date, splits[0].numerator.get()), (split_day, 3));
    assert_eq!(price_of(&b.store, asset.id, "2024-06-11"), None);
    assert!(price_of(&b.store, asset.id, "2024-06-12").is_some());
}

#[test]
fn going_on_with_what_came_back_does_not_undo_a_change_elsewhere() {
    let (mut a, mut b, account, asset) = pair();
    let purchase = a.store.transactions(Scope::Portfolio).unwrap().remove(0);
    a.at(START + 10).delete_transaction(purchase.id).unwrap();
    a.store.delete_account(account.id).unwrap();
    b.at(START + 5)
        .add_transaction(&buy(&account, &asset, "2024-06-04", "1", "1"))
        .unwrap();
    exchange(&mut a, &mut b);
    let renamed = Account {
        name: Name::new("Renamed").unwrap(),
        ..account
    };
    b.at(START + 20).update_account(&renamed).unwrap();
    // Something else, later, on the device that knows nothing of it.
    a.at(START + 30)
        .set_exchange_rate(&rate("2024-06-04", "1.1"))
        .unwrap();
    exchange(&mut a, &mut b);
    assert_eq!(a.store.accounts().unwrap(), [renamed]);
}

#[test]
fn what_an_older_version_deleted_with_an_asset_comes_back_with_it() {
    let (mut a, _, account, asset) = pair();
    a.store
        .set_split(&split(&asset, "2024-06-10", 2, 1))
        .unwrap();
    a.store
        .set_price(&price(&asset, "2024-06-11", "50"))
        .unwrap();
    a.at(START + 5)
        .delete_price(asset.id, date("2024-06-11"))
        .unwrap();
    let mut b = a.copy();
    let purchase = a.store.transactions(Scope::Portfolio).unwrap().remove(0);
    a.at(START + 10).delete_transaction(purchase.id).unwrap();
    a.store.delete_asset(asset.id).unwrap();
    // As the versions 1 to 3 of the schema stored it.
    let raw = Connection::open(a.path()).unwrap();
    for table in ["split", "market_link"] {
        let sql = format!(
            "UPDATE {table} SET (updated_at, deleted_at) = (SELECT updated_at, deleted_at FROM asset)"
        );
        assert_eq!(raw.execute(&sql, []).unwrap(), 1);
    }
    b.at(START + 20)
        .add_transaction(&buy(&account, &asset, "2024-06-04", "1", "1"))
        .unwrap();
    exchange(&mut a, &mut b);
    for device in [&a, &b] {
        assert_eq!(device.store.splits(asset.id).unwrap().len(), 1);
        assert_eq!(device.store.links().unwrap().len(), 1);
        assert_eq!(device.store.prices(asset.id).unwrap(), []);
    }
}

#[test]
fn a_deleted_asset_does_not_come_back_for_its_fetched_prices() {
    let (mut a, mut b, _, asset) = pair();
    let purchase = a.store.transactions(Scope::Portfolio).unwrap().remove(0);
    a.at(START + 10).delete_transaction(purchase.id).unwrap();
    a.store.delete_asset(asset.id).unwrap();
    let mut history = closes(&[("2024-06-03", "100"), ("2024-06-27", "110")]);
    history.dividends = [(date("2024-06-05"), amount("1"))].into();
    fetch(b.at(START + 20), asset.id, &history);
    let (_, into_b) = exchange(&mut a, &mut b);
    assert_eq!(count(&into_b, Kind::Asset, Effect::Deleted), 1);
    for device in [&a, &b] {
        assert_eq!(device.store.assets().unwrap(), []);
        assert_eq!(device.store.links().unwrap().len(), 0);
        assert_eq!(device.store.proposed_dividends().unwrap(), []);
        device.backup();
    }
    // Something entered since brings all of it back, on a third device too.
    let mut c = Device::new();
    c.merge(&b);
    c.at(START + 30);
    let holder = account("Other");
    let mut d = b.copy();
    d.merge(&c);
    assert_eq!(c.rows(), b.rows());
    c.store.add_account(&holder).unwrap();
    assert!(matches!(
        c.store
            .add_transaction(&buy(&holder, &asset, "2024-06-04", "1", "1")),
        Err(Error::NotFound("asset"))
    ));
}

#[test]
fn a_price_the_user_entered_is_only_replaced_if_they_gave_it_back() {
    let day = "2024-06-04";
    let source = closes(&[("2024-06-03", "100"), (day, "101"), ("2024-06-27", "110")]);

    // Entered on one device, fetched later on the other: the entered one stays.
    let (mut a, mut b, _, asset) = pair();
    a.at(START + 10)
        .set_price(&price(&asset, day, "1"))
        .unwrap();
    fetch(b.at(START + 20), asset.id, &source);
    exchange(&mut a, &mut b);
    let by_hand = Some(("1".to_owned(), false));
    assert_eq!(price_of(&b.store, asset.id, day), by_hand);
    // Deleted by hand: none is fetched on any device.
    b.at(START + 30).delete_price(asset.id, date(day)).unwrap();
    fetch(a.at(START + 40), asset.id, &source);
    exchange(&mut a, &mut b);
    assert_eq!(price_of(&a.store, asset.id, day), None);
    fetch(a.at(START + 50), asset.id, &source);
    assert_eq!(price_of(&a.store, asset.id, day), None);

    // Given back, before and after the source answered.
    for fetched in [false, true] {
        let (mut a, mut b, _, asset) = pair();
        a.at(START + 10)
            .set_price(&price(&asset, day, "1"))
            .unwrap();
        b.merge(&a);
        b.at(START + 20)
            .restore_fetched_price(asset.id, date(day))
            .unwrap();
        if fetched {
            fetch(b.at(START + 30), asset.id, &source);
        }
        exchange(&mut a, &mut b);
        assert_ne!(price_of(&a.store, asset.id, day), by_hand);
        fetch(a.at(START + 40), asset.id, &source);
        let automatic = Some(("101".to_owned(), true));
        assert_eq!(price_of(&a.store, asset.id, day), automatic);
        exchange(&mut a, &mut b);
        assert_eq!(price_of(&b.store, asset.id, day), automatic);
        // Entered again, it counts again.
        a.at(START + 50)
            .set_price(&price(&asset, day, "1"))
            .unwrap();
        fetch(b.at(START + 60), asset.id, &source);
        exchange(&mut a, &mut b);
        assert_eq!(price_of(&b.store, asset.id, day), by_hand);
    }

    // Given back stays given back, whatever the source does with this day later.
    let (mut a, _, _, asset) = pair();
    a.store.set_price(&price(&asset, day, "1")).unwrap();
    let mut b = a.copy();
    a.at(START + 10)
        .restore_fetched_price(asset.id, date(day))
        .unwrap();
    fetch(&mut a.store, asset.id, &source);
    let mut c = a.copy();
    a.at(START + 20)
        .link_asset(asset.id, &listing("OTHER"))
        .unwrap();
    exchange(&mut a, &mut b);
    assert_eq!(price_of(&b.store, asset.id, day), None);
    // The price of the listing before does not come back either.
    exchange(&mut a, &mut c);
    assert_eq!(price_of(&a.store, asset.id, day), None);

    // Changing the source is not giving back what the other device entered.
    let (mut a, mut b, _, asset) = pair();
    fetch(b.at(START + 5), asset.id, &source);
    a.at(START + 10)
        .set_price(&price(&asset, day, "1"))
        .unwrap();
    b.at(START + 20)
        .link_asset(asset.id, &listing("OTHER"))
        .unwrap();
    exchange(&mut a, &mut b);
    assert_eq!(price_of(&b.store, asset.id, day), by_hand);
}

#[test]
fn rates_follow_the_same_rule_as_prices() {
    let mut a = Device::new();
    let day = date("2024-06-27");
    a.store
        .set_exchange_rate(&rate("2024-06-27", "1.1"))
        .unwrap();
    let mut b = Device::new();
    let (account, dollars) = add_holding(&mut b.store, Currency::Usd);
    let purchase = buy(&account, &dollars, "2024-06-20", "1", "1");
    b.at(START + 100).add_transaction(&purchase).unwrap();
    let request = b
        .store
        .rate_request(Currency::Eur, date(TODAY))
        .unwrap()
        .unwrap();
    let fetched = [(day, rate("2024-06-27", "1.2").usd_per_eur)].into();
    let _ = b.store.record_rates(request, &fetched).unwrap();
    exchange(&mut a, &mut b);
    let rates = b.store.exchange_rates().unwrap();
    assert_eq!(rates, [rate("2024-06-27", "1.1")]);
}

#[test]
fn a_full_download_is_asked_for_unless_the_prices_fit_together() {
    let source = closes(&[
        ("2024-05-24", "90"),
        ("2024-06-03", "100"),
        ("2024-06-27", "110"),
    ]);
    let is_whole = |device: &Device, asset: &Asset| {
        let request = device.store.price_request(asset.id, date(TODAY)).unwrap();
        request.unwrap().from() == date("2024-05-24")
    };
    let both = || {
        let (mut a, _, _, asset) = pair();
        fetch(a.at(START + 10), asset.id, &source);
        let b = a.copy();
        (a, b, asset)
    };

    let (mut a, mut b, asset) = both();
    fetch(
        b.at(START + 20),
        asset.id,
        &closes(&[("2024-06-28", "111")]),
    );
    exchange(&mut a, &mut b);
    assert!(!is_whole(&a, &asset));

    // One side waits for a full download, even if the link of the other one is newer.
    let (mut a, mut b, asset) = both();
    a.at(START + 20)
        .set_price(&price(&asset, "2024-06-04", "1"))
        .unwrap();
    a.store
        .restore_fetched_price(asset.id, date("2024-06-04"))
        .unwrap();
    b.at(START + 30).unlink_asset(asset.id).unwrap();
    b.at(START + 40)
        .link_asset(asset.id, &listing("SHR"))
        .unwrap();
    assert!(!is_whole(&b, &asset));
    exchange(&mut a, &mut b);
    assert!(is_whole(&b, &asset));

    // Another listing.
    let (mut a, mut b, asset) = both();
    b.at(START + 20)
        .link_asset(asset.id, &listing("OTHER"))
        .unwrap();
    fetch(b.at(START + 30), asset.id, &source);
    assert!(!is_whole(&b, &asset));
    exchange(&mut a, &mut b);
    assert!(is_whole(&a, &asset));
    assert_eq!(a.store.links().unwrap()[&asset.id], listing("OTHER"));

    // Only one side has the prices adjusted for a new split.
    let (mut a, mut b, asset) = both();
    let mut halved = closes(&[
        ("2024-05-24", "45"),
        ("2024-06-03", "50"),
        ("2024-06-27", "55"),
    ]);
    halved.splits = vec![split(&asset, "2024-06-26", 2, 1)];
    fetch(b.at(START + 20), asset.id, &halved);
    exchange(&mut a, &mut b);
    assert!(is_whole(&a, &asset));
    // Until both have done it: what one of them still has may not fit.
    fetch(a.at(START + 30), asset.id, &halved);
    fetch(b.at(START + 30), asset.id, &halved);
    exchange(&mut a, &mut b);
    assert!(!is_whole(&b, &asset));

    // One side has older prices than the other: only what both have is complete.
    let (mut a, mut b, account, asset) = pair();
    fetch(a.at(START + 10), asset.id, &source);
    fetch(b.at(START + 10), asset.id, &source);
    let older = buy(&account, &asset, "2024-01-20", "1", "50");
    b.at(START + 20).add_transaction(&older).unwrap();
    fetch(&mut b.store, asset.id, &source);
    exchange(&mut a, &mut b);
    let request = a
        .store
        .price_request(asset.id, date(TODAY))
        .unwrap()
        .unwrap();
    assert_eq!(request.from(), date("2024-01-10"));
}

#[test]
fn a_download_does_not_undo_the_source_chosen_on_another_device() {
    let source = closes(&[("2024-05-24", "90"), ("2024-06-27", "110")]);
    for chosen in [Some("OTHER"), None] {
        let (mut a, mut b, _, asset) = pair();
        match chosen {
            Some(symbol) => a.at(START + 10).link_asset(asset.id, &listing(symbol)),
            None => a.at(START + 10).unlink_asset(asset.id),
        }
        .unwrap();
        // The first download of the other device, later and automatic.
        fetch(b.at(START + 20), asset.id, &source);
        exchange(&mut a, &mut b);
        assert_eq!(
            b.store.links().unwrap().get(&asset.id),
            chosen.map(listing).as_ref()
        );
    }
}

#[test]
fn rates_missing_between_those_of_two_devices_are_fetched() {
    let mut a = Device::new();
    let (account, asset) = add_holding(&mut a.store, Currency::Usd);
    let first = buy(&account, &asset, "2020-01-11", "1", "1");
    a.store.add_transaction(&first).unwrap();
    let mut b = a.copy();
    let save = |device: &mut Device, days: &[&str], today: &str| {
        let request = device
            .store
            .rate_request(Currency::Eur, date(today))
            .unwrap();
        let rates = days
            .iter()
            .map(|day| (date(day), rate(day, "1.1").usd_per_eur));
        let recorded = device
            .store
            .record_rates(request.unwrap(), &rates.collect());
        assert_eq!(recorded.unwrap(), Recorded::Saved);
    };
    save(
        &mut a,
        &["2020-01-02", "2020-01-10", "2020-01-20"],
        "2020-01-20",
    );
    save(&mut b, &["2024-06-20", "2024-06-27"], TODAY);
    exchange(&mut a, &mut b);
    let request = a
        .store
        .rate_request(Currency::Eur, date(TODAY))
        .unwrap()
        .unwrap();
    assert_eq!(request.from, date("2020-01-13"));

    // The source has none for a while: this is asked once.
    let before = a.copy();
    save(&mut a, &["2020-01-20", "2020-03-20", "2024-06-27"], TODAY);
    let request = |device: &Device| {
        let request = device.store.rate_request(Currency::Eur, date(TODAY));
        request.unwrap().unwrap().from
    };
    assert_eq!(request(&a), date("2024-06-20"));
    assert_eq!(a.store.exchange_rates().unwrap().len(), 6);
    // A rate another device has for such a day is not lost.
    let mut c = before;
    c.at(START - 1000);
    save(&mut c, &["2020-01-30", "2024-06-27"], TODAY);
    exchange(&mut a, &mut c);
    assert_eq!(a.store.exchange_rates().unwrap().len(), 7);
}

#[test]
fn answers_about_splits_and_dividends_survive() {
    let (mut a, _, account, asset) = pair();
    let mut source = closes(&[("2024-06-03", "100"), ("2024-06-27", "110")]);
    source.splits = vec![split(&asset, "2024-06-20", 2, 1)];
    source.dividends = [
        (date("2024-06-10"), amount("1")),
        (date("2024-06-24"), amount("2")),
    ]
    .into();
    fetch(a.at(START + 10), asset.id, &source);
    let mut b = a.copy();
    let mut c = a.copy();
    // One device ignores it, and another reads it again from the source later.
    a.at(START + 20)
        .ignore_reported_split(asset.id, date("2024-06-20"))
        .unwrap();
    b.at(START + 30).unlink_asset(asset.id).unwrap();
    b.at(START + 40)
        .link_asset(asset.id, &listing("SHR"))
        .unwrap();
    exchange(&mut a, &mut b);
    assert_eq!(b.store.pending_splits().unwrap(), []);
    c.at(START + 50)
        .apply_reported_split(asset.id, date("2024-06-20"))
        .unwrap();
    exchange(&mut b, &mut c);
    assert_eq!(b.store.splits(asset.id).unwrap().len(), 1);

    // The same dividend confirmed on two devices is one income, with the last figures.
    exchange(&mut a, &mut b);
    let received = |gross: &str, key| ReceivedDividend {
        owed: false,
        key,
        date: date("2024-06-12"),
        payment: Payment::new(amount(gross), amount("0")).unwrap(),
        currency: Currency::Eur,
        note: None,
    };
    let [first, second] = a.store.proposed_dividends().unwrap()[..] else {
        panic!("two dividends expected");
    };
    assert_eq!(first.key.account, account.id);
    a.at(START + 60)
        .confirm_dividends(&[received("10", first.key)])
        .unwrap();
    b.at(START + 70)
        .confirm_dividends(&[received("9", first.key)])
        .unwrap();
    a.store.ignore_dividends(&[second.key]).unwrap();
    exchange(&mut a, &mut b);
    let incomes = a.store.incomes(Scope::Portfolio).unwrap();
    assert_eq!(incomes.len(), 1);
    assert_eq!(incomes[0].payment.gross(), amount("9"));
    for device in [&a, &b] {
        assert_eq!(device.store.proposed_dividends().unwrap(), []);
    }
}

fn period() -> Period {
    Period::new(date("2024-01-01"), date(TODAY)).unwrap()
}

#[test]
fn a_history_that_sells_too_much_is_kept_and_can_be_corrected() {
    let (mut a, mut b, account, asset) = pair();
    let other = common::account("Other");
    a.store.add_account(&other).unwrap();
    a.store
        .add_transaction(&buy(&other, &asset, "2024-06-03", "1", "100"))
        .unwrap();
    a.store
        .set_price(&price(&asset, "2024-06-03", "100"))
        .unwrap();
    b.merge(&a);
    // Each sale is covered alone.
    let sales = ["2024-06-05", "2024-06-06"].map(|day| sell(&account, &asset, day, "8", "110"));
    a.at(START + 10).add_transaction(&sales[0]).unwrap();
    b.at(START + 20).add_transaction(&sales[1]).unwrap();
    let (into_a, into_b) = exchange(&mut a, &mut b);
    let problem = Problem::Oversell {
        account: account.name.clone(),
        asset: asset.name.clone(),
        date: date("2024-06-06"),
    };
    assert_eq!(into_a.problems, [problem]);
    assert_eq!(into_a.problems, into_b.problems);

    // Only the figures concerned fail, and the file can be backed up, read and opened.
    let result = |scope| a.store.performance(scope, period(), Currency::Eur);
    assert!(matches!(
        result(Scope::Portfolio),
        Err(Error::Oversell { .. })
    ));
    result(Scope::Account(other.id)).unwrap();
    a.store.proposed_dividends().unwrap();
    a.store.pending_splits().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let restored = Store::restore(&folder.path().join("a.db"), &a.backup(), clock()).unwrap();
    assert_eq!(restored.transactions(Scope::Portfolio).unwrap().len(), 4);

    // The one that is too large can be corrected in one step.
    let correction = Edit::Correct(account.id, asset.id);
    let proposal = a.store.blockers(correction, &[]).unwrap();
    let blocked = BlockedSale {
        sale: sales[1].clone(),
        held: dec("2"),
    };
    assert_eq!(
        (proposal.own, proposal.sales),
        (None, vec![blocked.clone()])
    );
    let mut corrected = restored;
    let two = Quantity::new(dec("2")).unwrap();
    corrected
        .edit_with_sales(correction, &[blocked], &[(sales[1].id, Some(two))])
        .unwrap();
    corrected
        .performance(Scope::Portfolio, period(), Currency::Eur)
        .unwrap();

    // Any step towards a correction is accepted, even one that is not enough.
    let store = a.at(START + 30);
    let mut smaller = sales[1].clone();
    smaller.quantity = Quantity::new(dec("5")).unwrap();
    store.update_transaction(&smaller).unwrap();
    // Not in another holding.
    let error = store.add_transaction(&sell(&other, &asset, "2024-06-07", "2", "1"));
    assert!(matches!(error, Err(Error::Oversell { .. })));
    store.delete_transaction(sales[1].id).unwrap();
    store
        .performance(Scope::Portfolio, period(), Currency::Eur)
        .unwrap();
    // And once it is correct, the check is back.
    let error = store.add_transaction(&sales[1]).unwrap_err();
    assert!(matches!(error, Error::Sqlite(_)), "{error}");
    let error = store.add_transaction(&sell(&account, &asset, "2024-06-07", "8", "1"));
    assert!(matches!(error, Err(Error::Oversell { .. })));
    exchange(&mut a, &mut b);
}

#[test]
fn a_reported_split_can_correct_a_sale_that_lacks_it() {
    let (mut a, mut b, account, asset) = pair();
    a.at(START + 10)
        .set_split(&split(&asset, "2024-06-10", 2, 1))
        .unwrap();
    b.merge(&a);
    a.at(START + 20)
        .add_transaction(&sell(&account, &asset, "2024-06-11", "15", "50"))
        .unwrap();
    b.at(START + 20)
        .delete_split(asset.id, date("2024-06-10"))
        .unwrap();
    exchange(&mut a, &mut b);
    let mut source = closes(&[("2024-06-03", "50")]);
    source.splits = vec![split(&asset, "2024-06-10", 2, 1)];
    fetch(a.at(START + 30), asset.id, &source);
    let pending = a.store.pending_splits().unwrap();
    assert_eq!((pending.len(), pending[0].held_before), (1, dec("10")));
    a.store
        .apply_reported_split(asset.id, date("2024-06-10"))
        .unwrap();
    a.store
        .performance(Scope::Portfolio, period(), Currency::Eur)
        .unwrap();
}

#[test]
fn two_known_balances_of_a_day_are_kept_and_can_be_corrected() {
    let (mut a, mut b, account, _) = pair();
    let known = |day: &str, amount: &str| cash(&account, "balance", day, amount);
    let (here, there) = (
        known("2024-06-10", "100 EUR"),
        known("2024-06-10", "120 EUR"),
    );
    let (same, too) = (
        known("2024-06-09", "80 EUR"),
        known("2024-06-09", "80.0 EUR"),
    );
    a.store.add_cash(&[here.clone(), same]).unwrap();
    b.store.add_cash(&[there.clone(), too]).unwrap();
    let (into_a, _) = exchange(&mut a, &mut b);
    // Twice the same is no contradiction.
    let problem = Problem::TwoBalances {
        account: account.name.clone(),
        date: date("2024-06-10"),
        currency: Currency::Eur,
    };
    assert_eq!(into_a.problems, [problem]);
    let on = |store: &Store, day: &str| store.cash_balances(date(day)).unwrap().remove(0).amount;
    assert_eq!(on(&a.store, "2024-06-09"), Ok(dec("80")));
    let two = Err(NoBalance::Two(date("2024-06-10")));
    assert_eq!(on(&a.store, "2024-06-20"), two);
    let worth = a
        .store
        .net_worth(Scope::Portfolio, date(TODAY), Currency::Eur);
    assert!(matches!(worth, Err(Error::TwoBalances(_))));

    // Correcting one of them in place, deleting it, or knowing a later one: each is enough.
    let mut corrected = here;
    corrected.kind = there.kind;
    a.at(START + 10).update_cash(&corrected).unwrap();
    assert_eq!(on(&a.store, "2024-06-20"), Ok(dec("120")));
    b.at(START + 10)
        .add_cash(&[known("2024-06-11", "5 EUR")])
        .unwrap();
    assert_eq!(on(&b.store, "2024-06-20"), Ok(dec("5")));
    b.store.delete_cash(there.id).unwrap();
    assert_eq!(on(&b.store, "2024-06-10"), Ok(dec("100")));
}

#[test]
fn a_split_entered_twice_is_reported() {
    let (mut a, mut b, _, asset) = pair();
    a.store
        .set_split(&split(&asset, "2024-06-10", 2, 1))
        .unwrap();
    b.store
        .set_split(&split(&asset, "2024-06-12", 4, 2))
        .unwrap();
    let (into_a, _) = exchange(&mut a, &mut b);
    let problem = Problem::TwoSplits {
        asset: asset.name,
        dates: [date("2024-06-10"), date("2024-06-12")],
    };
    assert_eq!(into_a.problems, [problem]);
}

#[test]
fn the_same_entries_made_on_each_side_are_reported() {
    let (mut a, mut b, account, asset) = pair();
    for device in [&mut a, &mut b] {
        let store = &mut device.store;
        // Twice on one device can be meant.
        for _ in 0..2 {
            store
                .add_transaction(&buy(&account, &asset, "2024-06-04", "1", "9"))
                .unwrap();
        }
        store
            .add_income(&dividend(&account, &asset, "2024-06-05", "3", "0"))
            .unwrap();
        let flows = ["deposit", "balance"].map(|k| cash(&account, k, "2024-06-06", "7 EUR"));
        store.add_cash(&flows).unwrap();
    }
    a.store
        .add_transaction(&buy(&account, &asset, "2024-06-04", "2", "9"))
        .unwrap();
    let (into_a, into_b) = exchange(&mut a, &mut b);
    let twice = |kind, count| Problem::Twice {
        kind,
        account: account.name.clone(),
        count,
    };
    let expected = [
        twice(Kind::Transaction, 2),
        twice(Kind::Income, 1),
        twice(Kind::Cash, 1),
    ];
    assert_eq!(into_a.problems, expected);
    // Once merged, nothing tells that it was not meant.
    assert_eq!(into_b.problems, []);
}

#[test]
fn prices_in_the_currency_before_are_reported() {
    let (mut a, _, _, asset) = pair();
    a.store.unlink_asset(asset.id).unwrap();
    let mut b = a.copy();
    let dollars = Asset {
        currency: Currency::Usd,
        ..asset.clone()
    };
    a.at(START + 10).update_asset(&dollars).unwrap();
    b.at(START + 20)
        .link_asset(asset.id, &listing("EURO"))
        .unwrap();
    fetch(&mut b.store, asset.id, &closes(&[("2024-06-04", "100")]));
    let problem = Problem::TwoCurrencies {
        asset: asset.name.clone(),
    };
    assert_eq!(a.merge(&b).problems, std::slice::from_ref(&problem));
    // Also once the asset is not linked any more.
    let mut c = a.copy();
    c.at(START + 30).unlink_asset(asset.id).unwrap();
    assert_eq!(b.merge(&c).problems, [problem]);
    // Choosing the source again corrects it.
    a.at(START + 40)
        .link_asset(asset.id, &listing("DOLLAR"))
        .unwrap();
    assert_eq!(a.store.prices(asset.id).unwrap(), []);
}

#[test]
fn portfolios_started_apart_are_kept_side_by_side() {
    let mut a = Device::new();
    let (_, share) = add_holding(&mut a.store, Currency::Eur);
    a.store.link_asset(share.id, &listing("SHR")).unwrap();
    let mut b = Device::new();
    b.store.add_account(&account("  BROKER ")).unwrap();
    let same = asset("Another name", Currency::Eur);
    b.store.add_asset(&same).unwrap();
    b.store.link_asset(same.id, &listing("SHR")).unwrap();
    b.store
        .add_asset(&asset("Different", Currency::Eur))
        .unwrap();
    let merge = a.merge(&b);
    let alike: Vec<_> = merge
        .lookalikes
        .iter()
        .map(|alike| (alike.kind, alike.name.as_str()))
        .collect();
    assert_eq!(alike, [(Kind::Account, "Broker"), (Kind::Asset, "Share")]);
    assert_eq!(a.store.accounts().unwrap().len(), 2);
    assert_eq!(a.store.assets().unwrap().len(), 3);
    // From now on, both know them.
    b.merge(&a);
    assert_eq!(a.merge(&b).lookalikes, []);
}

#[test]
fn the_portfolio_is_backed_up_first() {
    let (mut a, mut b, account, asset) = pair();
    let added = buy(&account, &asset, "2024-06-04", "1", "1");
    b.store.add_transaction(&added).unwrap();
    a.merge(&b);
    // Not when there is nothing to do.
    a.merge(&b);
    let backups = AutomaticBackups::of(&a.path());
    let [before] = backups.list().unwrap()[..] else {
        panic!("one backup expected");
    };
    assert_eq!(before.reason, Reason::Merge);
    let folder = tempfile::tempdir().unwrap();
    let before = Backup::read(backups.open(&before.name()).unwrap(), folder.path()).unwrap();
    let restored = Store::restore(&folder.path().join("a.db"), &before, clock()).unwrap();
    let count = |store: &Store| store.transactions(Scope::Portfolio).unwrap().len();
    assert_eq!((count(&restored), count(&a.store)), (1, 2));
}

/// Small deterministic generator (Knuth's MMIX constants).
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % limit
    }

    fn pick<'a, T>(&mut self, list: &'a [T]) -> Option<&'a T> {
        (!list.is_empty()).then(|| &list[self.below(list.len())])
    }

    fn day(&mut self) -> String {
        format!("2024-06-{:02}", 1 + self.below(8))
    }

    fn number(&mut self) -> String {
        (1 + self.below(5)).to_string()
    }
}

/// One change of an alert or a mark, or a check, which changes nothing that devices exchange.
fn change_alert(store: &mut Store, random: &mut Random) -> Result<()> {
    let (assets, alerts) = (store.assets()?, store.alerts()?);
    let (day, number) = (random.day(), random.number());
    let asset = random.pick(&assets);
    match (random.below(6), asset, random.pick(&alerts)) {
        (0, Some(asset), _) => store.add_alert(&alert(if random.below(2) == 0 {
            price_rule(asset, Side::Above, &number, &day)
        } else {
            gain_rule(asset, Side::Below, &number)
        })),
        (1, ..) => store.add_alert(&alert(value_rule(Side::Below, &number, Currency::Eur))),
        (2, Some(asset), _) => store.watch_asset(asset.id, random.below(2) == 0),
        (3, _, Some(changed)) => {
            let mut changed = changed.clone();
            changed.paused = !changed.paused;
            store.update_alert(&changed)
        }
        (4, _, Some(deleted)) => store.delete_alert(deleted.id),
        _ => {
            store.check_alerts(date(&day))?;
            Ok(())
        }
    }
}

/// One change like those of the application, which can be refused.
fn change(store: &mut Store, random: &mut Random, is_quiet: bool) -> Result<()> {
    if random.below(6) == 0 {
        return change_alert(store, random);
    }
    let (accounts, assets) = (store.accounts()?, store.assets()?);
    let transactions = store.transactions(Scope::Portfolio)?;
    let entries = store.cash_entries(Scope::Portfolio)?;
    let (day, number) = (random.day(), random.number());
    // Mostly updates and deletions: what they leave is rare when much is entered.
    let choice = if is_quiet {
        [0, 11, 14, 17, 18, 19, 20, 21, 22, 23, 24][random.below(11)]
    } else {
        random.below(30)
    };
    if let (Some(account), Some(asset)) = (random.pick(&accounts), random.pick(&assets)) {
        match choice {
            0..=2 => return store.add_transaction(&buy(account, asset, &day, "5", &number)),
            3 => {
                let make = [sell, short_sell, buy_back, buy][random.below(4)];
                return store.add_transaction(&make(account, asset, &day, &number, "9"));
            }
            4 => return store.add_income(&dividend(account, asset, &day, &number, "0")),
            5 => return store.add_income(&interest(account, &day, &number, "0")),
            6 | 7 => {
                let kind = ["balance", "deposit"][random.below(2)];
                return store.add_cash(&[cash(account, kind, &day, &format!("{number} EUR"))]);
            }
            8 => {
                let mut account = account.clone();
                account.name = Name::new(&number).unwrap();
                return store.update_account(&account);
            }
            9 => return store.delete_account(account.id),
            10 => {
                let symbol = Some(Name::new(&number).unwrap());
                return store.update_asset(&Asset {
                    symbol,
                    ..asset.clone()
                });
            }
            11 => {
                // Like a user who gives it up.
                for transaction in store.transactions(Scope::Asset(asset.id))? {
                    store.delete_transaction(transaction.id)?;
                }
                return store.delete_asset(asset.id);
            }
            12 => return store.set_price(&price(asset, &day, &number)),
            13 => return store.delete_price(asset.id, date(&day)),
            14 => return store.restore_fetched_price(asset.id, date(&day)),
            15 => return store.set_split(&split(asset, &day, 2, 1)),
            16 => return store.delete_split(asset.id, date(&day)),
            17 => return store.link_asset(asset.id, &listing(["X", "Y"][random.below(2)])),
            18 => return store.unlink_asset(asset.id),
            19..=21 => {
                if let Some(request) = store.price_request(asset.id, date(TODAY))? {
                    let mut history = closes(&[(&day, &number), ("2024-06-09", "4")]);
                    history.dividends = [(date("2024-06-05"), amount("1"))].into();
                    if random.below(3) == 0 {
                        history.splits = vec![split(asset, "2024-06-07", 3, 1)];
                    }
                    let _ = store.record_prices(&request.whole(), &history)?;
                }
                return Ok(());
            }
            22 => return store.ignore_reported_split(asset.id, date("2024-06-07")),
            23 => return store.apply_reported_split(asset.id, date("2024-06-07")),
            _ => {}
        }
    }
    let items = store.manual_items()?;
    match choice {
        24 => match random.pick(&store.proposed_dividends()?) {
            Some(proposed) if random.below(2) == 0 => store.ignore_dividends(&[proposed.key]),
            Some(proposed) => store.confirm_dividends(&[ReceivedDividend {
                owed: proposed.owed,
                key: proposed.key,
                date: date(&day),
                payment: Payment::new(amount(&number), amount("0"))?,
                currency: Currency::Eur,
                note: None,
            }]),
            None => Ok(()),
        },
        25 => match random.pick(&items) {
            Some(item) if random.below(3) == 0 => store.delete_manual_item(item.id),
            Some(item) => store.set_manual_value(&value(item, &day, &number)),
            None => Ok(()),
        },
        26 => match random.pick(&entries) {
            Some(entry) => store.delete_cash(entry.id),
            None => store.set_exchange_rate(&rate(&day, &number)),
        },
        _ => match random.pick(&transactions) {
            Some(transaction) if random.below(3) == 0 => {
                let mut transaction = transaction.clone();
                transaction.note = Some(number);
                store.update_transaction(&transaction)
            }
            Some(transaction) => store.delete_transaction(transaction.id),
            None => store.add_account(&account(&number)),
        },
    }
}

/// Random changes on three devices with clocks that differ, which sometimes merge.
fn random_devices(random: &mut Random) -> [Device; 3] {
    let mut first = Device::new();
    for name in ["One", "Two"] {
        first.store.add_account(&account(name)).unwrap();
        let share = asset(name, Currency::Eur);
        first.store.add_asset(&share).unwrap();
        first.store.link_asset(share.id, &listing("X")).unwrap();
    }
    let home = item("Home", ItemKind::RealEstate, Currency::Eur);
    add_item(&mut first.store, &home, &[("2024-06-01", "1")]);
    let mut devices = [first.copy(), first.copy(), first];
    let clocks = [0, 0, 0].map(|_| i64::try_from(random.below(7)).unwrap() - 3);
    let mut time = 0;
    let is_quiet = random.below(2) == 0;
    for _ in 0..random.below(60) {
        time += i64::try_from(random.below(3)).unwrap();
        let chosen = random.below(3);
        devices[chosen].at(START + time + clocks[chosen]);
        if random.below(12) == 0 {
            let other = devices[(chosen + 1 + random.below(2)) % 3].copy();
            devices[chosen].merge(&other);
        } else {
            let changed = change(&mut devices[chosen].store, random, is_quiet);
            let refused = match &changed {
                Err(
                    Error::InUse(_)
                    | Error::NotFound(_)
                    | Error::DateTaken(_)
                    | Error::BalanceTaken(_),
                ) => true,
                Err(error) => error.is_impossible_holding(),
                Ok(()) => false,
            };
            assert!(changed.is_ok() || refused, "{changed:?}");
        }
    }
    devices
}

fn joined(a: &Device, b: &Device) -> Device {
    let mut merged = a.copy();
    merged.merge(b);
    merged
}

#[test]
fn every_order_of_merging_gives_the_same_rows() {
    let mut brought_back = 0;
    let mut hidden = 0;
    for seed in 0..20 {
        let devices = random_devices(&mut Random(seed));
        let [a, b, c] = &devices;
        let ab = joined(a, b);
        assert_eq!(ab.rows(), joined(b, a).rows(), "{seed}");
        assert_eq!(joined(a, a).rows(), a.rows(), "{seed}");
        assert_eq!(joined(&ab, b).rows(), ab.rows(), "{seed}");
        let all = joined(&ab, c);
        assert_eq!(all.rows(), joined(a, &joined(b, c)).rows(), "{seed}");
        assert_eq!(all.rows(), joined(b, &joined(c, a)).rows(), "{seed}");

        // Apart from the merge itself: what the user entered is there unless it was deleted later.
        let mut expected: BTreeMap<String, (String, bool)> = BTreeMap::new();
        for (id, row) in devices.iter().flat_map(Device::entered) {
            let latest = expected.entry(id).or_insert_with(|| row.clone());
            *latest = row.max(latest.clone());
        }
        assert_eq!(all.entered(), expected, "{seed}");
        // The result is a valid backup, and what it can show is shown.
        all.backup();
        all.store.proposed_dividends().unwrap();
        all.store.pending_splits().unwrap();
        for account in all.store.accounts().unwrap() {
            let result = all
                .store
                .performance(Scope::Account(account.id), period(), Currency::Eur);
            let expected = matches!(
                result,
                Ok(_) | Err(Error::MissingData(_) | Error::Oversell { .. })
            );
            assert!(expected, "{result:?}");
        }
        let marked = |digit: &str| all.rows().iter().filter(|row| row.contains(digit)).count();
        brought_back += marked("1Z\"");
        hidden += marked("2Z\"");
    }
    // The histories reach the special cases.
    assert!(brought_back > 0 && hidden > 0);
}

/// Prints how long a large merge takes: `cargo test --release -- --ignored --nocapture`.
#[test]
#[ignore = "a measure, not a check"]
#[expect(clippy::print_stdout, reason = "it prints a measure")]
fn a_large_merge_is_fast() {
    let mut a = Device::new();
    let (holder, first) = add_holding(&mut a.store, Currency::Eur);
    let mut b = a.copy();
    let assets: Vec<_> = (0..20)
        .map(|n| asset(&n.to_string(), Currency::Eur))
        .collect();
    for (device, offset) in [(&mut a, 0), (&mut b, 10)] {
        let db = Connection::open(device.path()).unwrap();
        for share in &assets {
            device.store.add_asset(share).unwrap();
        }
        let days = date("2010-01-01").series(jiff::ToSpan::days(1)).take(3000);
        db.execute_batch("BEGIN").unwrap();
        let mut insert = db
            .prepare("INSERT INTO price VALUES (?1, ?2, '12.34', ?3, NULL, 1)")
            .unwrap();
        let stamp = format!("2024-07-01T00:00:{:02}.000000Z", offset);
        for day in days {
            for share in &assets {
                insert
                    .execute([&share.id.to_string(), &day.to_string(), &stamp])
                    .unwrap();
            }
        }
        let sql = "INSERT INTO \"transaction\" VALUES
                   (?1, ?2, ?3, 'buy', '2020-01-01', NULL, '1', '1', 'EUR', '0', 'EUR', NULL, ?4, NULL)";
        let mut insert = db.prepare(sql).unwrap();
        for _ in 0..10_000 {
            let id = buy(&holder, &first, "2020-01-01", "1", "1").id.to_string();
            insert
                .execute([&id, &holder.id.to_string(), &first.id.to_string(), &stamp])
                .unwrap();
        }
        db.execute_batch("COMMIT").unwrap();
    }
    let other = b.backup();
    let start = Instant::now();
    a.store.preview_merge(&other).unwrap();
    println!("preview: {:?}", start.elapsed());
    let start = Instant::now();
    a.store.merge(&a.path(), &other).unwrap();
    println!("merge: {:?}", start.elapsed());
    assert_eq!(
        a.store.transactions(Scope::Portfolio).unwrap().len(),
        20_000
    );
}

#[test]
fn an_impossible_short_history_is_told_and_can_be_corrected() {
    let mut a = Device::new();
    let (account, asset) = add_holding(&mut a.store, Currency::Eur);
    let other = common::account("Other");
    a.store.add_account(&other).unwrap();
    let sale = short_sell(&account, &asset, "2024-06-03", "10", "100");
    a.store.add_transaction(&sale).unwrap();
    a.store
        .add_income(&paid(
            &account,
            IncomeKind::BorrowFee(asset.id),
            "2024-06-04",
            "1",
        ))
        .unwrap();
    a.store
        .set_price(&price(&asset, "2024-06-03", "100"))
        .unwrap();
    let mut b = a.copy();
    // Each is possible alone: 8 + 8 of 10 owed, and one side sells short what the other buys.
    let backs = ["2024-06-05", "2024-06-06"].map(|day| buy_back(&account, &asset, day, "8", "90"));
    a.at(START + 10).add_transaction(&backs[0]).unwrap();
    b.at(START + 20).add_transaction(&backs[1]).unwrap();
    a.store
        .add_transaction(&buy(&other, &asset, "2024-06-04", "1", "90"))
        .unwrap();
    b.store
        .add_transaction(&short_sell(&other, &asset, "2024-06-05", "1", "90"))
        .unwrap();
    let (into_a, into_b) = exchange(&mut a, &mut b);
    let (asset_name, day) = (asset.name.clone(), date);
    let mut problems = vec![
        Problem::OverBuyBack {
            account: account.name.clone(),
            asset: asset_name.clone(),
            date: day("2024-06-06"),
        },
        Problem::HeldAndShort {
            account: other.name.clone(),
            asset: asset_name,
            date: day("2024-06-05"),
        },
    ];
    let mut found = into_a.problems.clone();
    found.sort_by_key(|problem| format!("{problem:?}"));
    problems.sort_by_key(|problem| format!("{problem:?}"));
    assert_eq!(found, problems);
    assert_eq!(into_a.problems, into_b.problems);
    let result = a
        .store
        .performance(Scope::Account(account.id), period(), Currency::Eur);
    assert!(matches!(result, Err(Error::OverBuyBack { .. })));
    // The cash still follows: 1000 held back, 800 released, then the 200 that remain. Two buy backs
    // cost 1440 and the lender gets 1. A sale of units held holds nothing back.
    for (account, known, expected) in [(&account, "5000 EUR", "4559"), (&other, "500 EUR", "410")] {
        let known = cash(account, "balance", "2024-06-01", known);
        a.store.add_cash(&[known]).unwrap();
        let mut balances = a.store.cash_balances(date("2024-06-30")).unwrap();
        balances.retain(|balance| balance.account == account.id);
        assert_eq!(balances[0].amount, Ok(dec(expected)));
    }

    let correction = Edit::Correct(account.id, asset.id);
    let proposal = a.store.blockers(correction, &[]).unwrap();
    let two = Quantity::new(dec("2")).unwrap();
    assert_eq!(proposal.sales[0].held, two.get());
    a.at(START + 30)
        .edit_with_sales(correction, &proposal.sales, &[(backs[1].id, Some(two))])
        .unwrap();
    // The purchase and the short sale cannot both stay.
    let units = a.store.transactions(Scope::Holding(other.id, asset.id));
    a.store.delete_transaction(units.unwrap()[1].id).unwrap();
    a.store
        .performance(Scope::Portfolio, period(), Currency::Eur)
        .unwrap();
}

#[test]
fn units_held_and_sold_short_are_corrected_by_any_change() {
    let mut a = Device::new();
    let (account, asset) = add_holding(&mut a.store, Currency::Eur);
    let other = common::account("Other");
    a.store.add_account(&other).unwrap();
    let mut b = a.copy();
    let sale = short_sell(&account, &asset, "2024-06-03", "10", "100");
    a.at(START + 10).add_transaction(&sale).unwrap();
    let purchase = buy(&account, &asset, "2024-06-05", "10", "90");
    b.at(START + 20).add_transaction(&purchase).unwrap();
    exchange(&mut a, &mut b);
    let holding = Scope::Holding(account.id, asset.id);
    let error = |store: &Store| store.units(account.id, asset.id, date("2024-06-30")).err();
    assert!(matches!(error(&a.store), Some(Error::BuyWhileShort { .. })));

    // Each is one change of the form, and one that corrects nothing is accepted too.
    let changed = |change: fn(&mut Transaction)| {
        let mut changed = purchase.clone();
        change(&mut changed);
        changed
    };
    let mut elsewhere = purchase.clone();
    elsewhere.account = other.id;
    for (corrected, is_enough) in [
        (changed(|t| t.kind = TransactionKind::BuyBack), true),
        (elsewhere, true),
        (
            changed(|t| t.quantity = Quantity::new(dec("5")).unwrap()),
            false,
        ),
    ] {
        let mut device = a.copy();
        device.store.update_transaction(&corrected).unwrap();
        assert_eq!(error(&device.store).is_none(), is_enough, "{corrected:?}");
    }
    for transaction in a.store.transactions(holding).unwrap() {
        let mut device = a.copy();
        device.store.delete_transaction(transaction.id).unwrap();
        assert!(error(&device.store).is_none());
    }
}
