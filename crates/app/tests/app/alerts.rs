//! Alerts, as the interface uses them. Today is 2025-03-31.

use crate::common::{App, id_of};
use serde_json::{Value, json};

const TODAY: &str = "2025-03-31";
const ID: &str = "00000000-0000-4000-8000-000000000001";

fn rule(kind: &str, side: &str, asset: &Value, threshold: &str, currency: &Value) -> Value {
    json!({
        "kind": kind, "side": side, "asset": asset, "threshold": threshold, "currency": currency,
    })
}

fn alert(id: &str, rule: &Value) -> Value {
    let mut alert = rule.clone();
    alert["id"] = json!(id);
    alert["paused"] = json!(false);
    alert["note"] = json!(" Note ");
    alert
}

fn set_price(app: &App, asset: &Value, date: &str, price: &str) {
    let price = json!({ "asset": asset, "date": date, "price": price });
    app.ok("set_price", json!({ "price": price }));
}

fn alerts(app: &App, check: bool) -> Value {
    app.ok("alerts", json!({ "check": check }))
}

/// Ten units bought at 100 euros, which are worth 110 now.
fn holding() -> (App, Value) {
    let app = App::with_holding();
    let account = app.ok("accounts", json!({}))[0]["id"].clone();
    let asset = app.ok("assets", json!({}))[0]["id"].clone();
    let transaction = json!({
        "account": account, "asset": asset, "kind": "buy", "date": "2025-01-02", "time": null,
        "quantity": "10", "unitPrice": "100", "priceCurrency": "EUR",
        "fee": "0", "feeCurrency": "EUR", "note": null,
    });
    app.ok("save_transaction", json!({ "transaction": transaction }));
    set_price(&app, &asset, "2025-03-28", "100");
    set_price(&app, &asset, TODAY, "110");
    (app, asset)
}

#[test]
fn creates_checks_dismisses_edits_and_deletes_an_alert() {
    let (app, asset) = holding();
    let eur = json!("EUR");
    let mut saved = alert(ID, &rule("price", "above", &asset, "120.00", &eur));
    // Its answer can be lost, and it is then saved again.
    for _ in 0..2 {
        app.ok("save_alert", json!({ "alert": saved, "isNew": true }));
    }
    saved["threshold"] = json!("120");
    saved["note"] = json!("Note");
    let mut expected = json!([{
        "alert": saved, "adjusted": null, "now": { "reading": { "value": "110", "reached": false } },
        "reachedOn": null, "unseen": null,
    }]);
    assert_eq!(alerts(&app, true), expected);

    // Only a check makes it fire.
    set_price(&app, &asset, TODAY, "120.5");
    expected[0]["now"]["reading"] = json!({ "value": "120.5", "reached": true });
    assert_eq!(alerts(&app, false), expected);
    expected[0]["reachedOn"] = json!(TODAY);
    expected[0]["unseen"] = json!({ "on": TODAY, "value": "120.5" });
    assert_eq!(alerts(&app, true), expected);
    app.ok("dismiss_alert", json!({ "id": ID, "firedOn": TODAY }));
    expected[0]["unseen"] = Value::Null;
    assert_eq!(alerts(&app, true), expected);

    // A paused alert starts again.
    saved["paused"] = json!(true);
    app.ok("save_alert", json!({ "alert": saved, "isNew": false }));
    assert_eq!(alerts(&app, true)[0]["alert"], saved);
    assert_eq!(alerts(&app, true)[0]["reachedOn"], Value::Null);
    app.ok("delete_alert", json!({ "id": ID }));
    assert_eq!(alerts(&app, true), json!([]));
    let gone = json!({ "code": "not_found", "entity": "alert" });
    let again = json!({ "alert": saved, "isNew": false });
    assert_eq!(app.err("save_alert", again), gone);
}

#[test]
fn a_price_entered_before_the_one_of_a_split_is_adjusted_for_it() {
    let (app, asset) = holding();
    app.ok("delete_price", json!({ "asset": asset, "date": TODAY }));
    let saved = alert(ID, &rule("price", "below", &asset, "90", &json!("EUR")));
    app.ok("save_alert", json!({ "alert": saved, "isNew": true }));
    let split = json!({ "asset": asset, "date": TODAY, "numerator": "3", "denominator": "1" });
    app.ok("save_split", json!({ "split": split, "oldDate": null }));
    set_price(&app, &asset, TODAY, "40");
    let now = &alerts(&app, true)[0];
    assert_eq!(now["adjusted"], json!("30"));
    assert_eq!(now["now"]["reading"]["reached"], json!(false));
}

#[test]
fn reads_each_kind_before_it_is_saved() {
    let (app, asset) = holding();
    let (none, eur) = (Value::Null, json!("EUR"));
    for (rule, value, reached) in [
        (rule("price", "below", &asset, "110", &eur), "110", true),
        (rule("day_change", "above", &asset, "10", &none), "10", true),
        (rule("gain", "below", &asset, "100", &none), "10", false),
        (
            rule("value", "above", &none, "1100.01", &eur),
            "1100",
            false,
        ),
    ] {
        let read = app.ok("read_alert", json!({ "rule": rule }));
        let expected = json!({ "reading": { "value": value, "reached": reached } });
        assert_eq!(read, expected, "{rule}");
    }
    let dollars = rule("value", "above", &none, "1", &json!("USD"));
    let missing = json!({ "unchecked": { "reason": "no_rate", "asset": null, "date": null } });
    assert_eq!(app.ok("read_alert", json!({ "rule": dollars })), missing);
    app.ok("delete_price", json!({ "asset": asset, "date": TODAY }));
    app.ok(
        "delete_price",
        json!({ "asset": asset, "date": "2025-03-28" }),
    );
    set_price(&app, &asset, "2025-03-01", "100");
    let old = json!({ "reason": "old_price", "asset": asset, "date": "2025-03-01" });
    let price = rule("price", "above", &asset, "1", &eur);
    let read = app.ok("read_alert", json!({ "rule": price }));
    assert_eq!(read, json!({ "unchecked": old }));
}

#[test]
fn refuses_what_no_alert_can_ask_for() {
    let (app, asset) = holding();
    let (none, eur) = (Value::Null, json!("EUR"));
    let invalid = |field: &str| json!({ "code": "invalid", "field": field });
    let zero = |field: &str| json!({ "code": "not_positive", "field": field });
    for (rule, error) in [
        (rule("rate", "above", &asset, "1", &eur), invalid("kind")),
        (rule("price", "at", &asset, "1", &eur), invalid("condition")),
        (rule("price", "above", &none, "1", &eur), invalid("asset")),
        (rule("price", "above", &asset, "x", &eur), invalid("price")),
        (
            rule("price", "above", &asset, "1", &none),
            invalid("currency"),
        ),
        (rule("price", "above", &asset, "0", &eur), zero("price")),
        (rule("gain", "above", &asset, "0", &none), zero("percent")),
        (rule("value", "above", &none, "0", &eur), zero("value")),
        (
            rule("gain", "below", &asset, "100.1", &none),
            json!({ "code": "above_hundred" }),
        ),
    ] {
        let arguments = json!({ "alert": alert(ID, &rule), "isNew": true });
        assert_eq!(app.err("save_alert", arguments), error, "{rule}");
    }
    assert_eq!(alerts(&app, true), json!([]));
}

#[test]
fn the_demo_has_one_alert_of_each_kind() {
    let app = App::demo();
    let shown = alerts(&app, true);
    let assets = app.ok("assets", json!({}));
    assert!(
        assets
            .as_array()
            .unwrap()
            .iter()
            .any(|asset| { *id_of(asset) == *shown[0]["alert"]["asset"].as_str().unwrap() })
    );
    let mut kinds: Vec<_> = shown
        .as_array()
        .unwrap()
        .iter()
        .map(|status| {
            assert!(status["now"]["reading"]["value"].is_string(), "{status}");
            status["alert"]["kind"].as_str().unwrap().to_owned()
        })
        .collect();
    kinds.sort_unstable();
    assert_eq!(kinds, ["day_change", "gain", "price", "value"]);
}
