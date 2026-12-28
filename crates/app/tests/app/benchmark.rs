//! Comparison with an index: what it asks the sources for, and its command. Today is 2025-03-31.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use jiff::Timestamp;
use portfolio_core::domain::{Currency, Source};
use serde_json::{Value, json};

use crate::{
    common::{App, id_of},
    fake::{Answer, Fake, status},
    update::{asset, chart, linked},
};

/// Closes of 2025-03-28 and today for everything.
fn source() -> Fake {
    Fake::new(answer)
}

fn answer(path: &str) -> Answer {
    let known = [("HELD", "EUR"), ("WORLD", "USD"), ("EURUSD%3DX", "USD")];
    let (symbol, currency) = known.into_iter().find(|(s, _)| path.contains(s)).unwrap();
    chart(&symbol.replace("%3D", "="), currency)
}

/// An asset in euros bought on 2023-01-10, and one in dollars that is only followed.
fn portfolio(fake: &Fake) -> App {
    let assets = [
        (Source::Yahoo, "HELD", Currency::Eur),
        (Source::Yahoo, "WORLD", Currency::Usd),
    ];
    let app = linked(&assets, fake);
    let account = json!({ "name": "Broker", "currency": "EUR" });
    app.ok("save_account", json!({ "account": account }));
    let purchase = json!({
        "account": id_of(&app.ok("accounts", json!({}))[0]), "asset": asset(&app, "HELD"),
        "kind": "buy", "date": "2023-01-10", "quantity": "10", "unitPrice": "1", "fee": "0",
        "priceCurrency": "EUR", "feeCurrency": "EUR", "note": null,
    });
    app.ok("save_transaction", json!({ "transaction": purchase }));
    let watch = json!({ "asset": asset(&app, "WORLD"), "watched": true });
    app.ok("watch_asset", watch);
    app
}

/// Runs a whole update and returns what it asked for: each symbol with its first day, which the
/// client puts one day earlier because of the time zones.
fn asked(app: &App, fake: &Fake, more: &Value) -> Vec<String> {
    let known = fake.requests().len();
    let with = |mut arguments: Value| {
        arguments["currency"] = json!("EUR");
        for (name, value) in more.as_object().unwrap() {
            arguments[name] = value.clone();
        }
        arguments
    };
    let steps = app.ok("update_steps", with(json!({})));
    for step in steps.as_array().unwrap() {
        let failures = app.ok("run_update_step", with(json!({ "step": step })));
        assert_eq!(failures, json!([]));
    }
    let requests = fake.requests().split_off(known);
    let mut asked: Vec<_> = requests.iter().map(|request| about(request)).collect();
    asked.sort();
    asked
}

fn about(request: &str) -> String {
    let (_, rest) = request.split_once("/chart/").unwrap();
    let (symbol, _) = rest.split_once('?').unwrap();
    let (_, from) = rest.split_once("period1=").unwrap();
    let digits = from.split(|c: char| !c.is_ascii_digit()).next().unwrap();
    let time = Timestamp::from_second(digits.parse().unwrap()).unwrap();
    format!("{symbol} {}", &time.to_string()[..10])
}

/// What an update asked for before there was a comparison.
#[test]
fn without_an_index_the_requests_are_those_of_before() {
    let fake = source();
    let app = portfolio(&fake);
    let first = asked(&app, &fake, &json!({}));
    assert_eq!(first, ["HELD 2022-12-30", "WORLD 2024-03-20"]);
    let next = asked(&app, &fake, &json!({}));
    assert_eq!(next, ["HELD 2025-03-23", "WORLD 2025-03-23"]);
}

/// The longer history once, only for the index, and the exchange rates it needs. Without the choice,
/// everything is as before.
#[test]
fn an_index_asks_once_for_its_prices_since_the_first_purchase() {
    let fake = source();
    let app = portfolio(&fake);
    asked(&app, &fake, &json!({}));
    let index = json!({ "index": asset(&app, "WORLD") });
    let first = asked(&app, &fake, &index);
    let whole = [
        "EURUSD%3DX 2022-12-30",
        "HELD 2025-03-23",
        "WORLD 2022-12-30",
    ];
    assert_eq!(first, whole);
    let next = asked(&app, &fake, &index);
    assert_eq!(next[1..], ["HELD 2025-03-23", "WORLD 2025-03-23"]);
    let without = asked(&app, &fake, &json!({}));
    assert_eq!(without, ["HELD 2025-03-23", "WORLD 2025-03-23"]);
    // Neither once it is chosen again, nor if it is no longer followed.
    let watch = json!({ "asset": asset(&app, "WORLD"), "watched": false });
    app.ok("watch_asset", watch);
    assert_eq!(asked(&app, &fake, &index), next);
    // A deleted index asks for nothing.
    app.ok("delete_asset", json!({ "id": index["index"] }));
    assert_eq!(asked(&app, &fake, &index), ["HELD 2025-03-23"]);
}

/// The setting of the device can hold anything: the prices are still updated.
#[test]
fn an_unreadable_index_does_not_stop_an_update() {
    let fake = source();
    let app = portfolio(&fake);
    let first = asked(&app, &fake, &json!({ "index": "not an id" }));
    assert_eq!(first, ["HELD 2022-12-30", "WORLD 2024-03-20"]);
}

/// A failure is not taken for the long history, and leaves the prices known so far.
#[test]
fn an_index_that_failed_asks_again_for_its_whole_history() {
    let is_down = Arc::new(AtomicBool::new(false));
    let down = is_down.clone();
    let fake = Fake::new(move |path| {
        if path.contains("WORLD") && down.load(Ordering::SeqCst) {
            return status(404);
        }
        answer(path)
    });
    let app = portfolio(&fake);
    asked(&app, &fake, &json!({}));
    let world = asset(&app, "WORLD");
    let update = json!({
        "step": { "kind": "prices", "asset": world }, "currency": "EUR", "index": world,
    });
    is_down.store(true, Ordering::SeqCst);
    let known = fake.requests().len();
    let failures = app.ok("run_update_step", update.clone());
    assert_eq!(failures[0]["asset"], json!(world));
    is_down.store(false, Ordering::SeqCst);
    for _ in 0..2 {
        assert_eq!(app.ok("run_update_step", update.clone()), json!([]));
    }
    let requests = fake.requests().split_off(known);
    let requests: Vec<_> = requests.iter().map(|request| about(request)).collect();
    let whole = "WORLD 2022-12-30";
    assert_eq!(requests, [whole, whole, "WORLD 2025-03-23"]);
}

#[test]
fn a_comparison_has_both_sides_their_difference_and_what_to_know() {
    let app = App::in_memory();
    app.ok(
        "save_account",
        json!({ "account": { "name": "Broker", "currency": "EUR" } }),
    );
    for name in ["Share", "World"] {
        let new = json!({ "name": name, "symbol": null, "kind": "etf", "currency": "EUR" });
        app.ok(
            "save_asset",
            json!({ "asset": new, "currencyConfirmed": false }),
        );
    }
    let account = id_of(&app.ok("accounts", json!({}))[0]).to_owned();
    let [share, world] = ["Share", "World"].map(|name| asset(&app, name));
    let purchase = json!({
        "account": account, "asset": share, "kind": "buy", "date": "2025-03-03",
        "quantity": "10", "unitPrice": "100", "fee": "1",
        "priceCurrency": "EUR", "feeCurrency": "EUR", "note": null,
    });
    app.ok("save_transaction", json!({ "transaction": purchase }));
    let balance = json!({
        "id": share, "account": account, "kind": "balance", "date": "2025-03-04",
        "amount": "5", "currency": "EUR", "note": null,
    });
    app.ok("save_cash", json!({ "entries": [balance], "isNew": true }));
    let compare = |visible: Value| {
        let arguments = json!({
            "account": account, "index": world, "period": { "kind": "all" }, "currency": "EUR",
            "visible": visible,
        });
        app.call("comparison", arguments)
    };
    let missing = compare(Value::Null).unwrap_err();
    assert_eq!(missing["code"], "missing_data");
    for (asset, date, price) in [
        (&share, "2025-03-28", "110"),
        (&world, "2025-02-20", "50"),
        (&world, "2025-03-28", "52.5"),
    ] {
        let price = json!({ "asset": asset, "date": date, "price": price });
        app.ok("set_price", json!({ "price": price }));
    }
    let found = compare(Value::Null).unwrap();
    let side = |value: &str, gain: &str, percent: &str| json!({ "marketValue": value, "netGain": gain, "returnPercent": percent });
    let expected = json!({
        "portfolio": side("1100", "99", "9.9"),
        "twin": side("1050", "50", "5"),
        "difference": side("50", "49", "4.9"),
    });
    assert_eq!(found["figures"], expected);
    let points = found["points"].as_array().unwrap();
    assert_eq!((points.len(), &points[0]["value"]), (29, &Value::Null));
    let last = json!({ "date": "2025-03-31", "value": { "portfolio": "1100", "twin": "1050" } });
    assert_eq!(points[28], last);
    let left_out = json!({ "short": false, "cash": true, "items": false, "interest": false });
    assert_eq!(found["leftOut"], left_out);
    let old = json!({ "count": 1, "date": "2025-03-03", "price": "2025-02-20" });
    assert_eq!(found["oldTrades"], old);
    assert_eq!(found["failure"], Value::Null);
    let part = compare(json!({ "start": "2025-03-29", "end": "2025-03-30" })).unwrap();
    assert_eq!(part["points"].as_array().unwrap()[..], points[26..28]);
}

/// Its index has prices since before the first purchase. It is compared as well once it is no longer
/// followed. The property only counts out of the whole portfolio: it belongs to no account.
#[test]
fn the_demo_compares_every_period_with_its_index() {
    let app = App::demo();
    let index = asset(&app, "Imaginary World Index");
    let compare = |account: Value, kind: &str| {
        let arguments = json!({
            "account": account, "index": index, "period": { "kind": kind }, "currency": "USD",
        });
        app.ok("comparison", arguments)
    };
    let all = compare(Value::Null, "all");
    for kind in ["month", "year_to_date", "year", "five_years", "all"] {
        let found = compare(Value::Null, kind);
        assert!(found["figures"]["twin"].is_object(), "{found}");
        let to_know = ["failure", "late"].map(|name| &found[name]);
        assert_eq!(to_know, [&Value::Null; 2]);
        assert_eq!(found["leftOut"]["items"], true);
    }
    let accounts = app.ok("accounts", json!({}));
    let own = compare(json!(id_of(&accounts[0])), "all");
    assert_eq!(own["leftOut"]["items"], false);

    let watch = json!({ "asset": index, "watched": false });
    app.ok("watch_asset", watch);
    assert_eq!(compare(Value::Null, "all"), all);
}
