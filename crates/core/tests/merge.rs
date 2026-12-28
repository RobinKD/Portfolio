//! Merging portfolios: the same rows on every device, whatever the order, and nothing lost.
#![cfg(test)]

mod common;
#[path = "common/cash.rs"]
mod entries;
#[path = "common/items.rs"]
mod items;
#[path = "common/received.rs"]
mod received;

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicI64, Ordering},
    },
    time::Instant,
};

use common::{account, add_holding, asset, buy, clock, date, dec, price, rate, sell, split};
use entries::cash;
use items::{add_item, item, value};
use jiff::Timestamp;
use portfolio_core::{
    AutomaticBackups, Backup, Error, Period, PriceHistory, Reason, ReceivedDividend, Result, Scope,
    Store,
    domain::{Account, Amount, Asset, Currency, ItemKind, Listing, Name, Payment, Source},
};
use received::{dividend, interest};
use rusqlite::{Connection, types::Value};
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
    fn merge(&mut self, other: &Self) -> bool {
        self.store.merge(&self.path(), &other.backup()).unwrap()
    }

    /// Every row, as stored.
    fn rows(&self) -> Vec<String> {
        let db = Connection::open(self.path()).unwrap();
        let tables: Vec<String> = db
            .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name")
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
                   UNION ALL SELECT id, updated_at, deleted_at IS NULL FROM cash_entry";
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
    Box::new(move || Timestamp::from_second(seconds.load(Ordering::Relaxed)).unwrap())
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

fn period() -> Period {
    Period::new(date("2024-01-01"), date(TODAY)).unwrap()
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

#[test]
fn times_no_clock_gives_are_refused() {
    let (mut a, b, _, _) = pair();
    let raw = Connection::open(b.path()).unwrap();
    let sql = "UPDATE account SET updated_at = '9999-12-30T00:00:00.000000Z'";
    raw.execute(sql, []).unwrap();
    let before = a.rows();
    let refused = a.store.merge(&a.path(), &b.backup());
    assert!(matches!(refused, Err(Error::Corrupt { .. })));
    assert_eq!(a.rows(), before);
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

/// One change like those of the application, which can be refused.
fn change(store: &mut Store, random: &mut Random, is_quiet: bool) -> Result<()> {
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
            3 => return store.add_transaction(&sell(account, asset, &day, &number, "9")),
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
            let refused = matches!(
                changed,
                Err(Error::Oversell { .. }
                    | Error::InUse(_)
                    | Error::NotFound(_)
                    | Error::DateTaken(_)
                    | Error::BalanceTaken(_))
            );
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
    a.store.merge(&a.path(), &other).unwrap();
    println!("merge: {:?}", start.elapsed());
    assert_eq!(
        a.store.transactions(Scope::Portfolio).unwrap().len(),
        20_000
    );
}
