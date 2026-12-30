//! Storage: round trips, schema versions, tombstones, refused changes and corrupt values.

#[cfg(test)]
mod common;

use common::{account, add_holding, asset, buy, clock, date, dec, price, rate, sell, split};
use portfolio_core::{
    Error, Period, Scope, Store,
    domain::{AccountId, Amount, Currency, Minute, Name, Quantity, Rate},
};
use rusqlite::Connection;

#[test]
fn constructors_refuse_invalid_values() {
    assert!(matches!(Name::new("  "), Err(Error::EmptyName)));
    assert_eq!(Name::new(" ETF ").unwrap().as_str(), "ETF");
    assert!(matches!(
        Quantity::new(dec("0")),
        Err(Error::NotPositive(_))
    ));
    assert!(matches!(Rate::new(dec("0")), Err(Error::NotPositive(_))));
    assert!(matches!(Amount::new(dec("-0.01")), Err(Error::Negative(_))));
    assert!(Amount::new(dec("0")).is_ok());
}

#[test]
fn a_time_has_one_text() {
    for text in ["00:00", "09:05", "23:59"] {
        assert_eq!(text.parse::<Minute>().unwrap().to_string(), text);
    }
    for text in ["", "9:05", "24:00", "12:60", "12:30:00", " 12:30", "12:30Z"] {
        assert!(
            matches!(text.parse::<Minute>(), Err(Error::InvalidTime)),
            "{text}"
        );
    }
}

#[test]
fn entities_survive_reopening_the_file() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("portfolio.db");
    let (account, asset) = (account("Broker"), asset("World ETF", Currency::Usd));
    let mut purchase = buy(
        &account,
        &asset,
        "2024-01-02",
        "0.123456789012345678",
        "10.50",
    );
    purchase.note = Some("first".to_owned());
    purchase.time = Some("09:05".parse().unwrap());
    purchase.price_currency = Currency::Eur;
    let split = split(&asset, "2024-02-01", 3, 2);
    let price = price(&asset, "2024-01-02", "11");
    let rate = rate("2024-01-02", "1.0956");
    {
        let mut store = Store::open(&path, clock()).unwrap();
        store.add_account(&account).unwrap();
        store.add_asset(&asset).unwrap();
        store.add_transaction(&purchase).unwrap();
        store.set_split(&split).unwrap();
        store.set_price(&price).unwrap();
        store.set_exchange_rate(&rate).unwrap();
    }

    let store = Store::open(&path, clock()).unwrap();
    assert_eq!(store.account(account.id).unwrap(), account);
    assert_eq!(store.accounts().unwrap(), [account]);
    assert_eq!(store.asset(asset.id).unwrap(), asset);
    assert_eq!(store.assets().unwrap(), std::slice::from_ref(&asset));
    assert_eq!(store.transaction(purchase.id).unwrap(), purchase);
    assert_eq!(store.transactions(Scope::Portfolio).unwrap(), [purchase]);
    assert_eq!(store.splits(asset.id).unwrap(), [split]);
    assert_eq!(store.prices(asset.id).unwrap(), [price]);
    assert_eq!(store.exchange_rates().unwrap(), [rate]);
}

#[test]
fn updates_replace_values() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (mut account, mut asset) = add_holding(&mut store, Currency::Eur);
    let mut purchase = buy(&account, &asset, "2024-01-02", "1", "10");
    store.add_transaction(&purchase).unwrap();

    account.name = Name::new("Bank").unwrap();
    asset.symbol = None;
    purchase.quantity = Quantity::new(dec("2")).unwrap();
    store.update_account(&account).unwrap();
    store.update_asset(&asset).unwrap();
    store.update_transaction(&purchase).unwrap();

    assert_eq!(store.accounts().unwrap(), std::slice::from_ref(&account));
    assert_eq!(store.assets().unwrap(), std::slice::from_ref(&asset));
    assert_eq!(
        store.transactions(Scope::Account(account.id)).unwrap(),
        [purchase]
    );
    account.id = AccountId::random();
    assert!(matches!(
        store.update_account(&account),
        Err(Error::NotFound("account"))
    ));
}

#[test]
fn newer_schema_is_refused_and_left_unchanged() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("portfolio.db");
    drop(Store::open(&path, clock()).unwrap());
    let raw = Connection::open(&path).unwrap();
    raw.pragma_update(None, "user_version", 9).unwrap();
    let before = std::fs::read(&path).unwrap();

    let error = Store::open(&path, clock()).unwrap_err();
    assert!(matches!(
        error,
        Error::NewerSchema {
            found: 9,
            supported: 8
        }
    ));
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn deletion_leaves_a_stamped_tombstone() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("portfolio.db");
    let mut store = Store::open(&path, clock()).unwrap();
    let asset = asset("Share", Currency::Eur);
    store.add_asset(&asset).unwrap();
    let price = price(&asset, "2024-01-02", "11");
    store.set_price(&price).unwrap();
    store.delete_price(asset.id, price.date).unwrap();
    assert!(store.prices(asset.id).unwrap().is_empty());
    assert!(matches!(
        store.delete_price(asset.id, price.date),
        Err(Error::NotFound("price"))
    ));

    // The test clock starts at 00:00:01 and advances one second per change; the refused deletion
    // above is the fourth change.
    let raw = Connection::open(&path).unwrap();
    let stamps = |table: &str| -> (String, Option<String>) {
        let sql = format!("SELECT updated_at, deleted_at FROM {table}");
        raw.query_row(&sql, [], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
    };
    let third = "2024-01-01T00:00:03.000000Z".to_owned();
    assert_eq!(stamps("price"), (third.clone(), Some(third)));
    assert_eq!(
        stamps("asset"),
        ("2024-01-01T00:00:01.000000Z".to_owned(), None)
    );

    // Entering the price again revives its row; deleting the asset deletes the price with it.
    store.set_price(&price).unwrap();
    assert_eq!(store.prices(asset.id).unwrap(), [price]);
    store.delete_asset(asset.id).unwrap();
    assert!(matches!(
        store.asset(asset.id),
        Err(Error::NotFound("asset"))
    ));
    assert!(stamps("price").1.is_some());
    assert!(matches!(
        store.set_price(&price),
        Err(Error::NotFound("asset"))
    ));
}

#[test]
fn accounts_and_assets_in_use_cannot_be_deleted() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, asset) = (account("Broker"), asset("Share", Currency::Eur));
    let purchase = buy(&account, &asset, "2024-01-02", "1", "10");
    assert!(matches!(
        store.add_transaction(&purchase),
        Err(Error::NotFound("account"))
    ));
    store.add_account(&account).unwrap();
    store.add_asset(&asset).unwrap();
    store.add_transaction(&purchase).unwrap();
    assert!(matches!(
        store.delete_account(account.id),
        Err(Error::InUse("account"))
    ));
    assert!(matches!(
        store.delete_asset(asset.id),
        Err(Error::InUse("asset"))
    ));

    store.delete_transaction(purchase.id).unwrap();
    store.delete_account(account.id).unwrap();
    store.delete_asset(asset.id).unwrap();
    assert!(store.accounts().unwrap().is_empty());
}

#[test]
fn changes_that_oversell_are_refused() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (first, second) = (account("First"), account("Second"));
    let asset = asset("Share", Currency::Eur);
    store.add_account(&first).unwrap();
    store.add_account(&second).unwrap();
    store.add_asset(&asset).unwrap();
    let mut purchase = buy(&first, &asset, "2024-01-10", "10", "10");
    let sale = sell(&first, &asset, "2024-03-01", "20", "6");
    store.add_transaction(&purchase).unwrap();
    // 10 units become 20 before the sale of 20.
    store.set_split(&split(&asset, "2024-02-01", 2, 1)).unwrap();
    store.add_transaction(&sale).unwrap();

    let refused = |result: Result<(), Error>| {
        assert!(matches!(result, Err(Error::Oversell { .. })), "{result:?}");
    };
    // Units of another account do not cover a sale.
    refused(store.add_transaction(&sell(&second, &asset, "2024-03-01", "1", "6")));
    // A later purchase would not have covered an earlier sale either.
    refused(store.add_transaction(&sell(&first, &asset, "2024-01-09", "1", "10")));
    refused(store.delete_transaction(purchase.id));
    refused(store.delete_split(asset.id, date("2024-02-01")));
    refused(store.set_split(&split(&asset, "2024-02-01", 3, 2)));
    refused(store.update_split(date("2024-02-01"), &split(&asset, "2024-03-02", 2, 1)));
    let original = purchase.clone();
    purchase.quantity = Quantity::new(dec("9")).unwrap();
    refused(store.update_transaction(&purchase));
    purchase = original.clone();
    purchase.account = second.id;
    refused(store.update_transaction(&purchase));

    // Everything refused was rolled back.
    assert_eq!(
        store.transactions(Scope::Portfolio).unwrap(),
        [original, sale]
    );
    assert_eq!(
        store.splits(asset.id).unwrap(),
        [split(&asset, "2024-02-01", 2, 1)]
    );
    // A split on the day of the sale still applies before it.
    store
        .update_split(date("2024-02-01"), &split(&asset, "2024-03-01", 2, 1))
        .unwrap();
}

/// What cannot apply says so, before anything about the units held.
#[test]
fn changes_of_something_unknown_are_refused() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (known, share) = add_holding(&mut store, Currency::Eur);
    let (other, fund) = (account("Unknown"), asset("Unknown", Currency::Eur));
    let not_found = |result: Result<(), Error>, expected: &str| match result {
        Err(Error::NotFound(entity)) => assert_eq!(entity, expected),
        other => panic!("{other:?}"),
    };
    let sale = |account, asset| sell(account, asset, "2024-01-10", "1", "10");
    not_found(store.add_transaction(&sale(&other, &share)), "account");
    not_found(store.add_transaction(&sale(&known, &fund)), "asset");
    not_found(
        store.update_transaction(&sale(&other, &share)),
        "transaction",
    );
    not_found(
        store.delete_transaction(sale(&known, &share).id),
        "transaction",
    );
    not_found(store.set_split(&split(&fund, "2024-01-10", 2, 1)), "asset");
    let day = date("2024-01-10");
    let moved = split(&share, "2024-01-11", 2, 1);
    not_found(store.update_split(day, &moved), "split");
    not_found(store.delete_split(share.id, day), "split");

    let purchase = buy(&known, &share, "2024-01-10", "1", "10");
    store.add_transaction(&purchase).unwrap();
    let mut moved = purchase.clone();
    moved.account = other.id;
    not_found(store.update_transaction(&moved), "account");
    assert_eq!(store.transactions(Scope::Portfolio).unwrap(), [purchase]);
}

#[test]
fn same_day_sale_and_uneven_splits_are_exact() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (account, asset) = add_holding(&mut store, Currency::Eur);
    store
        .add_transaction(&buy(&account, &asset, "2024-01-02", "11", "10"))
        .unwrap();
    store
        .add_transaction(&sell(&account, &asset, "2024-01-02", "1", "10"))
        .unwrap();
    // 10 units become 10/3, then 10 again: all 10 can be sold.
    store.set_split(&split(&asset, "2024-02-01", 1, 3)).unwrap();
    store.set_split(&split(&asset, "2024-03-01", 3, 1)).unwrap();
    store
        .add_transaction(&sell(&account, &asset, "2024-04-01", "10", "10"))
        .unwrap();
}

#[test]
fn selling_the_reported_quantity_closes_the_position() {
    // After a 1:3 split, 2 units are 2/3, reported rounded up; 1 unit is 1/3, rounded down.
    for units in ["2", "1"] {
        let mut store = Store::open_in_memory(clock()).unwrap();
        let (account, asset) = add_holding(&mut store, Currency::Eur);
        store
            .add_transaction(&buy(&account, &asset, "2024-01-02", units, "10"))
            .unwrap();
        store.set_split(&split(&asset, "2024-02-01", 1, 3)).unwrap();
        store.set_price(&price(&asset, "2024-02-01", "30")).unwrap();
        let february = Period::new(date("2024-02-01"), date("2024-02-29")).unwrap();
        store.set_price(&price(&asset, "2024-01-02", "30")).unwrap();
        let held = |store: &Store| {
            let scope = Scope::Asset(asset.id);
            let performance = store.performance(scope, february, Currency::Eur);
            performance.unwrap().quantity.unwrap()
        };
        let reported = held(&store).to_string();
        store
            .add_transaction(&sell(&account, &asset, "2024-02-02", &reported, "30"))
            .unwrap();
        // Nothing is left: not even one unit in the last decimal can be sold.
        let rest = sell(
            &account,
            &asset,
            "2024-02-03",
            "0.0000000000000000000000000001",
            "30",
        );
        assert!(matches!(
            store.add_transaction(&rest),
            Err(Error::Oversell { .. })
        ));
        assert_eq!(held(&store), dec("0"));
    }
}

#[test]
fn moving_a_split_does_not_replace_another() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (_, asset) = add_holding(&mut store, Currency::Eur);
    let (first, second) = (
        split(&asset, "2024-02-01", 2, 1),
        split(&asset, "2024-03-01", 3, 1),
    );
    store.set_split(&first).unwrap();
    store.set_split(&second).unwrap();
    let moved = split(&asset, "2024-03-01", 2, 1);
    assert!(matches!(
        store.update_split(first.date, &moved),
        Err(Error::DateTaken(day)) if day == second.date
    ));
    assert_eq!(store.splits(asset.id).unwrap(), [first, second]);
    // Correcting the ratio on the same date stays possible.
    let corrected = split(&asset, "2024-02-01", 4, 1);
    store.update_split(first.date, &corrected).unwrap();
    assert_eq!(store.splits(asset.id).unwrap(), [corrected, second]);
}

#[test]
fn corrupt_values_give_errors() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("portfolio.db");
    let mut store = Store::open(&path, clock()).unwrap();
    let (account, asset) = add_holding(&mut store, Currency::Eur);
    store
        .add_transaction(&buy(&account, &asset, "2024-01-02", "1", "10"))
        .unwrap();
    store.set_split(&split(&asset, "2024-02-01", 2, 1)).unwrap();

    let raw = Connection::open(&path).unwrap();
    for (column, value) in [
        ("quantity", "-1"),
        ("quantity", "1e5"),
        ("unit_price", "ten"),
        ("date", "2024-02-30"),
        ("date", "2024-01-02T10:00"),
        ("kind", "gift"),
        ("price_currency", "GBP"),
        ("fee_currency", ""),
    ] {
        let old: String = raw
            .query_row(
                &format!("SELECT {column} FROM \"transaction\""),
                [],
                |row| row.get(0),
            )
            .unwrap();
        let sql = format!("UPDATE \"transaction\" SET {column} = ?1");
        raw.execute(&sql, [value]).unwrap();
        let result = store.transactions(Scope::Portfolio);
        assert!(
            matches!(result, Err(Error::Corrupt { table: "transaction", column: c }) if c == column),
            "{column} = {value}: {result:?}"
        );
        raw.execute(&sql, [old]).unwrap();
    }
    raw.execute("UPDATE split SET denominator = 0", []).unwrap();
    let result = store.splits(asset.id);
    assert!(matches!(
        result,
        Err(Error::Corrupt {
            table: "split",
            column: "denominator"
        })
    ));
}

/// These schemas are in existing files: a change needs a new version.
#[test]
fn released_schemas_never_change() {
    for (schema, expected) in [
        (
            include_str!("../src/schema.sql"),
            (1848, 15_192_262_152_044_602_280),
        ),
        (
            include_str!("../src/schema_2.sql"),
            (1053, 8_541_899_962_368_926_801),
        ),
        (
            include_str!("../src/schema_3.sql"),
            (1475, 5_193_557_810_099_026_730),
        ),
        (
            include_str!("../src/schema_4.sql"),
            (2164, 17_704_772_124_700_685_285),
        ),
        (
            include_str!("../src/schema_5.sql"),
            (729, 11_579_684_006_985_280_699),
        ),
        (
            include_str!("../src/schema_6.sql"),
            (1337, 3_337_819_055_482_570_059),
        ),
        (
            include_str!("../src/schema_7.sql"),
            (330, 4_655_495_367_788_735_971),
        ),
        (
            include_str!("../src/schema_8.sql"),
            (1603, 11_300_867_502_693_587_127),
        ),
    ] {
        let sum = schema.bytes().fold(0_u64, |sum, byte| {
            sum.wrapping_mul(31).wrapping_add(u64::from(byte))
        });
        assert_eq!((schema.len(), sum), expected);
    }
}
