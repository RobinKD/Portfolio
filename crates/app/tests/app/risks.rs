//! The commands of the risk analysis. Today is 2025-03-31.

use serde_json::{Value, json};

use crate::common::{App, id_of};

fn entries() -> Value {
    json!({ "limits": {}, "off": [], "excluded": [], "monthlyExpenses": null })
}

fn risks(app: &App, account: Option<&str>, entries: &Value) -> Value {
    let request = json!({ "account": account, "currency": "EUR", "entries": entries });
    app.ok("risks", request)
}

#[test]
fn agrees_with_the_allocation_of_the_demo() {
    let app = App::demo();
    let mut entries = entries();
    entries["monthlyExpenses"] = json!("2000");
    entries["off"] = json!(["crypto", "unknown"]);
    let found = risks(&app, None, &entries);
    let request = json!({ "base": "holdings", "account": null, "currency": "EUR" });
    let allocation = app.ok("allocation", request);
    let largest = &allocation["asset"]["all"][0];
    let finding = &found["findings"][0];
    let number =
        |text: &Value| -> rust_decimal::Decimal { text.as_str().unwrap().parse().unwrap() };
    let share = number(&largest["share"]).round_dp(2);
    assert_eq!(number(&finding["outcome"]["value"]), share);
    assert_eq!(finding["assets"][0], largest["id"]);

    let states: Vec<_> = found["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            let (check, state) = (&finding["check"], &finding["outcome"]["state"]);
            (check.as_str().unwrap(), state.as_str().unwrap())
        })
        .collect();
    let expected = [
        ("largest_asset", "measured"),
        ("largest_account", "measured"),
        ("other_currency", "measured"),
        ("crypto", "off"),
        ("fees", "measured"),
        ("reserve", "measured"),
        ("short_sales", "measured"),
    ];
    assert_eq!(states, expected);
    assert_eq!(found["problems"], json!([]));
    // 2,300 euros of cash.
    let reserve = json!({
        "check": "reserve", "limit": "3", "defaultLimit": "3", "minimum": true,
        "outcome": { "state": "measured", "value": "1.15", "side": "below", "respected": false },
        "assets": [], "accounts": found["findings"][5]["accounts"],
    });
    assert_eq!(found["findings"][5], reserve);
}

#[test]
fn an_empty_portfolio_is_never_fine() {
    let app = App::in_memory();
    let found = risks(&app, None, &entries());
    let reasons = found["findings"].as_array().unwrap().iter();
    let reasons: Vec<_> = reasons
        .map(|finding| finding["outcome"]["reason"].clone())
        .collect();
    let held = "nothing_held";
    let expected = [
        held,
        "nothing_owned",
        held,
        held,
        "nothing_invested",
        "no_balance",
        held,
    ];
    assert_eq!(reasons, expected);
}

#[test]
fn names_what_is_missing() {
    let app = App::with_holding();
    let account = app.ok("accounts", json!({}))[0].clone();
    let asset = app.ok("assets", json!({}))[0].clone();
    app.ok(
        "save_transaction",
        json!({ "transaction": {
            "account": id_of(&account), "asset": id_of(&asset), "kind": "buy", "date": "2025-01-02",
            "quantity": "10", "unitPrice": "100", "priceCurrency": "EUR", "fee": "0",
            "feeCurrency": "EUR",
        }}),
    );
    let found = risks(&app, Some(id_of(&account)), &entries());
    let missing = json!([{ "kind": "price", "asset": id_of(&asset), "date": "2025-03-31" }]);
    let error = json!({ "code": "missing_data", "missing": missing });
    // Once, whatever the number of checks that need it.
    assert_eq!(found["problems"], json!([error]));
    let first = &found["findings"][0];
    assert_eq!(first["outcome"]["reason"], "incomplete");
    assert_eq!(first["assets"], json!([id_of(&asset)]));
    let fees = &found["findings"][4]["outcome"];
    assert_eq!(
        (&fees["reason"], &fees["error"]),
        (&json!("failed"), &error)
    );
}

#[test]
fn a_malformed_entry_is_its_default_and_is_refused_when_typed() {
    let app = App::demo();
    for (field, limit) in [
        ("largest_asset", "x"),
        ("largest_asset", ""),
        ("largest_asset", "12,5"),
        ("crypto", "-1"),
        ("fees", "100.01"),
        ("reserve", "121"),
        ("short_sales", "1000.5"),
    ] {
        let mut entries = entries();
        entries["limits"][field] = json!(limit);
        let error = app.err("check_risk_entries", json!({ "entries": entries }));
        assert_eq!(
            error,
            json!({ "code": "invalid", "field": field }),
            "{limit}"
        );
        for finding in risks(&app, None, &entries)["findings"].as_array().unwrap() {
            assert_eq!(finding["limit"], finding["defaultLimit"]);
        }
    }
    for (amount, code) in [
        ("0", "not_positive"),
        ("-5", "not_positive"),
        ("x", "invalid"),
    ] {
        let mut entries = entries();
        entries["monthlyExpenses"] = json!(amount);
        entries["excluded"] = json!(["x"]);
        let error = app.err("check_risk_entries", json!({ "entries": entries }));
        assert_eq!(error, json!({ "code": code, "field": "monthly_expenses" }));
        let reserve = &risks(&app, None, &entries)["findings"][5];
        assert_eq!(reserve["outcome"]["reason"], "no_expenses");
    }
    let mut entries = entries();
    entries["limits"] = json!({ "largest_asset": "12.5", "unknown": "x", "reserve": "0" });
    entries["monthlyExpenses"] = json!(" ");
    app.ok("check_risk_entries", json!({ "entries": entries }));
    let found = risks(&app, None, &entries);
    let first = &found["findings"][0];
    assert_eq!(
        (&first["limit"], &first["defaultLimit"]),
        (&json!("12.5"), &json!("25"))
    );
}
