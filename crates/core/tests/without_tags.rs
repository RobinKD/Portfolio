//! What a portfolio without tags or notes has always given: the same rows, figures, exports and
//! merges, whatever version of the application wrote its file.
#![cfg(test)]

use std::{fs, path::Path};

use jiff::Timestamp;
use portfolio_core::{
    Backup, Clock, Effect, Kind, Period, Scope, Store, domain::Currency, exchange::Format,
};
use rusqlite::Connection;

const SCHEMAS: [&str; 7] = [
    include_str!("../src/schema.sql"),
    include_str!("../src/schema_2.sql"),
    include_str!("../src/schema_3.sql"),
    include_str!("../src/schema_4.sql"),
    include_str!("../src/schema_5.sql"),
    include_str!("../src/schema_6.sql"),
    include_str!("../src/schema_7.sql"),
];

/// Every table of version 7, whole.
const TABLES: [&str; 17] = [
    "account",
    "asset",
    "transaction",
    "split",
    "price",
    "exchange_rate",
    "market_link",
    "reported_split",
    "income",
    "cash_entry",
    "reported_dividend",
    "dividend_answer",
    "manual_item",
    "manual_value",
    "alert",
    "watched_asset",
    "alert_state",
];

fn clock() -> Clock {
    Box::new(|| Timestamp::from_second(1_767_225_600).unwrap())
}

/// Writes a file as version 7 did, with rows of all the versions since the fourth.
fn write_version_7(path: &Path, change: &str) {
    let db = Connection::open(path).unwrap();
    db.execute_batch("PRAGMA foreign_keys = OFF").unwrap();
    for sql in SCHEMAS.iter().copied().chain([
        include_str!("files/written-by-schema-4.sql"),
        include_str!("files/written-by-schema-5.sql"),
        include_str!("files/written-by-schema-6.sql"),
        include_str!("files/written-by-schema-7.sql"),
        change,
        "PRAGMA user_version = 7",
    ]) {
        db.execute_batch(sql).unwrap();
    }
}

fn rows(path: &Path) -> Vec<String> {
    let db = Connection::open(path).unwrap();
    let mut rows = Vec::new();
    for table in TABLES {
        let mut statement = db.prepare(&format!("SELECT * FROM \"{table}\"")).unwrap();
        let columns = statement.column_count();
        let mut found = statement.query([]).unwrap();
        while let Some(row) = found.next().unwrap() {
            let values = (0..columns).map(|index| format!("{:?}", row.get_ref(index).unwrap()));
            rows.push(format!("{table} {}", values.collect::<Vec<_>>().join(" ")));
        }
    }
    rows.sort();
    rows
}

/// Length and sum of a text: enough to tell that a byte of it changed.
fn sum(text: &str) -> (usize, u64) {
    let sum = text.bytes().fold(0_u64, |sum, byte| {
        sum.wrapping_mul(31).wrapping_add(u64::from(byte))
    });
    (text.len(), sum)
}

fn figures(store: &Store) -> String {
    let period = Period::new("2025-02-03".parse().unwrap(), "2025-12-31".parse().unwrap()).unwrap();
    let result = store.performance(Scope::Portfolio, period, Currency::Eur);
    let result = result.unwrap();
    let parts = [result.market_value, result.net_gain];
    let [value, gain] = parts.map(|part| part.normalize());
    format!("{value} {gain} {}", result.return_percent.unwrap())
}

#[test]
fn a_file_of_the_seventh_schema_keeps_its_rows_figures_and_exports() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("portfolio.db");
    write_version_7(&path, "");
    let content = fs::read(&path).unwrap();
    let before = rows(&path);
    let require = |store: &Store| {
        assert_eq!(
            figures(store),
            "6467.107058551239247082871987 791.8178326045744818990223671 13.883991556920676525214809239"
        );
        let sums = [Format::Csv, Format::CsvFrench, Format::Json]
            .map(|format| sum(&store.export(format).unwrap()));
        assert_eq!(
            sums,
            [
                (4056, 3_426_081_884_074_624_301),
                (4056, 7_263_322_578_739_200_478),
                (7868, 795_319_209_480_751_812)
            ]
        );
    };
    require(&Store::open(&path, clock()).unwrap());
    assert_eq!(rows(&path), before);

    let backup = Backup::read(&content[..], folder.path()).unwrap();
    let restored = folder.path().join("restored.db");
    require(&Store::restore(&restored, &backup, clock()).unwrap());
    assert_eq!(rows(&restored), before);
}

/// Another device renamed an account, deleted a transaction, and still has the asset deleted here.
const ELSEWHERE: &str = r#"
UPDATE account SET name = 'Renommé', updated_at = '2024-01-01T00:05:01.000000Z' WHERE currency = 'USD';
UPDATE "transaction" SET deleted_at = '2024-01-01T00:05:02.000000Z', updated_at = '2024-01-01T00:05:02.000000Z'
    WHERE id = 'a15cbe87-fec2-49fd-a175-d74de55a472b';
UPDATE asset SET deleted_at = NULL, updated_at = '2024-01-01T00:00:05.000000Z' WHERE deleted_at IS NOT NULL;
INSERT INTO "transaction" VALUES('c0a80101-0000-4000-8000-000000000021','ed3d2f96-1b34-42c0-b8e0-db888de7bba3',
    '233e12e2-0d02-4776-a5e2-0c4ba60e4096','buy','2025-07-04',NULL,'1','3','USD','0','USD',NULL,'2024-01-01T00:05:03.000000Z',NULL);
UPDATE watched_asset SET deleted_at = '2024-01-01T00:05:04.000000Z', updated_at = '2024-01-01T00:05:04.000000Z';
"#;

#[test]
fn a_merge_without_tags_gives_the_same_rows() {
    let folder = tempfile::tempdir().unwrap();
    let paths = ["here.db", "there.db"].map(|name| folder.path().join(name));
    write_version_7(&paths[0], "");
    write_version_7(&paths[1], ELSEWHERE);
    let backups = paths
        .each_ref()
        .map(|path| Backup::read(&fs::read(path).unwrap()[..], folder.path()).unwrap());
    let mut merged = Vec::new();
    for (path, other) in paths.iter().zip(backups.iter().rev()) {
        let mut store = Store::open(path, clock()).unwrap();
        let merge = store.merge(path, other).unwrap();
        assert!(merge.lookalikes.is_empty() && merge.problems.is_empty());
        merged.push((rows(path), merge.counts, merge.changes.len()));
    }
    let [(here, counts, changes), (there, ..)] = &merged[..] else {
        panic!("two merges expected");
    };
    assert_eq!(here, there);
    assert_eq!(sum(&here.join("\n")), (34_484, 15_745_066_179_867_241_641));
    let counts: Vec<_> = counts.iter().map(|(key, count)| (*key, *count)).collect();
    let expected = [
        ((Kind::Account, Effect::Replaced), 1),
        ((Kind::Asset, Effect::BroughtBack), 1),
        ((Kind::Transaction, Effect::Added), 1),
        ((Kind::Transaction, Effect::Deleted), 1),
        ((Kind::Watched, Effect::Deleted), 1),
    ];
    assert_eq!(counts, expected);
    assert_eq!(*changes, 3);
}
