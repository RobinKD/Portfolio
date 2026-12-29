//! Files for a spreadsheet or another application.
#![cfg(test)]

mod common;
#[path = "common/cash.rs"]
mod entries;
#[path = "common/items.rs"]
mod items;
#[path = "common/received.rs"]
mod received;
#[path = "common/short.rs"]
mod short;

use common::{account, add_holding, asset, buy, clock, dec, price, rate, sell, split};
use entries::cash;
use items::{add_item, item};
use portfolio_core::{
    Error, Store,
    domain::{Amount, Currency, ItemKind, Name},
    exchange::{Format, ImportFile, Layout, Sheet},
};
use received::{dividend, interest};
use short::{buy_back, short_sell};

/// One event of each kind, with texts that a spreadsheet would run or cut.
fn portfolio() -> Store {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let mut broker = account("=Broker; \"A\"");
    broker.id = "00000000-0000-4000-8000-00000000000a".parse().unwrap();
    store.add_account(&broker).unwrap();
    let mut fund = asset("Fund, World", Currency::Usd);
    fund.id = "00000000-0000-4000-8000-00000000000b".parse().unwrap();
    fund.symbol = Some(Name::new("-FND").unwrap());
    store.add_asset(&fund).unwrap();

    let mut purchase = buy(&broker, &fund, "2024-01-02", "10.50", "1234.5678");
    purchase.id = "00000000-0000-4000-8000-000000000001".parse().unwrap();
    purchase.time = Some("09:05".parse().unwrap());
    purchase.fee = Amount::new(dec("1.5")).unwrap();
    purchase.fee_currency = Currency::Eur;
    purchase.note = Some("+1\nsecond line".to_owned());
    store.add_transaction(&purchase).unwrap();
    store.set_split(&split(&fund, "2024-01-03", 4, 1)).unwrap();
    let mut sale = sell(&broker, &fund, "2024-01-04", "42", "300");
    sale.id = "00000000-0000-4000-8000-000000000002".parse().unwrap();
    store.add_transaction(&sale).unwrap();
    let mut paid = dividend(&broker, &fund, "2024-01-05", "12", "1.8");
    paid.id = "00000000-0000-4000-8000-000000000003".parse().unwrap();
    store.add_income(&paid).unwrap();
    let mut paid = interest(&broker, "2024-01-06", "2", "0");
    paid.id = "00000000-0000-4000-8000-000000000004".parse().unwrap();
    store.add_income(&paid).unwrap();
    let mut balance = cash(&broker, "balance", "2024-01-07", "-12.5 EUR");
    balance.id = "00000000-0000-4000-8000-000000000005".parse().unwrap();
    store.add_cash(&[balance]).unwrap();
    let mut home = item("Home", ItemKind::RealEstate, Currency::Eur);
    home.id = "00000000-0000-4000-8000-00000000000c".parse().unwrap();
    home.note = Some("Blue".to_owned());
    add_item(&mut store, &home, &[("2024-01-01", "200000")]);
    store
}

/// The names and the form of the texts are documented: other files rely on them.
const FRENCH: &str = "\u{feff}date;time;type;account;asset;symbol;quantity;price;amount;currency;fee;fee_currency;tax;note;split_from;split_to;account_currency;asset_kind;asset_currency;id;account_id;asset_id
2024-01-01;;value;;Home;;;;200000;;;;;Blue;;;;real_estate;EUR;;;00000000-0000-4000-8000-00000000000c
2024-01-02;09:05;buy;\"'=Broker; \"\"A\"\"\";\"Fund, World\";'-FND;10,50;1234,5678;;USD;1,5;EUR;;\"'+1
second line\";;;EUR;etf;USD;00000000-0000-4000-8000-000000000001;00000000-0000-4000-8000-00000000000a;00000000-0000-4000-8000-00000000000b
2024-01-03;;split;;\"Fund, World\";'-FND;;;;;;;;;1;4;;etf;USD;;;00000000-0000-4000-8000-00000000000b
2024-01-04;;sell;\"'=Broker; \"\"A\"\"\";\"Fund, World\";'-FND;42;300;;USD;0;USD;;;;;EUR;etf;USD;00000000-0000-4000-8000-000000000002;00000000-0000-4000-8000-00000000000a;00000000-0000-4000-8000-00000000000b
2024-01-05;;dividend;\"'=Broker; \"\"A\"\"\";\"Fund, World\";'-FND;;;12;USD;;;1,8;;;;EUR;etf;USD;00000000-0000-4000-8000-000000000003;00000000-0000-4000-8000-00000000000a;00000000-0000-4000-8000-00000000000b
2024-01-06;;interest;\"'=Broker; \"\"A\"\"\";;;;;2;EUR;;;0;;;;EUR;;;00000000-0000-4000-8000-000000000004;00000000-0000-4000-8000-00000000000a;
2024-01-07;;balance;\"'=Broker; \"\"A\"\"\";;;;;-12,5;EUR;;;;;;;EUR;;;00000000-0000-4000-8000-000000000005;00000000-0000-4000-8000-00000000000a;
";

#[test]
fn writes_a_table_that_a_spreadsheet_reads_without_running_it() {
    let store = portfolio();
    let french = store.export(Format::CsvFrench).unwrap();
    assert_eq!(french.replace("\r\n", "\n"), FRENCH);
    let table = store.export(Format::Csv).unwrap();
    assert!(table.contains(",10.50,1234.5678,,USD,1.5,EUR,"), "{table}");
    assert!(table.contains(",-12.5,EUR,"), "{table}");

    // Read again, both are the same table, with the texts as they were entered.
    let read = |text: &str| Sheet::read(text.as_bytes(), Layout::default()).unwrap();
    let (french, table) = (read(&french), read(&table));
    assert_eq!((french.separator, table.separator), (';', ','));
    assert_eq!(french.header, table.header);
    assert_eq!(table.rows.len(), 7);
    assert_eq!(table.rows[1].cells[3], "=Broker; \"A\"");
    assert_eq!(table.rows[1].cells[5], "-FND");
    assert_eq!(table.rows[1].cells[13], "+1\nsecond line");
    for (french, table) in french.rows.iter().zip(&table.rows) {
        assert_eq!(french.cells[..6], table.cells[..6]);
    }
}

#[test]
fn writes_json_with_what_has_no_event() {
    let mut store = portfolio();
    store.add_account(&account("Empty")).unwrap();
    let text = store.export(Format::Json).unwrap();
    let file: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(file["format"], "portfolio-exchange");
    assert_eq!(file["version"], 1);
    let accounts = file["accounts"].as_array().unwrap();
    assert!(accounts.iter().any(|account| account["account"] == "Empty"));
    let purchase = serde_json::json!({
        "date": "2024-01-02", "time": "09:05", "type": "buy", "quantity": "10.50",
        "price": "1234.5678", "currency": "USD", "fee": "1.5", "fee_currency": "EUR",
        "note": "+1\nsecond line", "id": "00000000-0000-4000-8000-000000000001",
        "account_id": "00000000-0000-4000-8000-00000000000a",
        "asset_id": "00000000-0000-4000-8000-00000000000b",
    });
    assert_eq!(file["events"][1], purchase);
    let home = serde_json::json!({
        "asset": "Home", "asset_kind": "real_estate", "asset_currency": "EUR", "note": "Blue",
        "asset_id": "00000000-0000-4000-8000-00000000000c",
    });
    let assets = file["assets"].as_array().unwrap();
    assert!(assets.contains(&home), "{assets:?}");
}

#[test]
fn leaves_out_prices_and_rates() {
    let mut store = Store::open_in_memory(clock()).unwrap();
    let (_, share) = add_holding(&mut store, Currency::Usd);
    let before = store.export(Format::Json).unwrap();
    store.set_price(&price(&share, "2024-01-02", "10")).unwrap();
    store.set_exchange_rate(&rate("2024-01-02", "1.1")).unwrap();
    assert_eq!(store.export(Format::Json).unwrap(), before);
    assert_eq!(store.export(Format::Csv).unwrap().lines().count(), 1);
}

#[test]
fn only_a_file_with_short_sales_needs_a_newer_version() {
    let mut store = portfolio();
    let version = |store: &Store| {
        let text = store.export(Format::Json).unwrap();
        let file: serde_json::Value = serde_json::from_str(&text).unwrap();
        file["version"].clone()
    };
    assert_eq!(version(&store), 1);
    let (account, asset) = add_holding(&mut store, Currency::Eur);
    let sale = short_sell(&account, &asset, "2024-01-02", "1", "10");
    store.add_transaction(&sale).unwrap();
    let back = buy_back(&account, &asset, "2024-01-03", "1", "9");
    store.add_transaction(&back).unwrap();
    assert_eq!(version(&store), 2);
    let table = store.export(Format::Csv).unwrap();
    assert!(
        table.contains(",short_sell,") && table.contains(",buy_back,"),
        "{table}"
    );
}

#[test]
fn a_file_of_a_newer_version_or_of_another_kind_is_refused() {
    let read = |text: &str| ImportFile::read(text.as_bytes(), Layout::default()).unwrap_err();
    let newer = r#"{"format": "portfolio-exchange", "version": 4, "events": {}}"#;
    assert!(matches!(read(newer), Error::NewerExport));
    for other in [
        r#"{"format": "other", "version": 1}"#,
        r#"{"activities": []}"#,
        r#"{"format": "portfolio-exchange", "version": 1}"#,
        r#"{"format": "portfolio-exchange", "version": 1, "accounts": [], "assets": [], "events": [{"date": 5}]}"#,
        "{",
    ] {
        assert!(matches!(read(other), Error::NotATable), "{other}");
    }
}
