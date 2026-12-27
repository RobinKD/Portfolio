//! Updates of prices and exchange rates from a server on this computer. Today is 2025-03-31.

use std::{
    sync::{Arc, OnceLock},
    time::Duration,
};

use jiff::Timestamp;
use portfolio_app::Portfolio;
use portfolio_core::{
    Store,
    domain::{Asset, AssetId, AssetKind, Currency, Listing, Name, Source},
};
use portfolio_market::Client;
use serde_json::{Value, json};

use crate::{
    common::{App, Window, id_of, today},
    fake::{Answer, Fake, ok, status},
};

/// Closes of 2025-03-28 and today, at noon in UTC.
fn chart(symbol: &str, currency: &str) -> Answer {
    ok(format!(
        r#"{{"chart":{{"result":[{{"meta":{{"currency":"{currency}","symbol":"{symbol}",
        "exchangeTimezoneName":"UTC","dataGranularity":"1d"}},
        "timestamp":[1743163200,1743422400],
        "indicators":{{"quote":[{{"close":[1.25,1.5]}}]}}}}],"error":null}}}}"#
    ))
}

/// The application with these assets, linked to these symbols.
fn linked(assets: &[(Source, &str, Currency)], fake: &Fake) -> App {
    let mut store = Store::open_in_memory(Box::new(|| Timestamp::UNIX_EPOCH)).unwrap();
    for &(source, symbol, currency) in assets {
        let symbol = Name::new(symbol).unwrap();
        let asset = Asset {
            id: AssetId::random(),
            name: symbol.clone(),
            symbol: None,
            kind: AssetKind::Other,
            currency,
        };
        store.add_asset(&asset).unwrap();
        let listing = Listing { source, symbol };
        store.link_asset(asset.id, &listing).unwrap();
    }
    let client = Client::with_servers(&fake.address, &fake.address, Duration::from_secs(5));
    App::asking(client, Portfolio::new(Ok(store), today), None)
}

/// One unit on 2025-03-28.
fn buy(app: &Window, name: &str) {
    let account = json!({ "name": "Broker", "currency": "EUR" });
    app.ok("save_account", json!({ "account": account }));
    let purchase = json!({
        "account": id_of(&app.ok("accounts", json!({}))[0]), "asset": asset(app, name),
        "kind": "buy", "date": "2025-03-28", "quantity": "1", "unitPrice": "1", "fee": "0",
        "priceCurrency": "EUR", "feeCurrency": "EUR", "note": null,
    });
    app.ok("save_transaction", json!({ "transaction": purchase }));
}

/// Runs a whole update and returns what failed.
fn update(app: &Window) -> Vec<Value> {
    let steps = app.ok("update_steps", json!({ "currency": "EUR" }));
    let run = |step: &Value| {
        let failures = app.ok(
            "run_update_step",
            json!({ "step": step, "currency": "EUR" }),
        );
        failures.as_array().unwrap().clone()
    };
    steps.as_array().unwrap().iter().flat_map(run).collect()
}

/// Identifier of an asset by its name.
fn asset(app: &Window, name: &str) -> String {
    let assets = app.ok("assets", json!({}));
    let asset = assets
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == name);
    id_of(asset.unwrap()).to_owned()
}

const FETCHED: [&str; 2] = ["2025-03-28 1.25", "2025-03-31 1.5"];

fn prices(app: &Window, name: &str) -> Vec<String> {
    let prices = app.ok("prices", json!({ "asset": asset(app, name) }));
    let row = |price: &Value| format!("{} {}", price["date"], price["price"]).replace('"', "");
    let mut rows: Vec<_> = prices.as_array().unwrap().iter().map(row).collect();
    rows.sort();
    rows
}

#[test]
fn one_failing_asset_does_not_stop_the_others() {
    let fake = Fake::new(|path| match path {
        _ if path.contains("/BAD?") => status(404),
        _ if path.contains("/PENCE?") => chart("PENCE", "GBp"),
        _ if path.contains("/EURUSD%3DX?") => chart("EURUSD=X", "USD"),
        _ => chart("GOOD", "USD"),
    });
    let assets = [
        (Source::Yahoo, "BAD", Currency::Eur),
        (Source::Yahoo, "PENCE", Currency::Eur),
        (Source::Yahoo, "GOOD", Currency::Usd),
    ];
    let app = linked(&assets, &fake);
    buy(&app, "GOOD");
    let failures = update(&app);
    let failed = |name: &str| {
        let asset = asset(&app, name);
        failures.iter().find(|f| f["asset"] == *asset).unwrap()["error"].clone()
    };
    assert_eq!(failures.len(), 2);
    assert_eq!(failed("BAD"), json!({ "code": "listing_not_found" }));
    let pence = json!({ "code": "listing_currency", "currency": "GBp" });
    assert_eq!(failed("PENCE"), pence);
    assert_eq!(prices(&app, "GOOD"), FETCHED);
    assert_eq!(prices(&app, "PENCE"), [""; 0]);
    let rates = app.ok("exchange_rates", json!({}));
    assert_eq!(rates.as_array().unwrap().len(), 2);
}

#[test]
fn coins_share_a_request_for_their_current_prices() {
    let fake = Fake::new(|path| {
        ok(if path.contains("/simple/price") {
            r#"{"one":{"eur":1.5,"last_updated_at":1743422400},
                "two":{"eur":2.5,"last_updated_at":1743422400}}"#
        } else {
            r#"{"prices":[[1743206400000,1.25],[1743422400000,1.5]]}"#
        })
    });
    let coins = ["one", "two"].map(|id| (Source::CoinGecko, id, Currency::Eur));
    let app = linked(&coins, &fake);
    assert_eq!(update(&app), [] as [Value; 0]);
    assert_eq!(prices(&app, "one"), FETCHED);
    assert_eq!(fake.requests().len(), 2);
    // The rest is known: one request is enough.
    assert_eq!(update(&app), [] as [Value; 0]);
    assert_eq!(fake.requests().len(), 3);
    assert_eq!(prices(&app, "two")[1], "2025-03-31 2.5");
}

#[test]
fn the_portfolio_can_change_during_a_request() {
    let shared: Arc<OnceLock<Window>> = Arc::default();
    let user = shared.clone();
    let fake = Fake::new(move |path| {
        // The user acts while the application waits: the portfolio is not locked.
        let app = user.get().unwrap();
        if path.contains("/GONE?") {
            app.ok("delete_asset", json!({ "id": asset(app, "GONE") }));
            return chart("GONE", "EUR");
        }
        let price = json!({ "asset": asset(app, "KEPT"), "date": "2025-03-31", "price": "9" });
        app.ok("set_price", json!({ "price": price }));
        chart("KEPT", "EUR")
    });
    let assets = ["GONE", "KEPT"].map(|symbol| (Source::Yahoo, symbol, Currency::Eur));
    let app = linked(&assets, &fake);
    assert!(shared.set(app.window.clone()).is_ok());
    assert_eq!(update(&app), [] as [Value; 0]);
    assert_eq!(app.ok("assets", json!({})).as_array().unwrap().len(), 1);
    assert_eq!(prices(&app, "KEPT"), [FETCHED[0], "2025-03-31 9"]);
}

#[test]
fn known_prices_stay_without_a_network_and_the_demo_asks_nothing() {
    let app = App::demo();
    let demo = json!({ "code": "demo" });
    assert_eq!(app.err("update_steps", json!({ "currency": "EUR" })), demo);
    let step = json!({ "step": { "kind": "coins" }, "currency": "EUR" });
    assert_eq!(app.err("run_update_step", step), demo);

    let fake = Fake::new(|_| status(503));
    let app = linked(&[(Source::Yahoo, "SHARE", Currency::Eur)], &fake);
    let price = json!({ "asset": asset(&app, "SHARE"), "date": "2025-03-28", "price": "2" });
    app.ok("set_price", json!({ "price": price }));
    assert_eq!(
        update(&app)[0]["error"],
        json!({ "code": "source_unavailable" })
    );
    assert_eq!(prices(&app, "SHARE").len(), 1);
}

#[test]
fn a_listing_found_is_linked_and_its_split_applied() {
    let fake = Fake::new(|path| match path {
        _ if path.contains("/finance/search?") => ok(
            r#"{"quotes":[{"symbol":"SHR","quoteType":"EQUITY","longname":"Share","exchDisp":"Paris"}]}"#,
        ),
        _ if path.contains("/spark?") => ok(
            r#"{"spark":{"result":[{"symbol":"SHR","response":[{"meta":{"currency":"EUR"}}]}]}}"#,
        ),
        _ => ok(
            r#"{"chart":{"result":[{"meta":{"currency":"EUR","symbol":"SHR",
            "exchangeTimezoneName":"UTC","dataGranularity":"1d"},"timestamp":[1743422400],
            "events":{"splits":{"x":{"date":1743422400,"numerator":10,"denominator":1}}},
            "indicators":{"quote":[{"close":[1.5]}]}}]}}"#,
        ),
    });
    let dollars = (Source::Yahoo, "DOLLARS", Currency::Usd);
    let app = linked(&[(Source::Yahoo, "OLD", Currency::Eur), dollars], &fake);
    let id = asset(&app, "OLD");
    let search = json!({ "source": "yahoo", "text": " share " });
    let listing = json!({ "source": "yahoo", "symbol": "SHR" });
    let found = json!([{
        "listing": listing, "ticker": "SHR", "name": "Share", "kind": "stock",
        "exchange": "Paris", "currency": "EUR",
    }]);
    assert_eq!(app.ok("search_listings", search), found);
    let other = json!({ "asset": asset(&app, "DOLLARS"), "listing": listing });
    let refused = json!({ "code": "listing_currency", "currency": "EUR" });
    assert_eq!(app.err("link_asset", other.clone()), refused);
    app.ok("unlink_asset", other);
    app.ok("link_asset", json!({ "asset": id, "listing": listing }));
    let links = json!({ &id: listing });
    assert_eq!(app.ok("links", json!({})), links);
    buy(&app, "OLD");
    assert_eq!(update(&app), [] as [Value; 0]);
    let fetched = app.ok("prices", json!({ "asset": id }))[0]["fetched"].clone();
    assert_eq!(fetched, true);

    let all = json!({ "period": { "kind": "all" }, "currency": "EUR" });
    let overview = app.ok("overview", all.clone());
    let split = json!({
        "asset": id, "date": "2025-03-31", "numerator": "10", "denominator": "1",
        "heldBefore": "1", "heldAfter": "10",
    });
    assert_eq!(overview["splits"], json!([split]));
    let uncertain = || {
        let period = json!({ "kind": "all" });
        let results = json!({ "period": period, "currency": "EUR" });
        let prices = json!({ "period": period, "asset": id });
        (
            app.ok("evolution", results)["uncertain"].clone(),
            app.ok("price_evolution", prices)["prices"]["uncertain"].clone(),
        )
    };
    assert_eq!(uncertain(), (json!(true), json!(true)));
    let price = json!({ "date": "2025-03-31", "old": false });
    assert_eq!(overview["holdings"][0]["price"], price);
    let apply = json!({ "asset": id, "date": "2025-03-31", "apply": true });
    app.ok("answer_reported_split", apply);
    let overview = app.ok("overview", all);
    assert_eq!(overview["splits"], json!([]));
    assert_eq!(uncertain(), (json!(false), json!(false)));
    assert_eq!(overview["holdings"][0]["quantity"], "10");
    app.ok("unlink_asset", json!({ "asset": id }));
    assert_eq!(app.ok("links", json!({})), json!({}));
}
