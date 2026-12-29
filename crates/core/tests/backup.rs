//! Backups: complete copies, files nobody should trust, and automatic backups.
#![cfg(test)]

#[path = "common/alerts.rs"]
mod alerts;
mod common;
#[path = "common/cash.rs"]
mod entries;
#[path = "common/items.rs"]
mod items;
#[path = "common/received.rs"]
mod received;

use std::{
    fs::{self, File},
    io::{Cursor, Read, repeat},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use alerts::{alert, day_rule, gain_rule, price_rule, value_rule};
use common::{account, add_holding, asset, buy, clock, date, price, rate, sell, split};
use entries::cash;
use items::{add_item, item};
use jiff::Timestamp;
use portfolio_core::{
    AutomaticBackups, Backup, Clock, Error, Period, PriceHistory, Reason, ReceivedDividend,
    Recorded, Result, Scope, Store, Summary,
    domain::{Amount, Currency, ItemKind, Listing, Name, Side, Source},
};
use received::{dividend, interest};
use rusqlite::Connection;
use tempfile::TempDir;

/// A folder with a portfolio that has everything, deleted rows included.
struct Fixture {
    folder: TempDir,
    store: Store,
}

impl Fixture {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let mut store = Store::open(folder.path().join("portfolio.db"), clock()).unwrap();
        let (broker, share) = add_holding(&mut store, Currency::Usd);
        let deleted = buy(&broker, &share, "2024-01-03", "1", "1");
        for transaction in [
            &buy(&broker, &share, "2024-01-02", "10.50", "3.0"),
            &sell(&broker, &share, "2024-02-02", "21", "2"),
            &deleted,
        ] {
            // The sale needs the split.
            store.set_split(&split(&share, "2024-01-20", 2, 1)).unwrap();
            store.add_transaction(transaction).unwrap();
        }
        store.delete_transaction(deleted.id).unwrap();
        let deleted = interest(&broker, "2024-01-15", "1", "0");
        for income in [
            &dividend(&broker, &share, "2024-02-05", "1.50", "0.225"),
            &deleted,
        ] {
            store.add_income(income).unwrap();
        }
        store.delete_income(deleted.id).unwrap();
        let entries = [
            ("balance", "2024-01-03", "-1.50 USD"),
            ("deposit", "2024-02-06", "20 USD"),
            ("withdrawal", "2024-02-07", "3 EUR"),
        ];
        let entries = entries.map(|(kind, day, amount)| cash(&broker, kind, day, amount));
        store.add_cash(&entries).unwrap();
        store.delete_cash(entries[2].id).unwrap();
        let items = [
            item("Home", ItemKind::RealEstate, Currency::Eur),
            item("Old car", ItemKind::Vehicle, Currency::Usd),
        ];
        for item in &items {
            add_item(
                &mut store,
                item,
                &[("2024-01-04", "20.50"), ("2024-02-04", "0")],
            );
        }
        store.delete_manual_item(items[1].id).unwrap();
        store
            .delete_manual_value(items[0].id, date("2024-02-04"))
            .unwrap();
        store.set_price(&price(&share, "2024-01-02", "3")).unwrap();
        store.set_exchange_rate(&rate("2024-01-02", "1.1")).unwrap();
        let listing = Listing {
            source: Source::Yahoo,
            symbol: Name::new("SHR").unwrap(),
        };
        store.link_asset(share.id, &listing).unwrap();
        let day = date("2024-01-31");
        let request = store.price_request(share.id, day).unwrap().unwrap();
        let history = PriceHistory {
            closes: [(day, Amount::new(3.into()).unwrap())].into(),
            splits: vec![split(&share, "2024-01-30", 5, 1)],
            dividends: ["2024-01-25", "2024-01-26"]
                .map(|day| (date(day), Amount::new(1.into()).unwrap()))
                .into(),
            only_current: None,
        };
        let recorded = store.record_prices(&request, &history).unwrap();
        assert_eq!(recorded, Recorded::Saved);
        store
            .ignore_reported_split(share.id, date("2024-01-30"))
            .unwrap();
        let [first, second] = store.proposed_dividends().unwrap()[..] else {
            panic!("two dividends expected");
        };
        store.ignore_dividends(&[first.key]).unwrap();
        let payment = dividend(&broker, &share, "2024-02-05", "21", "3").payment;
        let received = ReceivedDividend {
            owed: false,
            key: second.key,
            date: date("2024-02-20"),
            payment,
            currency: Currency::Usd,
            note: None,
        };
        store.confirm_dividends(&[received]).unwrap();
        let unused = asset("Unused", Currency::Eur);
        store.add_asset(&unused).unwrap();
        store.set_price(&price(&unused, "2024-01-02", "3")).unwrap();
        store.delete_asset(unused.id).unwrap();
        for rule in [
            price_rule(&share, Side::Above, "3.50", "2024-01-31"),
            day_rule(&share, Side::Below, "5"),
            gain_rule(&share, Side::Above, "10"),
            value_rule(Side::Below, "20", Currency::Eur),
        ] {
            let mut alert = alert(rule);
            alert.note = Some("Note é“”".into());
            alert.paused = rule.side() == Side::Below;
            store.add_alert(&alert).unwrap();
        }
        let deleted = store.alerts().unwrap().remove(1);
        store.delete_alert(deleted.id).unwrap();
        store.watch_asset(share.id, true).unwrap();
        Self { folder, store }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn back_up(&self) -> PathBuf {
        let path = self.path("copy.portfolio-backup");
        self.store.back_up(&path).unwrap();
        path
    }

    fn read(&self, source: impl Read) -> Result<Backup> {
        Backup::read(source, self.folder.path())
    }

    /// Error of a backup after these changes to it, made without the application.
    fn refused(&self, sql: &str) -> Error {
        let path = self.back_up();
        let connection = Connection::open(&path).unwrap();
        connection
            .pragma_update(None, "foreign_keys", false)
            .unwrap();
        connection.execute_batch(sql).unwrap();
        drop(connection);
        let error = self.read(File::open(path).unwrap()).unwrap_err();
        self.assert_no_leftovers();
        error
    }

    /// Everything temporary is gone.
    fn assert_no_leftovers(&self) {
        for entry in fs::read_dir(self.folder.path()).unwrap() {
            let name = entry.unwrap().file_name();
            let known = ["portfolio.db", "copy.portfolio-backup", "backups"];
            assert!(known.iter().any(|known| name == **known), "{name:?}");
        }
    }
}

/// Every row of every table, as text.
fn dump(path: &Path) -> Vec<String> {
    let mut columns = VERSION_1.map(|(table, _)| (table, "*")).to_vec();
    columns.extend([
        ("market_link", "*"),
        ("reported_split", "*"),
        ("income", "*"),
        ("cash_entry", "*"),
        ("reported_dividend", "*"),
        ("dividend_answer", "*"),
        ("manual_item", "*"),
        ("manual_value", "*"),
        ("alert", "*"),
        ("watched_asset", "*"),
    ]);
    dump_columns(path, &columns)
}

/// Columns of version 1 of the schema.
const VERSION_1: [(&str, &str); 6] = [
    ("account", "id, name, currency, updated_at, deleted_at"),
    (
        "asset",
        "id, name, symbol, kind, currency, updated_at, deleted_at",
    ),
    (
        "transaction",
        "id, account_id, asset_id, kind, date, quantity, unit_price, fee, note, updated_at, deleted_at",
    ),
    (
        "split",
        "asset_id, date, numerator, denominator, updated_at, deleted_at",
    ),
    ("price", "asset_id, date, price, updated_at, deleted_at"),
    ("exchange_rate", "date, usd_per_eur, updated_at, deleted_at"),
];

/// Columns that version 2 added.
const VERSION_2: [(&str, &str); 4] = [
    ("price", "asset_id, date, fetched"),
    ("exchange_rate", "date, fetched"),
    (
        "market_link",
        "asset_id, source, symbol, fetched_since, updated_at, deleted_at",
    ),
    (
        "reported_split",
        "asset_id, date, numerator, denominator, ignored, updated_at, deleted_at",
    ),
];

/// Columns that version 3 added.
const VERSION_3: [(&str, &str); 1] = [(
    "transaction",
    "id, time, price_currency, fee_currency, updated_at",
)];

fn dump_columns(path: &Path, tables: &[(&str, &str)]) -> Vec<String> {
    let db = Connection::open(path).unwrap();
    let mut rows = Vec::new();
    for (table, columns) in tables {
        let sql = format!("SELECT {columns} FROM \"{table}\"");
        let mut statement = db.prepare(&sql).unwrap();
        let columns = statement.column_count();
        let found = statement.query_map([], |row| {
            let values = (0..columns).map(|index| row.get_ref(index).map(|v| format!("{v:?}")));
            Ok(format!(
                "{table} {:?}",
                values.collect::<rusqlite::Result<Vec<_>>>()?
            ))
        });
        rows.extend(found.unwrap().map(rusqlite::Result::unwrap));
    }
    rows.sort();
    rows
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

/// Restored, a later change of such a row would have no time that can be stored or read.
#[test]
fn times_no_clock_gives_are_refused() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("portfolio.db");
    let mut store = Store::open(&path, clock()).unwrap();
    add_holding(&mut store, Currency::Eur);
    drop(store);
    for (time, is_read) in [("8999-12-31", true), ("9999-12-30", false)] {
        let sql = format!("UPDATE account SET updated_at = '{time}T00:00:00.000000Z'");
        Connection::open(&path).unwrap().execute(&sql, []).unwrap();
        let backup = Backup::of_database(&path, folder.path());
        assert_eq!(backup.is_ok(), is_read, "{time}");
    }
}

/// Everyone who tried the first pre-release has such a file.
#[test]
fn a_file_of_the_first_pre_release_keeps_its_rows_and_results() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("portfolio.db");
    let written = Connection::open(&path).unwrap();
    for sql in [
        include_str!("../src/schema.sql"),
        include_str!("files/written-by-0.1.0-dev.1.sql"),
        "PRAGMA user_version = 1",
    ] {
        written.execute_batch(sql).unwrap();
    }
    drop(written);
    let content = fs::read(&path).unwrap();
    let rows = dump_columns(&path, &VERSION_1);

    // Market value, net gain and return the pre-release showed.
    let results = |store: &Store| {
        for (start, end, currency, expected) in [
            (
                "2020-02-29",
                "2026-12-27",
                Currency::Eur,
                "6136.9567367640939967823718275 3760.4993469767123247579496484 183.46383016090231487691660664",
            ),
            (
                "2022-02-01",
                "2024-06-30",
                Currency::Usd,
                "2714.79299956880175000074991 87.55113549156984053069509 2.8433007611046548582826507927",
            ),
        ] {
            let period = Period::new(date(start), date(end)).unwrap();
            let result = store.performance(Scope::Portfolio, period, currency);
            let result = result.unwrap();
            let percent = result.return_percent.unwrap().normalize();
            let (value, gain) = (result.market_value.normalize(), result.net_gain.normalize());
            assert_eq!(format!("{value} {gain} {percent}"), expected);
        }
        let period = Period::new(date("2020-02-29"), date("2026-12-27")).unwrap();
        let accounts = store.accounts().unwrap();
        let assets = store.assets().unwrap();
        let scopes = accounts.iter().map(|account| Scope::Account(account.id));
        let scopes = scopes.chain(assets.iter().map(|asset| Scope::Asset(asset.id)));
        let values: Vec<_> = scopes
            .map(|scope| {
                let result = store.performance(scope, period, Currency::Eur).unwrap();
                let (value, gain) = (result.market_value, result.net_gain);
                format!(
                    "{} {}",
                    value.round_dp(9).normalize(),
                    gain.round_dp(9).normalize()
                )
            })
            .collect();
        assert_eq!(
            values,
            [
                "3010.950877887 2374.432976347",
                "3126.005858877 1386.06637063",
                "4063.499999055 2648.848476825",
                "2073.456737709 1111.650870151",
                "0 0"
            ]
        );
    };
    let store = Store::open(&path, clock()).unwrap();
    results(&store);
    let copy = folder.path().join("copy.portfolio-backup");
    store.back_up(&copy).unwrap();
    drop(store);
    // Opening it upgraded the schema and kept every value, after a backup of the file.
    assert_eq!(dump_columns(&path, &VERSION_1), rows);
    let by_hand =
        "SELECT (SELECT sum(fetched) FROM price) + (SELECT sum(fetched) FROM exchange_rate)
                       + (SELECT count(*) FROM market_link)";
    let upgraded = Connection::open(&path).unwrap();
    let fetched: i64 = upgraded.query_row(by_hand, [], |row| row.get(0)).unwrap();
    assert_eq!(fetched, 0);
    let automatic = AutomaticBackups::of(&path);
    let [before] = automatic.list().unwrap()[..] else {
        panic!("one backup expected");
    };
    assert_eq!(before.reason, Reason::Update);
    let kept = folder.path().join("backups").join(before.name());
    assert_eq!(dump_columns(&kept, &VERSION_1), rows);
    let version = |path: &Path| -> i64 {
        let db = Connection::open(path).unwrap();
        db.pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap()
    };
    assert_eq!((version(&kept), version(&path)), (1, 8));

    // A backup made by the pre-release can be read too.
    let old = Backup::read(&content[..], folder.path()).unwrap();
    let restored = folder.path().join("restored.db");
    results(&Store::restore(&restored, &old, clock()).unwrap());
    assert_eq!(dump_columns(&restored, &VERSION_1), rows);

    let backup = Backup::read(File::open(&copy).unwrap(), folder.path()).unwrap();
    let store = Store::restore(&path, &backup, clock()).unwrap();
    results(&store);
    assert_eq!(dump_columns(&path, &VERSION_1), rows);
}

/// Writes a file of version 2 of the schema, then changes it without the application.
fn write_schema_2(path: &Path, change: &str) {
    let written = Connection::open(path).unwrap();
    for sql in [
        "PRAGMA foreign_keys = OFF",
        include_str!("../src/schema.sql"),
        include_str!("../src/schema_2.sql"),
        include_str!("files/written-by-schema-2.sql"),
        "PRAGMA user_version = 2",
        change,
    ] {
        written.execute_batch(sql).unwrap();
    }
}

/// Files with fetched prices, answers about splits, and deleted rows of deleted assets.
#[test]
fn a_file_of_the_second_schema_keeps_its_rows_and_results() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("portfolio.db");
    write_schema_2(&path, "");
    let content = fs::read(&path).unwrap();
    let columns = [&VERSION_1[..], &VERSION_2[..]].concat();
    let rows = dump_columns(&path, &columns);

    let results = |store: &Store| {
        for (start, currency, expected) in [
            (
                "2025-02-03",
                Currency::Eur,
                "6515.5142853632654799420832978 731.50211229043490448644290306 13.090037323111928175351713715",
            ),
            (
                "2025-07-01",
                Currency::Usd,
                "7649.86532244501 914.71202036501 13.289625583866136653025036768",
            ),
        ] {
            let period = Period::new(date(start), date("2025-12-31")).unwrap();
            let result = store.performance(Scope::Portfolio, period, currency);
            let result = result.unwrap();
            let percent = result.return_percent.unwrap().normalize();
            let (value, gain) = (result.market_value.normalize(), result.net_gain.normalize());
            assert_eq!(format!("{value} {gain} {percent}"), expected);
        }
    };
    results(&Store::open(&path, clock()).unwrap());
    assert_eq!(dump_columns(&path, &columns), rows);
    // Deleted transactions too take the currency of their asset, which can be deleted.
    let currencies = |path: &Path| -> Vec<String> {
        let db = Connection::open(path).unwrap();
        let sql = "SELECT asset.currency || price_currency || fee_currency || ifnull(time, '')
                   FROM \"transaction\" JOIN asset ON asset.id = asset_id
                   ORDER BY \"transaction\".rowid";
        let mut statement = db.prepare(sql).unwrap();
        let rows = statement.query_map([], |row| row.get(0)).unwrap();
        rows.map(rusqlite::Result::unwrap).collect()
    };
    let (euros, dollars) = ("EUREUREUR", "USDUSDUSD");
    let expected = [euros, euros, dollars, dollars, dollars, dollars, dollars];
    assert_eq!(currencies(&path), expected);

    let old = Backup::read(&content[..], folder.path()).unwrap();
    let restored = folder.path().join("restored.db");
    results(&Store::restore(&restored, &old, clock()).unwrap());
    assert_eq!(dump_columns(&restored, &columns), rows);
    assert_eq!(currencies(&restored), expected);
    let merged = folder.path().join("merged.db");
    let mut store = Store::open(&merged, clock()).unwrap();
    store.merge(&merged, &old).unwrap();
    results(&store);
    assert_eq!(store.preview_merge(&old).unwrap().counts.len(), 0);
}

/// Files with transactions in the other currency, with a time, and an asset no longer linked.
#[test]
fn a_file_of_the_third_schema_keeps_its_rows_and_results() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("portfolio.db");
    let written = Connection::open(&path).unwrap();
    for sql in [
        "PRAGMA foreign_keys = OFF",
        include_str!("../src/schema.sql"),
        include_str!("../src/schema_2.sql"),
        include_str!("../src/schema_3.sql"),
        include_str!("files/written-by-schema-3.sql"),
        "PRAGMA user_version = 3",
    ] {
        written.execute_batch(sql).unwrap();
    }
    drop(written);
    let content = fs::read(&path).unwrap();
    let columns = [&VERSION_1[..], &VERSION_2[..], &VERSION_3[..]].concat();
    let rows = dump_columns(&path, &columns);
    let results = |store: &Store| {
        for (start, currency, expected) in [
            (
                "2025-02-03",
                Currency::Eur,
                "6467.107058551239247082871987 740.05260558353350736967574469 13.06272602830895775201706339",
            ),
            (
                "2025-07-01",
                Currency::Usd,
                "7593.03039744501 1354.09433286501 20.346771407920137343379622458",
            ),
        ] {
            assert_eq!(figures(store, start, "2025-12-31", currency), expected);
        }
    };
    results(&Store::open(&path, clock()).unwrap());
    assert_eq!(dump_columns(&path, &columns), rows);

    let old = Backup::read(&content[..], folder.path()).unwrap();
    let restored = folder.path().join("restored.db");
    results(&Store::restore(&restored, &old, clock()).unwrap());
    assert_eq!(dump_columns(&restored, &columns), rows);
}

/// Columns that version 4 added.
const VERSION_4: [(&str, &str); 5] = [
    ("income", "*"),
    ("cash_entry", "*"),
    ("reported_dividend", "*"),
    ("dividend_answer", "*"),
    ("market_link", "asset_id, with_dividends"),
];

/// A file with income, cash and answers to reported dividends.
#[test]
fn a_file_of_the_fourth_schema_keeps_its_rows_and_results() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("portfolio.db");
    let written = Connection::open(&path).unwrap();
    for sql in [
        "PRAGMA foreign_keys = OFF",
        include_str!("../src/schema.sql"),
        include_str!("../src/schema_2.sql"),
        include_str!("../src/schema_3.sql"),
        include_str!("../src/schema_4.sql"),
        include_str!("files/written-by-schema-4.sql"),
        "PRAGMA user_version = 4",
    ] {
        written.execute_batch(sql).unwrap();
    }
    drop(written);
    let content = fs::read(&path).unwrap();
    let columns = [
        &VERSION_1[..],
        &VERSION_2[..],
        &VERSION_3[..],
        &VERSION_4[..],
    ]
    .concat();
    let rows = dump_columns(&path, &columns);
    let results = |store: &Store| {
        for (start, currency, expected) in [
            (
                "2025-02-03",
                Currency::Eur,
                "6467.107058551239247082871987 747.06783260457448189902236706 13.186552345398931977961594824 785.05865347479051496536959862 7252.1657120260297620482415856",
            ),
            (
                "2025-07-01",
                Currency::Usd,
                "7593.03039744501 1357.80420786501 20.402516400528774703417233984 921.7373650447515436208404457 8514.767762489761543620840446",
            ),
        ] {
            let end = "2025-12-31";
            let worth = store.net_worth(Scope::Portfolio, date(end), currency);
            let worth = worth.unwrap().unwrap();
            assert_eq!(worth.holdings + worth.cash, worth.total);
            let (cash, total) = (worth.cash.normalize(), worth.total.normalize());
            let found = format!("{} {cash} {total}", figures(store, start, end, currency));
            assert_eq!(found, expected);
        }
        assert_eq!(store.proposed_dividends().unwrap().len(), 2);
    };
    results(&Store::open(&path, clock()).unwrap());
    assert_eq!(dump_columns(&path, &columns), rows);

    let old = Backup::read(&content[..], folder.path()).unwrap();
    let restored = folder.path().join("restored.db");
    results(&Store::restore(&restored, &old, clock()).unwrap());
    assert_eq!(dump_columns(&restored, &columns), rows);
}

/// Tables that version 5 added.
const VERSION_5: [(&str, &str); 2] = [("manual_item", "*"), ("manual_value", "*")];

/// The results of a file with the rows of the versions 4 and 5.
#[cfg(test)]
fn require_results_of_version_5(store: &Store) {
    for (currency, expected) in [
        (
            Currency::Eur,
            "6467.107058551239247082871987 749.06783260457448189902236706 13.221854500758574182003715471 215000 -127757.43122391619112511711098 94494.73448810983863693113061",
        ),
        (
            Currency::Usd,
            "7593.03039744501 1496.69585174381 24.587053214388410149158617097 252431.5 -150000 110946.26776248976154362084045",
        ),
    ] {
        let end = "2025-12-31";
        let worth = store.net_worth(Scope::Portfolio, date(end), currency);
        let worth = worth.unwrap().unwrap();
        let parts = [worth.manual_assets, worth.debts, worth.total];
        let [assets, debts, total] = parts.map(|part| part.normalize());
        let figures = figures(store, "2025-02-03", end, currency);
        assert_eq!(format!("{figures} {assets} {debts} {total}"), expected);
    }
}

/// A file with things without a market price, a debt, and marks that a merge left.
#[test]
fn a_file_of_the_fifth_schema_keeps_its_rows_and_results() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("portfolio.db");
    let written = Connection::open(&path).unwrap();
    for sql in [
        "PRAGMA foreign_keys = OFF",
        include_str!("../src/schema.sql"),
        include_str!("../src/schema_2.sql"),
        include_str!("../src/schema_3.sql"),
        include_str!("../src/schema_4.sql"),
        include_str!("../src/schema_5.sql"),
        include_str!("files/written-by-schema-4.sql"),
        include_str!("files/written-by-schema-5.sql"),
        "PRAGMA user_version = 5",
    ] {
        written.execute_batch(sql).unwrap();
    }
    drop(written);
    let content = fs::read(&path).unwrap();
    let columns = [
        &VERSION_1[..],
        &VERSION_2[..],
        &VERSION_3[..],
        &VERSION_4[..],
        &VERSION_5[..],
    ]
    .concat();
    let rows = dump_columns(&path, &columns);
    require_results_of_version_5(&Store::open(&path, clock()).unwrap());
    assert_eq!(dump_columns(&path, &columns), rows);

    let old = Backup::read(&content[..], folder.path()).unwrap();
    let restored = folder.path().join("restored.db");
    require_results_of_version_5(&Store::restore(&restored, &old, clock()).unwrap());
    assert_eq!(dump_columns(&restored, &columns), rows);
}

/// Tables that version 6 added, except what only one device knows.
const VERSION_6: [(&str, &str); 2] = [("alert", "*"), ("watched_asset", "*")];

/// The last version without units sold short: nothing changes for such a file but its number.
#[test]
fn a_file_of_the_sixth_schema_keeps_its_rows_and_results() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("portfolio.db");
    let written = Connection::open(&path).unwrap();
    for sql in [
        "PRAGMA foreign_keys = OFF",
        include_str!("../src/schema.sql"),
        include_str!("../src/schema_2.sql"),
        include_str!("../src/schema_3.sql"),
        include_str!("../src/schema_4.sql"),
        include_str!("../src/schema_5.sql"),
        include_str!("../src/schema_6.sql"),
        include_str!("files/written-by-schema-4.sql"),
        include_str!("files/written-by-schema-5.sql"),
        include_str!("files/written-by-schema-6.sql"),
        "PRAGMA user_version = 6",
    ] {
        written.execute_batch(sql).unwrap();
    }
    drop(written);
    let content = fs::read(&path).unwrap();
    let columns = [
        &VERSION_1[..],
        &VERSION_2[..],
        &VERSION_3[..],
        &VERSION_4[..],
        &VERSION_5[..],
        &VERSION_6[..],
    ]
    .concat();
    let rows = dump_columns(&path, &columns);
    let store = Store::open(&path, clock()).unwrap();
    require_results_of_version_5(&store);
    assert_eq!(store.alerts().unwrap().len(), 3);
    drop(store);
    assert_eq!(dump_columns(&path, &columns), rows);

    let old = Backup::read(&content[..], folder.path()).unwrap();
    let restored = folder.path().join("restored.db");
    require_results_of_version_5(&Store::restore(&restored, &old, clock()).unwrap());
    assert_eq!(dump_columns(&restored, &columns), rows);
}

/// Market value, net gain and return of the portfolio, with every digit.
fn figures(store: &Store, start: &str, end: &str, currency: Currency) -> String {
    let period = Period::new(date(start), date(end)).unwrap();
    let result = store
        .performance(Scope::Portfolio, period, currency)
        .unwrap();
    let percent = result.return_percent.unwrap().normalize();
    let (value, gain) = (result.market_value.normalize(), result.net_gain.normalize());
    format!("{value} {gain} {percent}")
}

#[test]
fn a_round_trip_keeps_every_row() {
    let fixture = Fixture::new();
    let copy = fixture.back_up();
    let rows = dump(&fixture.path("portfolio.db"));
    assert_eq!(
        dump_columns(&copy, &VERSION_1)
            .iter()
            .filter(|row| !row.ends_with("\"Null\"]"))
            .count(),
        3
    );
    assert_eq!(dump(&copy), rows);
    assert_eq!(mode(&copy), 0o600);

    let backup = fixture.read(File::open(&copy).unwrap()).unwrap();
    let summary = Summary {
        accounts: 1,
        assets: 1,
        transactions: 2,
        incomes: 2,
        cash_entries: 2,
        manual_items: 1,
        alerts: 3,
        watched: 1,
        last_change: fixture.store.summary().unwrap().last_change,
    };
    assert!(summary.last_change.is_some());
    assert_eq!(backup.summary(), summary);
    assert_eq!(fixture.store.summary().unwrap(), summary);

    let other = tempfile::tempdir().unwrap();
    let path = other.path().join("portfolio.db");
    let mut store = Store::open(&path, clock()).unwrap();
    store.add_account(&account("Replaced")).unwrap();
    drop(store);
    let store = Store::restore(&path, &backup, clock()).unwrap();
    assert_eq!(dump(&path), rows);
    assert_eq!(store.accounts().unwrap().len(), 1);
}

#[test]
fn a_backup_during_use_is_consistent() {
    let mut fixture = Fixture::new();
    let path = fixture.path("portfolio.db");
    let (broker, share) = {
        let store = &fixture.store;
        (
            store.accounts().unwrap()[0].clone(),
            store.assets().unwrap()[0].clone(),
        )
    };
    // Another process in the middle of a change.
    let mut other = Connection::open(&path).unwrap();
    let change = other.transaction().unwrap();
    change
        .execute("UPDATE account SET name = 'Unfinished'", [])
        .unwrap();
    let backup = fixture
        .read(File::open(fixture.back_up()).unwrap())
        .unwrap();
    assert_eq!(backup.summary().transactions, 2);
    change.rollback().unwrap();

    // Changes while copies are made.
    std::thread::scope(|scope| {
        let (path, folder) = (&path, fixture.folder.path());
        let copies = scope.spawn(move || {
            let store = Store::open(path, clock()).unwrap();
            for index in 0..10 {
                let copy = folder.join(format!("{index}"));
                store.back_up(&copy).unwrap();
                Backup::read(File::open(&copy).unwrap(), folder).unwrap();
            }
        });
        for _ in 0..50 {
            let transaction = buy(&broker, &share, "2024-03-01", "1", "1");
            fixture.store.add_transaction(&transaction).unwrap();
        }
        copies.join().unwrap();
    });
}

#[test]
fn a_failed_backup_leaves_the_target_as_it_was() {
    let fixture = Fixture::new();
    let copy = fixture.path("copy.portfolio-backup");
    fs::write(&copy, "previous").unwrap();
    let damaged = fixture.path("portfolio.db");
    let mut content = fs::read(&damaged).unwrap();
    // All pages but the first: the copy does not read those of an index.
    content[4096..].fill(0xff);
    fs::write(&damaged, content).unwrap();
    let store = Store::open(&damaged, clock()).unwrap();
    store.back_up(&copy).unwrap_err();
    assert_eq!(fs::read(&copy).unwrap(), b"previous");
    fixture.assert_no_leftovers();
}

#[test]
fn a_restore_replaces_a_portfolio_open_elsewhere() {
    let fixture = Fixture::new();
    let backup = fixture
        .read(File::open(fixture.back_up()).unwrap())
        .unwrap();
    let path = fixture.path("portfolio.db");
    let mut other = Store::open(&path, clock()).unwrap();
    other.add_account(&account("Added")).unwrap();
    Store::restore(&path, &backup, clock()).unwrap();
    // Both use the same file: what the other one records from now on is not lost.
    assert_eq!(other.accounts().unwrap().len(), 1);
    other.add_account(&account("Later")).unwrap();
    assert_eq!(fixture.store.accounts().unwrap().len(), 2);
}

#[test]
fn a_schema_that_is_not_ours_is_refused() {
    let fixture = Fixture::new();
    for sql in [
        "CREATE TRIGGER t AFTER INSERT ON account BEGIN DELETE FROM asset; END",
        "CREATE VIEW v AS SELECT * FROM account",
        "CREATE TABLE extra (id TEXT)",
        "CREATE VIRTUAL TABLE search USING fts5(name)",
        "DROP INDEX transaction_by_asset",
        "ALTER TABLE account ADD COLUMN extra TEXT",
        "PRAGMA writable_schema = ON;
         UPDATE sqlite_schema SET sql = replace(sql, 'name TEXT NOT NULL', 'name TEXT')",
        "PRAGMA writable_schema = ON;
         UPDATE sqlite_schema SET sql = replace(sql, 'currency TEXT', 'currency TEXT CHECK (1)')",
        "PRAGMA user_version = 0",
        "PRAGMA user_version = 999; ALTER TABLE asset RENAME TO other",
    ] {
        let error = fixture.refused(sql);
        assert!(matches!(error, Error::NotAPortfolio), "{sql}: {error}");
    }
    let error = fixture.refused("PRAGMA user_version = 999");
    assert!(matches!(error, Error::NewerSchema { .. }), "{error}");
    let error = fixture.refused("PRAGMA user_version = -1");
    assert!(matches!(error, Error::Corrupt { .. }), "{error}");
}

/// Another version of SQLite may write the schema that a migration changes in another way.
#[test]
fn a_schema_written_differently_is_accepted() {
    let fixture = Fixture::new();
    let path = fixture.back_up();
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            r#"PRAGMA writable_schema = ON;
            UPDATE sqlite_schema SET sql = replace(sql, 'REFERENCES asset (id)', 'REFERENCES "asset"(id)');
            UPDATE sqlite_schema SET sql = replace(sql, 'name TEXT', '"name"  TEXT')"#,
        )
        .unwrap();
    drop(connection);
    let backup = fixture.read(File::open(path).unwrap()).unwrap();
    assert_eq!(backup.summary(), fixture.store.summary().unwrap());
}

#[test]
fn values_the_application_cannot_write_are_refused() {
    let fixture = Fixture::new();
    for sql in [
        "UPDATE account SET name = ' '",
        "UPDATE account SET currency = 'XXX'",
        "UPDATE asset SET kind = 'other kind'",
        "UPDATE \"transaction\" SET quantity = '-1'",
        "UPDATE \"transaction\" SET quantity = '1e5'",
        "UPDATE \"transaction\" SET date = '2024-1-2'",
        "UPDATE \"transaction\" SET fee = 'NaN' WHERE deleted_at IS NOT NULL",
        "UPDATE \"transaction\" SET time = '9:30'",
        "UPDATE \"transaction\" SET time = '09:30:00'",
        "UPDATE \"transaction\" SET price_currency = 'GBP'",
        "UPDATE \"transaction\" SET fee_currency = 'eur' WHERE deleted_at IS NOT NULL",
        "UPDATE income SET kind = 'gift'",
        "UPDATE income SET gross = '0', tax = '0'",
        "UPDATE income SET tax = '1.51'",
        "UPDATE income SET tax = '-0.1'",
        "UPDATE income SET currency = ''",
        // A dividend without an asset.
        "UPDATE income SET asset_id = NULL",
        "UPDATE cash_entry SET kind = 'gift'",
        "UPDATE cash_entry SET amount = '-20' WHERE kind = 'deposit'",
        "UPDATE cash_entry SET amount = '0' WHERE kind = 'withdrawal'",
        "UPDATE cash_entry SET amount = 'NaN' WHERE kind = 'balance'",
        "UPDATE cash_entry SET currency = 'GBP'",
        "UPDATE cash_entry SET date = '2024-1-3'",
        "UPDATE manual_item SET name = ''",
        "UPDATE manual_item SET kind = 'loans'",
        "UPDATE manual_item SET currency = 'GBP'",
        "UPDATE manual_value SET amount = '-1'",
        "UPDATE manual_value SET date = '2024-1-4' WHERE date = '2024-01-04'",
        // Its values are still there.
        "UPDATE manual_item SET deleted_at = updated_at",
        "UPDATE alert SET kind = 'rate'",
        "UPDATE alert SET side = ''",
        "UPDATE alert SET threshold = '0'",
        "UPDATE alert SET asset_id = NULL WHERE kind = 'gain'",
        "UPDATE alert SET asset_id = (SELECT id FROM asset) WHERE kind = 'value'",
        "UPDATE alert SET currency = NULL WHERE kind = 'value'",
        "UPDATE alert SET entered_on = NULL WHERE kind = 'price'",
        "UPDATE alert SET entered_on = '2024-1-1' WHERE kind = 'price'",
        "UPDATE alert SET paused = 2",
        "UPDATE watched_asset SET asset_id = 'x'",
        "UPDATE reported_dividend SET amount = '-1'",
        "UPDATE reported_dividend SET date = '' WHERE date = '2024-01-25'",
        "UPDATE dividend_answer SET income_id = 'x'",
        "UPDATE market_link SET with_dividends = 2",
        "UPDATE split SET denominator = 0",
        "UPDATE price SET price = ''",
        "UPDATE exchange_rate SET usd_per_eur = '0'",
        "UPDATE exchange_rate SET fetched = 2",
        "UPDATE market_link SET source = 'other'",
        "UPDATE market_link SET symbol = ''",
        "UPDATE market_link SET fetched_since = 'always'",
        "UPDATE reported_split SET ignored = -1",
        "UPDATE reported_split SET numerator = 0",
        "UPDATE exchange_rate SET updated_at = 'yesterday'",
        "UPDATE account SET updated_at = '2024-01-01T00:00:00Z'",
        "UPDATE price SET deleted_at = '' WHERE deleted_at IS NOT NULL",
        // In use, yet deleted.
        "UPDATE account SET deleted_at = updated_at",
        "UPDATE asset SET deleted_at = updated_at",
        "DELETE FROM dividend_answer; DELETE FROM income; DELETE FROM \"transaction\";
         DELETE FROM price; DELETE FROM split; DELETE FROM reported_split; UPDATE asset SET deleted_at = updated_at",
        "DELETE FROM cash_entry; DELETE FROM \"transaction\"; UPDATE account SET deleted_at = updated_at",
        "DELETE FROM \"transaction\"; DELETE FROM dividend_answer WHERE income_id IS NOT NULL;
         DELETE FROM income; DELETE FROM cash_entry; UPDATE account SET deleted_at = updated_at",
        "DELETE FROM \"transaction\"; DELETE FROM dividend_answer; DELETE FROM income;
         UPDATE account SET deleted_at = updated_at",
    ] {
        let error = fixture.refused(sql);
        assert!(matches!(error, Error::Corrupt { .. }), "{sql}: {error}");
    }
    for sql in [
        "DELETE FROM account",
        "UPDATE price SET asset_id = '00000000-0000-4000-8000-000000000000'
         WHERE deleted_at IS NULL",
    ] {
        let error = fixture.refused(sql);
        assert!(matches!(error, Error::Sqlite(_)), "{sql}: {error}");
    }
    // More units than can be counted would fail the whole overview.
    let error = fixture.refused(
        "INSERT INTO split
         SELECT asset_id, day, 4294967295, 1, '2024-01-01T00:00:00.000000Z', NULL
         FROM (SELECT DISTINCT asset_id FROM \"transaction\" WHERE deleted_at IS NULL),
              (SELECT '2024-01-21' AS day UNION SELECT '2024-01-22' UNION SELECT '2024-01-23'
               UNION SELECT '2024-01-24' UNION SELECT '2024-01-25')",
    );
    assert!(matches!(error, Error::Overflow), "{error}");
}

/// A merge can leave such a portfolio, and its backups must not be lost.
#[test]
fn a_backup_that_sells_more_than_it_holds_is_accepted() {
    let fixture = Fixture::new();
    let path = fixture.back_up();
    let connection = Connection::open(&path).unwrap();
    let sql = "UPDATE \"transaction\" SET quantity = '22' WHERE kind = 'sell'";
    connection.execute(sql, []).unwrap();
    drop(connection);
    let backup = fixture.read(File::open(&path).unwrap()).unwrap();
    let store = Store::restore(&fixture.path("portfolio.db"), &backup, clock()).unwrap();
    let period = Period::new(date("2024-01-01"), date("2024-03-01")).unwrap();
    let result = store.performance(Scope::Portfolio, period, Currency::Usd);
    assert!(matches!(result, Err(Error::Oversell { .. })));
}

#[test]
fn files_that_are_not_backups_are_refused() {
    let fixture = Fixture::new();
    let content = fs::read(fixture.back_up()).unwrap();
    for source in [&b""[..], b"SQLite", b"This is a letter, not a portfolio."] {
        let error = fixture.read(source).unwrap_err();
        assert!(matches!(error, Error::NotAPortfolio), "{error}");
    }
    for length in [17, 100, 4096, content.len() / 2, content.len() - 1] {
        let error = fixture.read(&content[..length]).unwrap_err();
        let refused = matches!(error, Error::Sqlite(_) | Error::Corrupt { .. });
        assert!(
            refused || matches!(error, Error::NotAPortfolio),
            "{length}: {error}"
        );
    }
    let error = fixture
        .read(Cursor::new(content).chain(repeat(0)))
        .unwrap_err();
    assert!(matches!(error, Error::TooLarge), "{error}");
    fixture.assert_no_leftovers();
}

/// Whatever is changed in a backup, it is refused or gives a portfolio that works.
#[test]
fn damaged_backups_never_give_a_broken_portfolio() {
    let fixture = Fixture::new();
    let content = fs::read(fixture.back_up()).unwrap();
    for position in (0..content.len()).step_by(997) {
        let mut damaged = content.clone();
        damaged[position] ^= 0x15;
        if let Ok(backup) = fixture.read(&damaged[..]) {
            let folder = tempfile::tempdir().unwrap();
            let path = folder.path().join("portfolio.db");
            let store = Store::restore(&path, &backup, clock()).unwrap();
            store.accounts().unwrap();
            store.assets().unwrap();
            store.transactions(Scope::Portfolio).unwrap();
        }
    }
}

#[test]
fn unreadable_files_are_kept_aside() {
    let fixture = Fixture::new();
    let backup = fixture
        .read(File::open(fixture.back_up()).unwrap())
        .unwrap();
    let newer = {
        let path = fixture.back_up();
        let connection = Connection::open(&path).unwrap();
        connection.pragma_update(None, "user_version", 999).unwrap();
        drop(connection);
        fs::read(path).unwrap()
    };
    // Opens, but its last page can't be read, so that no normal backup is possible.
    let mut damaged = fs::read(fixture.path("portfolio.db")).unwrap();
    let page = damaged.len() - 4096;
    damaged[page..].fill(0xff);

    // Its transactions had the currency of an asset that is gone, so it can't be upgraded.
    let orphans = {
        let path = fixture.path("old.db");
        write_schema_2(&path, "DELETE FROM asset");
        let content = fs::read(&path).unwrap();
        let error = Store::open(&path, clock()).unwrap_err();
        assert!(matches!(error, Error::Corrupt { .. }), "{error}");
        assert_eq!(fs::read(&path).unwrap(), content);
        content
    };

    for content in [&b"not a database"[..], &newer, &damaged, &orphans] {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("portfolio.db");
        // Twice at the same time of the clock: nothing is overwritten.
        for round in 1..=2 {
            fs::write(&path, content).unwrap();
            let clock: Clock = Box::new(|| Timestamp::UNIX_EPOCH);
            let store = Store::restore(&path, &backup, clock).unwrap();
            assert_eq!(store.summary().unwrap(), backup.summary());
            let kept: Vec<_> = fs::read_dir(folder.path().join("backups"))
                .unwrap()
                .map(|entry| entry.unwrap().path().join("portfolio.db"))
                .collect();
            assert_eq!(kept.len(), round);
            assert!(kept.iter().all(|file| fs::read(file).unwrap() == content));
            assert!(kept.iter().all(|file| mode(file) == 0o600));
        }
        assert_eq!(AutomaticBackups::of(&path).list().unwrap(), []);
    }
}

#[test]
fn nothing_is_restored_without_a_backup_of_the_portfolio() {
    let mut fixture = Fixture::new();
    let backup = fixture
        .read(File::open(fixture.back_up()).unwrap())
        .unwrap();
    fixture.store.add_account(&account("Added")).unwrap();
    fs::write(fixture.path("backups"), "in the way").unwrap();
    Store::restore(&fixture.path("portfolio.db"), &backup, clock()).unwrap_err();
    assert_eq!(fixture.store.accounts().unwrap().len(), 2);
}

/// Each synchronisation that changes something makes one.
#[test]
fn many_merges_leave_the_backups_made_for_another_reason() {
    let mut fixture = Fixture::new();
    let path = fixture.path("portfolio.db");
    let backups = fixture.path("backups");
    fs::create_dir(&backups).unwrap();
    for (second, reason) in [
        (1, "restore"),
        (2, "update"),
        (3, "update"),
        (4, "update"),
        (5, "restore"),
    ] {
        let name = format!(
            "automatic-1970-01-01T00-00-0{second}.000000Z-before-{reason}.portfolio-backup"
        );
        fs::write(backups.join(name), "SQLite").unwrap();
    }
    for number in 0..12 {
        let mut other = Store::open_in_memory(clock()).unwrap();
        other.add_account(&account(&format!("{number}"))).unwrap();
        let copy = fixture.path(&format!("copy {number}"));
        other.back_up(&copy).unwrap();
        let other = fixture.read(File::open(copy).unwrap()).unwrap();
        fixture.store.merge(&path, &other).unwrap();
    }
    let list = AutomaticBackups::of(&path).list().unwrap();
    let (merges, others) = list.split_at(6);
    assert!(merges.iter().all(|backup| backup.reason == Reason::Merge));
    let others: Vec<_> = others
        .iter()
        .map(|backup| (backup.time.as_second(), backup.reason))
        .collect();
    let (update, restore) = (Reason::Update, Reason::Restore);
    assert_eq!(
        others,
        [(5, restore), (4, update), (3, update), (1, restore)]
    );
}

#[test]
fn only_the_last_automatic_backups_are_kept() {
    let fixture = Fixture::new();
    let path = fixture.path("portfolio.db");
    let backup = fixture
        .read(File::open(fixture.back_up()).unwrap())
        .unwrap();
    let backups = fixture.path("backups");
    fs::create_dir(&backups).unwrap();
    fs::set_permissions(&backups, fs::Permissions::from_mode(0o755)).unwrap();
    let foreign = [
        "automatic-1970-01-01T00-00-00.000000Z-before-restore.portfolio-backup.old",
        "automatic-1970-01-01T00-00-00Z-before-restore.portfolio-backup",
        "automatic-1970-01-01T00-00-00.000000Z-by-hand.portfolio-backup",
        "portfolio-2024-01-01.portfolio-backup",
        "notes.txt",
    ];
    for name in foreign {
        fs::write(backups.join(name), "mine").unwrap();
    }
    // Left by a kill.
    let partials = ["", "-journal"].map(|end| backups.join(format!(".portfolio-a1.partial{end}")));
    for partial in &partials {
        fs::write(partial, "SQLite").unwrap();
    }
    let of_a_folder = "automatic-1970-01-01T00-00-00.000000Z-before-restore.portfolio-backup";
    fs::create_dir(backups.join(of_a_folder)).unwrap();

    let at = |second: i64| -> Clock { Box::new(move || Timestamp::from_second(second).unwrap()) };
    for second in 101..=112 {
        Store::restore(&path, &backup, at(second)).unwrap();
    }
    let automatic = AutomaticBackups::of(&path);
    let seconds = || -> Vec<i64> {
        let list = automatic.list().unwrap();
        list.iter().map(|backup| backup.time.as_second()).collect()
    };
    assert_eq!(seconds(), (103..=112).rev().collect::<Vec<_>>());

    // The clock went back: the ones just made stay, and the oldest ones go.
    for second in [50, 51] {
        Store::restore(&path, &backup, at(second)).unwrap();
    }
    let kept = [112, 112].into_iter().chain((105..=112).rev());
    assert_eq!(seconds(), kept.collect::<Vec<_>>());

    for name in foreign {
        assert_eq!(fs::read(backups.join(name)).unwrap(), b"mine");
        assert!(matches!(automatic.open(name), Err(Error::NotFound(_))));
    }
    assert!(backups.join(of_a_folder).is_dir());
    assert!(matches!(
        automatic.open("../portfolio.db"),
        Err(Error::NotFound(_))
    ));

    assert!(!partials.iter().any(|partial| partial.exists()));

    let newest = automatic.list().unwrap()[0];
    assert_eq!(newest.reason, Reason::Restore);
    let name = "automatic-1970-01-01T00-01-52.000002Z-before-restore.portfolio-backup";
    assert_eq!(newest.name(), name);
    assert_eq!((mode(&backups), mode(&backups.join(name))), (0o700, 0o600));
    fixture.read(automatic.open(name).unwrap()).unwrap();
}
