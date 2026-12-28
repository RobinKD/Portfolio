//! Things without a market price and debts, as the interface uses them. Today is 2025-03-31.

use crate::common::App;
use serde_json::{Value, json};

const HOME: &str = "00000000-0000-4000-8000-000000000001";
const LOAN: &str = "00000000-0000-4000-8000-000000000002";

fn item(id: &str, name: &str, kind: &str, currency: &str) -> Value {
    json!({ "id": id, "name": name, "kind": kind, "currency": currency, "note": " " })
}

fn add(app: &App, item: &Value, date: &str, amount: &str) -> Result<Value, Value> {
    let value = json!({ "date": date, "amount": amount });
    app.call("add_manual_item", json!({ "item": item, "value": value }))
}

fn set_value(app: &App, item: &str, date: &str, amount: &str) {
    let value = json!({ "date": date, "amount": amount });
    app.ok("set_manual_value", json!({ "item": item, "value": value }));
}

#[test]
fn creates_edits_and_deletes_an_item() {
    let app = App::in_memory();
    let mut home = item(HOME, " Home ", "real_estate", "EUR");
    // Its answer can be lost, and it is then saved again.
    for _ in 0..2 {
        add(&app, &home, "2024-03-30", "200000.50").unwrap();
    }
    for (date, amount) in [("2024-03-30", "1"), ("2024-03-29", "200000.50")] {
        let error = add(&app, &home, date, amount).unwrap_err();
        assert_eq!(error, json!({ "code": "id_taken" }));
    }
    let mut saved = json!({
        "id": HOME, "name": "Home", "kind": "real_estate", "debt": false, "currency": "EUR",
        "note": null,
        "current": { "date": "2024-03-30", "amount": "200000.5", "ended": false, "old": true },
    });
    assert_eq!(app.ok("manual_items", json!({})), json!([saved]));

    // One year ago to the day is not old, a value to come does not apply yet, and zero is the end.
    set_value(&app, HOME, "2024-03-31", "210000");
    set_value(&app, HOME, "2025-04-01", "1");
    let current = |app: &App| app.ok("manual_items", json!({}))[0]["current"].clone();
    let known = json!({ "date": "2024-03-31", "amount": "210000", "ended": false, "old": false });
    assert_eq!(current(&app), known);
    app.ok(
        "delete_manual_value",
        json!({ "item": HOME, "date": "2024-03-31" }),
    );
    set_value(&app, HOME, "2024-03-30", "0.00");
    let ended = json!({ "date": "2024-03-30", "amount": "0", "ended": true, "old": false });
    assert_eq!(current(&app), ended);
    let values = json!([
        { "date": "2024-03-30", "amount": "0" }, { "date": "2025-04-01", "amount": "1" },
    ]);
    assert_eq!(app.ok("manual_values", json!({ "item": HOME })), values);

    home["kind"] = json!("mortgage");
    home["currency"] = json!("USD");
    home["note"] = json!(" At the bank ");
    app.ok("update_manual_item", json!({ "item": home }));
    saved["kind"] = json!("mortgage");
    saved["debt"] = json!(true);
    saved["currency"] = json!("USD");
    saved["note"] = json!("At the bank");
    saved["current"] = ended;
    assert_eq!(app.ok("manual_items", json!({})), json!([saved]));

    app.ok("delete_manual_item", json!({ "id": HOME }));
    assert_eq!(app.ok("manual_items", json!({})), json!([]));
    assert_eq!(app.ok("manual_values", json!({ "item": HOME })), json!([]));
    let gone = json!({ "code": "not_found", "entity": "manual_item" });
    let value = json!({ "date": "2025-01-01", "amount": "1" });
    let arguments = json!({ "item": HOME, "value": value });
    assert_eq!(app.err("set_manual_value", arguments), gone);
    // A deleted item keeps its identifier.
    let error = add(&app, &home, "2024-03-30", "1").unwrap_err();
    assert_eq!(error, json!({ "code": "id_taken" }));
}

#[test]
fn refuses_an_impossible_item() {
    let app = App::in_memory();
    let invalid = |field: &str| json!({ "code": "invalid", "field": field });
    for (field, value, error) in [
        ("name", "  ", json!({ "code": "empty_name" })),
        ("kind", "house", invalid("kind")),
        ("currency", "GBP", invalid("currency")),
        ("id", "x", invalid("item")),
    ] {
        let mut home = item(HOME, "Home", "real_estate", "EUR");
        home[field] = json!(value);
        assert_eq!(add(&app, &home, "2024-03-30", "1").unwrap_err(), error);
    }
    let home = item(HOME, "Home", "real_estate", "EUR");
    let negative = json!({ "code": "negative", "field": "amount" });
    for (date, amount, error) in [
        ("2024-03-30", "-1", negative),
        ("2024-03-30", "", invalid("amount")),
        ("", "1", invalid("date")),
    ] {
        assert_eq!(add(&app, &home, date, amount).unwrap_err(), error);
    }
    assert_eq!(app.ok("manual_items", json!({})), json!([]));
}

#[test]
fn counts_in_the_net_worth_only() {
    let app = App::with_holding();
    let ids = ["accounts", "assets"].map(|list| app.ok(list, json!({}))[0]["id"].clone());
    app.ok(
        "save_transaction",
        json!({ "transaction": {
            "account": ids[0], "asset": ids[1], "kind": "buy", "date": "2025-03-10",
            "quantity": "10", "unitPrice": "20", "priceCurrency": "EUR", "fee": "1",
            "feeCurrency": "EUR", "note": null,
        } }),
    );
    let price = json!({ "asset": ids[1], "date": "2025-03-10", "price": "25" });
    app.ok("set_price", json!({ "price": price }));
    let all = json!({ "period": { "kind": "all" }, "currency": "EUR" });
    let before = app.ok("overview", all.clone());
    let evolution = app.ok("evolution", all.clone());

    let home = item(HOME, "Home", "real_estate", "EUR");
    add(&app, &home, "2024-01-15", "1000").unwrap();
    let loan = item(LOAN, "Loan", "loan", "EUR");
    add(&app, &loan, "2025-03-20", "300.5").unwrap();
    let mut after = app.ok("overview", all.clone());
    let worth = json!({ "worth": {
        "total": "949.5", "holdings": "250", "cash": "0", "estimated": false,
        "manualAssets": "1000", "debts": "-300.5", "shortExchange": "0", "oldRates": [],
    } });
    assert_eq!(after["netWorth"], worth);
    assert_eq!(
        after["oldItems"],
        json!([{ "item": HOME, "date": "2024-01-15" }])
    );
    // Everything else is as it was, the period too.
    after["netWorth"] = before["netWorth"].clone();
    after["oldItems"] = before["oldItems"].clone();
    assert_eq!(after, before);
    assert_eq!(app.ok("evolution", all.clone()), evolution);

    // The net worth goes back to the first value.
    let worths = app.ok("net_worth_evolution", all.clone());
    let points = worths["points"].as_array().unwrap();
    let ends = [&points[0], &points[points.len() - 1]];
    assert_eq!(
        ends.map(|point| point["date"].clone()),
        ["2024-01-15", "2025-03-31"]
    );
    assert_eq!(
        ends.map(|point| point["value"]["netWorth"].clone()),
        ["1000", "949.5"]
    );
    let mut of_account = all;
    of_account["account"] = ids[0].clone();
    let worths = app.ok("net_worth_evolution", of_account);
    assert_eq!(worths["points"][0]["date"], "2025-03-10");
}

#[test]
fn an_item_alone_has_a_net_worth_and_a_chart() {
    let app = App::in_memory();
    let car = item(HOME, "Car", "vehicle", "USD");
    add(&app, &car, "2025-03-28", "5000").unwrap();
    set_value(&app, HOME, "2025-03-30", "4800.25");
    let all = json!({ "period": { "kind": "all" }, "currency": "USD" });
    let overview = app.ok("overview", all);
    assert_eq!(overview["start"], "2025-03-28");
    assert_eq!(overview["netWorth"]["worth"]["total"], "4800.25");

    let values = |arguments: Value| {
        let evolution = app.ok("manual_evolution", arguments);
        let points = evolution["points"].as_array().unwrap().clone();
        points
            .into_iter()
            .map(|point| point["value"].clone())
            .collect::<Vec<_>>()
    };
    let of_item = |period: Value| json!({ "item": HOME, "period": period });
    let whole = values(of_item(json!({ "kind": "all" })));
    assert_eq!(whole, ["5000", "5000", "4800.25", "4800.25"]);
    let custom = json!({ "kind": "custom", "start": "2025-03-27", "end": "2025-03-30" });
    let mut part = of_item(custom);
    part["visible"] = json!({ "start": "2025-03-27", "end": "2025-03-28" });
    assert_eq!(values(part), [Value::Null, json!("5000")]);

    // Without a rate, it is named instead of counted as nothing.
    let euros = json!({ "period": { "kind": "all" }, "currency": "EUR" });
    let missing = json!([{ "kind": "exchange_rate", "date": "2025-03-31" }]);
    let worth = app.ok("overview", euros)["netWorth"].clone();
    assert_eq!(worth["error"]["missing"], missing);
}

/// A value typed with too many digits must stay easy to find and correct.
#[test]
fn an_item_that_is_too_large_concerns_only_the_total() {
    let app = App::with_holding();
    let ids = ["accounts", "assets"].map(|list| app.ok(list, json!({}))[0]["id"].clone());
    let balance = json!({
        "id": LOAN, "account": ids[0], "kind": "balance", "date": "2025-03-05", "amount": "40",
        "currency": "EUR", "note": null,
    });
    app.ok("save_cash", json!({ "entries": [balance], "isNew": true }));
    let all = json!({ "period": { "kind": "all" }, "currency": "EUR" });
    let mut before = app.ok("overview", all.clone());

    let huge = "79228162514264337593543950335";
    let other = "00000000-0000-4000-8000-000000000003";
    for (id, kind) in [(HOME, "savings"), (other, "real_estate")] {
        add(&app, &item(id, "Home", kind, "EUR"), "2025-03-10", huge).unwrap();
    }
    let after = app.ok("overview", all.clone());
    assert_eq!(
        after["netWorth"],
        json!({ "error": { "code": "overflow" } })
    );
    before["netWorth"] = after["netWorth"].clone();
    assert_eq!(after, before);
    let items = app.ok("manual_items", json!({}));
    assert_eq!(items[0]["current"]["amount"], huge);

    set_value(&app, HOME, "2025-03-10", "10");
    set_value(&app, other, "2025-03-10", "20");
    let after = app.ok("overview", all);
    assert_eq!(after["netWorth"]["worth"]["total"], "70");
}
