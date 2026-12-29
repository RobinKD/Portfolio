//! Updates of prices and exchange rates from a server on this computer. Today is 2025-03-31.

use std::{
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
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
    common::{App, Window, id_of, now},
    fake::{Answer, Fake, ok, status},
};

/// Closes of 2025-03-28 and today, at noon in UTC.
pub fn chart(symbol: &str, currency: &str) -> Answer {
    ok(format!(
        r#"{{"chart":{{"result":[{{"meta":{{"currency":"{currency}","symbol":"{symbol}",
        "exchangeTimezoneName":"UTC","dataGranularity":"1d"}},
        "timestamp":[1743163200,1743422400],
        "indicators":{{"quote":[{{"close":[1.25,1.5]}}]}}}}],"error":null}}}}"#
    ))
}

/// The application with these assets, linked to these symbols.
pub fn linked(assets: &[(Source, &str, Currency)], fake: &Fake) -> App {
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
    App::asking(client, Portfolio::new(Ok(store), now), None)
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
pub fn asset(app: &Window, name: &str) -> String {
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

/// No failure: the current price is saved. Once linked to another listing, nothing is said.
#[test]
fn a_listing_without_history_is_told_after_each_update() {
    let fake = Fake::new(|path| match path {
        _ if path.contains("/GOOD?") => chart("GOOD", "EUR"),
        _ => ok(
            r#"{"chart":{"result":[{"meta":{"currency":"EUR","symbol":"ONLY","firstTradeDate":null,
            "longName":"Gold 3x","exchangeTimezoneName":"UTC","dataGranularity":"1d",
            "regularMarketPrice":5,"regularMarketTime":1743422400},
            "indicators":{"quote":[{}]}}],"error":null}}"#,
        ),
    });
    let app = linked(&[(Source::Yahoo, "ONLY", Currency::Eur)], &fake);
    buy(&app, "ONLY");
    let id = asset(&app, "ONLY");
    let error = json!({ "code": "only_current_price", "name": "Gold 3x" });
    for _ in 0..2 {
        let told = json!([{ "asset": id, "error": error }]);
        assert_eq!(json!(update(&app)), told);
        assert_eq!(prices(&app, "ONLY"), ["2025-03-31 5"]);
    }
    let good = json!({ "source": "yahoo", "symbol": "GOOD" });
    app.ok("link_asset", json!({ "asset": id, "listing": good }));
    assert_eq!(json!(update(&app)), json!([]));
    assert_eq!(prices(&app, "ONLY"), FETCHED);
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

/// First day asked for by the last request, whose time is in seconds.
fn first_day(fake: &Fake) -> String {
    let requests = fake.requests();
    let (_, from) = requests.last().unwrap().split_once("period1=").unwrap();
    let digits = from.split(|c: char| !c.is_ascii_digit()).next().unwrap();
    let time = Timestamp::from_second(digits.parse().unwrap()).unwrap();
    time.to_string()[..10].to_owned()
}

#[test]
fn a_listing_is_followed_in_one_go_and_updated_with_the_others() {
    let fake = Fake::new(|path| {
        if path.contains("/BAD?") {
            return status(404);
        }
        let symbol = if path.contains("/OTHER?") {
            "OTHER"
        } else {
            "SHR"
        };
        chart(symbol, "USD")
    });
    let app = linked(&[(Source::Yahoo, "OTHER", Currency::Usd)], &fake);
    let watched = |app: &Window| app.ok("watched", json!({}));
    let new = |symbol: &str, currency: &str| {
        json!({
            "asset": { "id": AssetId::random().to_string(), "name": "Share", "symbol": "SHR",
                "kind": "stock", "currency": currency },
            "listing": { "source": "yahoo", "symbol": symbol },
        })
    };
    // Nothing is left of what cannot be followed.
    let refused = app.err("watch_listing", new("BAD", "USD"));
    assert_eq!(refused, json!({ "code": "listing_not_found" }));
    let refused = app.err("watch_listing", new("SHR", "EUR"));
    assert_eq!(refused["code"], "listing_currency");
    assert_eq!(watched(&app), json!([]));
    assert_eq!(app.ok("assets", json!({})).as_array().unwrap().len(), 1);

    let id = app.ok("watch_listing", new("SHR", "USD"));
    assert_eq!(id, asset(&app, "Share"));
    assert_eq!(app.ok("watch_listing", new("SHR", "USD")), id);
    let none = json!({ "reason": "no_price", "asset": id, "date": null });
    let expected = json!([{ "asset": id, "price": null, "dayChange": { "unchecked": none } }]);
    assert_eq!(watched(&app), expected);
    assert_eq!(app.ok("transactions", json!({})), json!([]));

    // One request for each asset, and none for a rate.
    let known = fake.requests().len();
    assert_eq!(update(&app), [] as [Value; 0]);
    let asked = fake.requests().split_off(known);
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert_eq!(prices(&app, "Share"), FETCHED);
    let shown = &watched(&app)[0];
    assert_eq!(shown["price"]["price"], "1.5");
    assert_eq!(shown["price"]["date"], "2025-03-31");
    assert_eq!(shown["dayChange"], json!({ "percent": "20" }));

    // An asset that was already there needs a year of prices, once.
    let other = asset(&app, "OTHER");
    let step = json!({ "step": { "kind": "prices", "asset": other }, "currency": "EUR" });
    let watch = |on: bool| json!({ "asset": other, "watched": on });
    app.ok("run_update_step", step.clone());
    let recent = first_day(&fake);
    app.ok("watch_asset", watch(true));
    app.ok("run_update_step", step.clone());
    let year = first_day(&fake);
    assert!(
        year.as_str() < "2024-04-01" && year.as_str() > "2024-03-01",
        "{year}"
    );
    app.ok("run_update_step", step);
    assert_eq!(first_day(&fake), recent);
    assert!(recent.as_str() > "2025-03-01", "{recent}");

    app.ok("watch_asset", watch(false));
    assert_eq!(watched(&app).as_array().unwrap().len(), 1);
    assert_eq!(prices(&app, "OTHER"), FETCHED);
}

#[test]
fn a_followed_coin_asks_for_its_year_once() {
    let fake = Fake::new(|path| {
        ok(if path.contains("/simple/price") {
            r#"{"one":{"eur":1.5,"last_updated_at":1743422400}}"#
        } else {
            r#"{"prices":[[1743206400000,1.25],[1743422400000,1.5]]}"#
        })
    });
    let app = linked(&[(Source::CoinGecko, "one", Currency::Eur)], &fake);
    let watch = json!({ "asset": asset(&app, "one"), "watched": true });
    app.ok("watch_asset", watch);
    assert_eq!(update(&app), [] as [Value; 0]);
    assert!(fake.requests()[0].contains("days=365"));
    assert_eq!(update(&app), [] as [Value; 0]);
    let requests = fake.requests();
    assert_eq!(requests.len(), 2, "{requests:?}");
    assert!(requests[1].contains("/simple/price"), "{requests:?}");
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
fn an_automatic_price_comes_back_when_the_source_answers_again() {
    let works = Arc::new(AtomicBool::new(true));
    let answers = works.clone();
    let fake = Fake::new(move |_| {
        if answers.load(Ordering::SeqCst) {
            chart("SHARE", "EUR")
        } else {
            status(503)
        }
    });
    let app = linked(&[(Source::Yahoo, "SHARE", Currency::Eur)], &fake);
    assert_eq!(update(&app), [] as [Value; 0]);
    let day = json!({ "asset": asset(&app, "SHARE"), "date": "2025-03-28" });
    let mut by_hand = day.clone();
    by_hand["price"] = json!("9");
    let deleted = || app.ok("deleted_prices", json!({ "asset": day["asset"] }));

    app.ok("set_price", json!({ "price": by_hand }));
    app.ok("restore_price", day.clone());
    works.store(false, Ordering::SeqCst);
    assert_eq!(update(&app).len(), 1);
    assert_eq!(prices(&app, "SHARE"), [FETCHED[1]]);
    works.store(true, Ordering::SeqCst);
    assert_eq!(update(&app), [] as [Value; 0]);
    assert_eq!(prices(&app, "SHARE"), FETCHED);

    app.ok("delete_price", day.clone());
    assert_eq!(deleted(), json!(["2025-03-28"]));
    assert_eq!(update(&app), [] as [Value; 0]);
    assert_eq!(prices(&app, "SHARE"), [FETCHED[1]]);
    app.ok("restore_price", day.clone());
    assert_eq!(deleted(), json!([]));
    assert_eq!(update(&app), [] as [Value; 0]);
    assert_eq!(prices(&app, "SHARE"), FETCHED);
    assert_eq!(app.err("restore_price", day.clone())["code"], "not_found");
}

#[test]
fn known_prices_stay_without_a_network_and_the_demo_asks_nothing() {
    let app = App::demo();
    let watched = app.ok("watched", json!({}));
    let watched = watched.as_array().unwrap();
    assert_eq!(watched.len(), 3);
    for asset in watched {
        assert_eq!(asset["price"]["date"], "2025-03-31");
        assert!(asset["dayChange"]["percent"].is_string(), "{asset}");
    }
    let demo = json!({ "code": "demo" });
    assert_eq!(app.err("update_steps", json!({ "currency": "EUR" })), demo);
    let step = json!({ "step": { "kind": "coins" }, "currency": "EUR" });
    assert_eq!(app.err("run_update_step", step), demo);
    let moment = json!({ "asset": "", "date": "2025-03-28", "at": null, "currency": "EUR" });
    assert_eq!(app.err("propose_price", moment), demo);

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
        "exchange": "Paris", "currency": "EUR", "onlyCurrent": false,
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
        "heldBefore": "1", "heldAfter": "10", "owedBefore": "0", "owedAfter": "0",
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

#[test]
fn a_reported_dividend_is_proposed_then_confirmed_or_ignored() {
    let fake = Fake::new(|path| {
        assert!(path.contains("events=div%2Csplit"), "{path}");
        ok(
            r#"{"chart":{"result":[{"meta":{"currency":"EUR","symbol":"SHR",
            "exchangeTimezoneName":"UTC","dataGranularity":"1d"},"timestamp":[1743163200],
            "events":{"dividends":{"x":{"date":1743336000,"amount":2.5},
            "y":{"date":1743422400,"amount":0.5}}},
            "indicators":{"quote":[{"close":[100]}]}}]}}"#,
        )
    });
    let app = linked(&[(Source::Yahoo, "SHR", Currency::Eur)], &fake);
    buy(&app, "SHR");
    assert_eq!(update(&app), [] as [Value; 0]);
    let overview = || {
        app.ok(
            "overview",
            json!({ "period": { "kind": "all" }, "currency": "EUR" }),
        )
    };
    let first = overview();
    let account = app.ok("accounts", json!({}))[0]["id"].clone();
    let incomes = [0, 1].map(|index| first["dividends"][index]["incomeId"].clone());
    let proposed = |income: &Value, day: &str, amount: &str| {
        json!({
            "incomeId": income, "account": account, "asset": asset(&app, "SHR"), "exDate": day,
            "quantity": "1", "adjusted": false, "amount": amount, "gross": amount, "currency": "EUR",
            "usualTax": null, "entered": null, "owed": false,
        })
    };
    let both = [
        proposed(&incomes[0], "2025-03-30", "2.5"),
        proposed(&incomes[1], "2025-03-31", "0.5"),
    ];
    assert_eq!(first["dividends"], json!(both));
    assert_eq!(first["portfolio"]["performance"]["income"], "0");

    let mut received = both[0].clone();
    received["date"] = json!("2025-03-31");
    received["tax"] = json!("0.75");
    received["note"] = json!(null);
    let mut wrong = received.clone();
    wrong["tax"] = json!("2.51");
    let error = app.err("confirm_dividends", json!({ "dividends": [wrong] }));
    assert_eq!(error, json!({ "code": "tax_above_gross" }));
    app.ok("confirm_dividends", json!({ "dividends": [received] }));
    let confirmed = overview();
    assert_eq!(confirmed["portfolio"]["performance"]["income"], "1.75");
    let mut left = both[1].clone();
    left["usualTax"] = json!("0.15");
    assert_eq!(confirmed["dividends"], json!([left]));
    let income = app.ok("incomes", json!({}))[0].clone();
    assert_eq!(income["date"], "2025-03-31");
    // The tags of the form go to it.
    assert_eq!(income["id"], incomes[0]);

    let gone = json!({ "code": "not_found", "entity": "reported_dividend" });
    received["tax"] = json!("0");
    let error = app.err("confirm_dividends", json!({ "dividends": [received] }));
    assert_eq!(error, gone);
    app.ok("ignore_dividends", json!({ "dividends": [left] }));
    assert_eq!(overview()["dividends"], json!([]));
}

#[test]
fn a_proposed_price_is_converted_and_stores_nothing() {
    let fake = Fake::new(|path| match path {
        _ if path.contains("EURUSD") => chart("EURUSD=X", "USD"),
        // The prices of the day do not exist.
        _ if path.contains("interval=1h") => status(422),
        _ => chart("SHARE", "USD"),
    });
    let assets = [
        (Source::Yahoo, "SHARE", Currency::Usd),
        (Source::Yahoo, "OTHER", Currency::Usd),
    ];
    let app = linked(&assets, &fake);
    app.ok("unlink_asset", json!({ "asset": asset(&app, "OTHER") }));
    let propose = |name: &str, date: &str, at: Value, currency: &str| {
        let asset = asset(&app, name);
        let moment = json!({ "asset": asset, "date": date, "at": at, "currency": currency });
        app.call("propose_price", moment)
    };
    let close = |price: &str, converted: Value| {
        json!({
            "price": price, "currency": if converted.is_null() { "USD" } else { "EUR" },
            "date": "2025-03-28", "time": null, "precision": "day", "beforeSplit": false,
            "converted": converted,
        })
    };
    let plain = propose("SHARE", "2025-03-30", json!("10:00"), "USD").unwrap();
    assert_eq!(plain, close("1.25", Value::Null));
    // A Sunday: the rate of the source is that of Friday.
    let converted = |rate: &str, date: &str| json!({ "price": "1.25", "currency": "USD", "usdPerEur": rate, "rateDate": date });
    let friday = propose("SHARE", "2025-03-30", Value::Null, "EUR").unwrap();
    assert_eq!(friday, close("1", converted("1.25", "2025-03-28")));
    assert_eq!(app.ok("exchange_rates", json!({})), json!([]));
    assert_eq!(prices(&app, "SHARE"), Vec::<String>::new());

    // The rate in the portfolio needs no request. 1.25 / 1.1 = 1.13636...
    let asked = fake.requests().len();
    let rate = json!({ "date": "2025-03-30", "usdPerEur": "1.1" });
    app.ok("set_exchange_rate", json!({ "rate": rate }));
    let stored = propose("SHARE", "2025-03-30", Value::Null, "EUR").unwrap();
    assert_eq!(stored, close("1.13636", converted("1.1", "2025-03-30")));
    assert_eq!(fake.requests().len(), asked + 1);

    for (name, date, at, expected) in [
        (
            "SHARE",
            "2025-03-31",
            json!("22:01"),
            json!({ "code": "in_future" }),
        ),
        (
            "SHARE",
            "2025-04-01",
            Value::Null,
            json!({ "code": "in_future" }),
        ),
        (
            "SHARE",
            "2025-03-31",
            json!("9"),
            json!({ "code": "invalid", "field": "time" }),
        ),
        (
            "OTHER",
            "2025-03-28",
            Value::Null,
            json!({ "code": "not_found", "entity": "link" }),
        ),
        (
            "SHARE",
            "2025-03-01",
            Value::Null,
            json!({ "code": "no_prices" }),
        ),
    ] {
        assert_eq!(
            propose(name, date, at, "USD").unwrap_err(),
            expected,
            "{date}"
        );
    }
}

/// On the last day of March, Paris is two hours ahead of UTC.
#[test]
fn a_proposed_price_has_the_time_of_the_user() {
    let answer = String::from_utf8(chart("SHARE", "EUR").body).unwrap();
    let fake = Fake::new(move |_| {
        ok(answer.replace(
            "\"dataGranularity\"",
            "\"regularMarketTime\":1743436500,\"regularMarketPrice\":1.5,\"dataGranularity\"",
        ))
    });
    let app = linked(&[(Source::Yahoo, "SHARE", Currency::Eur)], &fake);
    let asset = asset(&app, "SHARE");
    let moment = json!({ "asset": asset, "date": "2025-03-31", "at": null, "currency": "EUR" });
    let latest = app.ok("propose_price", moment);
    assert_eq!(latest["time"], "17:55");
    assert_eq!(latest["precision"], "latest");
    assert_eq!(latest["price"], "1.5");
}

#[test]
fn a_rate_of_the_portfolio_replaces_a_source_that_fails() {
    let fake = Fake::new(|path| {
        if path.contains("EURUSD") {
            status(503)
        } else {
            chart("SHARE", "USD")
        }
    });
    let app = linked(&[(Source::Yahoo, "SHARE", Currency::Usd)], &fake);
    let asset = asset(&app, "SHARE");
    let moment = json!({ "asset": asset, "date": "2025-03-30", "at": null, "currency": "EUR" });
    let missing = app.err("propose_price", moment.clone());
    assert_eq!(missing, json!({ "code": "source_unavailable" }));
    for (date, expected) in [
        ("2025-03-22", Err(missing.clone())),
        ("2025-03-23", Ok(json!("2025-03-23"))),
    ] {
        let rate = json!({ "date": date, "usdPerEur": "1.1" });
        app.ok("set_exchange_rate", json!({ "rate": rate }));
        let proposed = app.call("propose_price", moment.clone());
        assert_eq!(
            proposed.map(|p| p["converted"]["rateDate"].clone()),
            expected
        );
    }
}
