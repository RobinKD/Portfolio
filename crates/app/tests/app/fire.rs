//! The FIRE simulator, as the interface uses it. Today is 2025-03-31.

use crate::common::App;
use serde_json::{Value, json};

fn entries() -> Value {
    json!({
        "start": "50000", "saving": "1000", "expenses": "24000",
        "withdrawalRate": "4", "annualReturn": "5", "inflation": "2",
    })
}

fn with(field: &str, value: Value) -> Value {
    let mut entries = entries();
    entries[field] = value;
    json!({ "entries": entries })
}

#[test]
fn simulates_three_returns() {
    let app = App::in_memory();
    let mut result = app.ok("simulate_fire", json!({ "entries": entries() }));
    let points = result["outlook"]["points"].take();
    let expected = json!({
        "monthly": "166.66666666666666666666666667",
        "target": "600000",
        "outlook": {
            "lower": { "annualReturn": "3", "months": 440, "date": "2061-11-30" },
            "entered": { "annualReturn": "5", "months": 324, "date": "2052-03-31" },
            "higher": { "annualReturn": "7", "months": 262, "date": "2047-01-31" },
            "points": null,
        },
    });
    assert_eq!(result, expected);

    // One a year, and the end of each course, after which it has no value.
    let points = points.as_array().unwrap();
    assert_eq!(points.len(), 37 + 2);
    let start = json!({
        "date": "2025-03-31", "lower": "50000", "entered": "50000", "higher": "50000",
    });
    assert_eq!(points[0], start);
    assert_eq!(points[1]["date"], "2026-03-31");
    let of = |date: &str| points.iter().find(|point| point["date"] == date).unwrap();
    let end = of("2052-03-31");
    assert!(end["entered"].as_str().unwrap().parse::<u32>().unwrap() >= 600_000);
    assert_eq!(
        (&end["higher"], end["lower"].is_string()),
        (&json!(null), true)
    );
    assert_eq!(points.last().unwrap()["date"], "2061-11-30");
}

#[test]
fn tells_what_the_entries_allow() {
    let app = App::in_memory();
    let ask = |arguments| app.ok("simulate_fire", arguments);
    let without = ask(with("expenses", json!(" ")));
    let nothing = json!(null);
    assert_eq!(
        (&without["target"], &without["outlook"]),
        (&nothing, &nothing)
    );
    assert!(without["monthly"].is_string());
    let without = ask(with("start", nothing.clone()));
    assert_eq!(
        (&without["monthly"], &without["outlook"]),
        (&nothing, &nothing)
    );
    assert_eq!(without["target"], "600000");
    assert_eq!(ask(with("saving", nothing.clone()))["outlook"], nothing);

    // Reached already: nothing to draw.
    let reached = ask(with("start", json!("600000")));
    let entered = json!({ "annualReturn": "5", "months": 0, "date": "2025-03-31" });
    assert_eq!(reached["outlook"]["entered"], entered);
    assert_eq!(reached["outlook"]["points"], json!([]));

    // 12 times as much takes log(12) / log(1.05 / 1.02) = 85.7 years. The lower return never does.
    let alone = ask(with("saving", json!("0")));
    let entered = json!({ "annualReturn": "5", "months": 1029, "date": "2110-12-31" });
    assert_eq!(alone["outlook"]["entered"], entered);
    let never = json!({ "annualReturn": "3", "months": null, "date": null });
    assert_eq!(alone["outlook"]["lower"], never);
    let points = alone["outlook"]["points"].as_array().unwrap();
    assert_eq!(points.last().unwrap()["date"], "2125-03-31");
    // Nothing is left after five years.
    let never = ask(with("saving", json!("-1000")));
    assert_eq!(never["outlook"]["entered"]["months"], nothing);
    let points = never["outlook"]["points"].as_array().unwrap();
    assert_eq!(points.last().unwrap()["entered"], nothing);

    // A course that takes much longer is cut, or it would flatten the others: 853 months for 287.
    let mut entries = entries();
    entries["saving"] = json!("0");
    entries["start"] = json!("300000");
    let long = ask(json!({ "entries": entries }));
    assert_eq!(long["outlook"]["entered"]["months"], 287);
    assert_eq!(long["outlook"]["lower"]["months"], 853);
    let points = long["outlook"]["points"].as_array().unwrap();
    assert_eq!(points.last().unwrap()["date"], "2073-01-31");

    // A short plan has a point each month.
    let short = ask(with("start", json!("597000")));
    let points = short["outlook"]["points"].as_array().unwrap();
    // Two months, and three with the lower return.
    assert_eq!(
        (&short["outlook"]["entered"]["months"], points.len()),
        (&json!(2), 4)
    );
}

#[test]
fn takes_twelve_times_the_monthly_expenses_without_yearly_ones() {
    let app = App::in_memory();
    let ask = |expenses: &str, monthly: &str| {
        let mut entries = entries();
        entries["expenses"] = json!(expenses);
        entries["monthlyExpenses"] = json!(monthly);
        app.call("simulate_fire", json!({ "entries": entries }))
    };
    let mut found = ask("", "2000").unwrap();
    assert_eq!(found["fromMonthly"], "24000");
    let typed = ask("24000", "1").unwrap();
    // What is typed wins, and gives the same result.
    found.as_object_mut().unwrap().remove("fromMonthly");
    assert_eq!(found, typed);
    // What the device remembers may be anything.
    for malformed in ["", "x", "-5", "0", "1,5"] {
        let found = ask("", malformed).unwrap();
        assert_eq!(
            (&found["target"], &found["fromMonthly"]),
            (&json!(null), &json!(null))
        );
    }
    let error = ask("x", "2000").unwrap_err();
    assert_eq!(error, json!({ "code": "invalid", "field": "expenses" }));
}

#[test]
fn monthly_expenses_never_hide_the_rest() {
    let app = App::in_memory();
    let mut entries = entries();
    entries["expenses"] = json!("");
    // Too much for a year, then for the target only.
    for monthly in [
        "79228162514264337593543950335",
        "6000000000000000000000000000",
    ] {
        entries["monthlyExpenses"] = json!(monthly);
        let found = app.ok("simulate_fire", json!({ "entries": entries }));
        assert_eq!(found["monthly"], "166.66666666666666666666666667");
        assert_eq!(
            (&found["target"], &found["fromMonthly"]),
            (&json!(null), &json!(null))
        );
    }
    // The first wrong entry is the same as ever: the rate comes before the expenses.
    entries["expenses"] = json!("x");
    entries["withdrawalRate"] = json!("x");
    let error = app.err("simulate_fire", json!({ "entries": entries }));
    assert_eq!(error["field"], "withdrawal_rate");
}

#[test]
fn names_the_entry_that_is_wrong() {
    let app = App::in_memory();
    for (field, value, code, name) in [
        ("start", "x", "invalid", "start"),
        ("saving", "x", "invalid", "saving"),
        ("expenses", "0", "not_positive", "expenses"),
        ("withdrawalRate", "0", "not_positive", "withdrawal_rate"),
        ("withdrawalRate", "101", "invalid", "withdrawal_rate"),
        ("annualReturn", "-51", "invalid", "annual_return"),
        ("inflation", "", "invalid", "inflation"),
    ] {
        let error = app.err("simulate_fire", with(field, json!(value)));
        assert_eq!(error, json!({ "code": code, "field": name }), "{value}");
    }
    let huge = with("expenses", json!("79228162514264337593543950335"));
    let error = app.err("simulate_fire", huge);
    assert_eq!(error, json!({ "code": "overflow" }));
}

#[test]
fn starts_with_the_net_worth_without_the_goods() {
    let app = App::with_holding();
    let start = |app: &App| app.call("fire_start", json!({ "currency": "EUR" }));
    let nothing = json!({
        "withoutGoods": "0", "withGoods": "0", "goods": "0", "debts": "0", "estimated": false,
        "uncertain": false, "old": [], "oldRates": [], "oldItems": [],
    });
    assert_eq!(start(&app).unwrap(), nothing);

    let id = |list: &str| app.ok(list, json!({}))[0]["id"].clone();
    let (account, asset) = (id("accounts"), id("assets"));
    let transaction = json!({
        "account": account, "asset": asset, "kind": "buy", "date": "2025-01-02",
        "quantity": "10", "unitPrice": "100", "priceCurrency": "EUR", "fee": "0",
        "feeCurrency": "EUR",
    });
    app.ok("save_transaction", json!({ "transaction": transaction }));
    // What is missing is named.
    let error = start(&app).unwrap_err();
    let missing = json!([{ "kind": "price", "asset": asset, "date": "2025-03-31" }]);
    assert_eq!(error, json!({ "code": "missing_data", "missing": missing }));

    let price = json!({ "asset": asset, "date": "2025-03-01", "price": "120.5" });
    app.ok("set_price", json!({ "price": price }));
    for (id, kind, amount) in [(1, "real_estate", "200000"), (2, "mortgage", "300")] {
        let id = format!("00000000-0000-4000-8000-00000000000{id}");
        let item = json!({ "id": id, "name": kind, "kind": kind, "currency": "EUR" });
        let value = json!({ "date": "2025-01-01", "amount": amount });
        app.ok("add_manual_item", json!({ "item": item, "value": value }));
    }
    let expected = json!({
        "withoutGoods": "905", "withGoods": "200905", "goods": "200000", "debts": "-300",
        "estimated": false, "uncertain": false,
        "old": [{ "asset": asset, "date": "2025-03-01" }], "oldRates": [], "oldItems": [],
    });
    assert_eq!(start(&app).unwrap(), expected);
    // The same as the net worth of the overview.
    let today = json!({ "kind": "custom", "start": "2025-03-31", "end": "2025-03-31" });
    let overview = app.ok("overview", json!({ "period": today, "currency": "EUR" }));
    assert_eq!(
        overview["netWorth"]["worth"]["total"],
        expected["withGoods"]
    );
}
