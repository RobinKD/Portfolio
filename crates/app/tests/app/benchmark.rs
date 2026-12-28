//! Comparison with an index: what it asks the sources for, and its command. Today is 2025-03-31.

use jiff::Timestamp;
use portfolio_core::domain::{Currency, Source};
use serde_json::{Value, json};

use crate::{
    common::{App, id_of},
    fake::Fake,
    update::{asset, chart, linked},
};

/// Closes of 2025-03-28 and today for everything.
fn source() -> Fake {
    Fake::new(|path| {
        let known = [("HELD", "EUR"), ("WORLD", "USD"), ("EURUSD%3DX", "USD")];
        let (symbol, currency) = known.into_iter().find(|(s, _)| path.contains(s)).unwrap();
        chart(&symbol.replace("%3D", "="), currency)
    })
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
