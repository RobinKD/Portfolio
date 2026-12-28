//! The allocation command. Today is 2025-03-31.

use serde_json::{Value, json};

use crate::common::{App, id_of};

fn allocation(app: &App, base: &str, account: Option<&str>) -> Value {
    let request = json!({ "base": base, "account": account, "currency": "EUR" });
    app.ok("allocation", request)
}

#[test]
fn agrees_with_the_overview_of_the_demo() {
    let app = App::demo();
    let period = json!({ "kind": "all" });
    let overview = app.ok("overview", json!({ "period": period, "currency": "EUR" }));
    let cents = |text: &Value| -> rust_decimal::Decimal {
        let number: rust_decimal::Decimal = text.as_str().unwrap().parse().unwrap();
        number.round_dp(2)
    };
    let mut scopes = vec![(None, &overview["portfolio"], &overview["netWorth"])];
    for account in overview["accounts"].as_array().unwrap() {
        let id = account["account"].as_str();
        scopes.push((id, &account["outcome"], &account["netWorth"]));
    }
    assert_eq!(scopes.len(), 3);
    for (account, outcome, worth) in scopes {
        let value = &outcome["performance"]["marketValue"];
        let holdings = allocation(&app, "holdings", account);
        assert_eq!(cents(&holdings["overall"]), cents(value));
        let total = &worth["worth"]["total"];
        let total = if total.is_null() { value } else { total };
        let found = allocation(&app, "net_worth", account);
        assert_eq!(cents(&found["overall"]), cents(total));
        assert_eq!(found["leftOut"], json!([]));
    }

    let found = allocation(&app, "net_worth", None);
    assert_eq!(found["day"], "2025-03-31");
    assert_eq!(found["shorts"].as_array().unwrap().len(), 1);
    assert_eq!(found["debts"], "-145700");
    let first = &found["account"]["all"][0];
    assert_eq!(
        (&first["kind"], &first["id"]),
        (&json!("items"), &Value::Null)
    );
    assert_eq!(first["value"], "224000");
    assert_eq!(found["account"]["others"], Value::Null);
}

#[test]
fn names_what_it_leaves_out_and_sums_up_the_smallest() {
    let app = App::with_holding();
    let first = app.ok("assets", json!({}))[0].clone();
    let accounts = app.ok("accounts", json!({}));
    let account = id_of(&accounts[0]);
    for number in 0..13 {
        let mut asset = first.clone();
        if number > 0 {
            asset["id"] = json!(format!("00000000-0000-4000-8000-0000000000{number:02}"));
            asset["name"] = json!(format!("Asset {number}"));
            app.ok(
                "save_asset",
                json!({ "asset": asset, "isNew": true, "currencyConfirmed": false }),
            );
        }
        let transaction = json!({ "transaction": {
            "account": account,
            "asset": id_of(&asset),
            "kind": "buy",
            "date": "2025-03-01",
            "quantity": "1",
            "unitPrice": "10",
            "priceCurrency": asset["currency"],
            "fee": "0",
            "feeCurrency": asset["currency"],
            "note": null,
        }});
        app.ok("save_transaction", transaction);
        if number > 0 {
            let price = json!({ "asset": id_of(&asset), "date": "2025-03-02", "price": "20" });
            app.ok("set_price", json!({ "price": price }));
        }
    }

    let found = allocation(&app, "holdings", None);
    let left_out = json!([{
        "account": account,
        "asset": id_of(&first),
        "item": null,
        "error": {
            "code": "missing_data",
            "missing": [{ "kind": "price", "asset": id_of(&first), "date": "2025-03-31" }],
        },
    }]);
    assert_eq!(found["leftOut"], left_out);
    assert_eq!(found["total"], "240");
    assert_eq!(found["old"].as_array().unwrap().len(), 12);
    assert_eq!(found["asset"]["all"].as_array().unwrap().len(), 12);
    let others = &found["asset"]["others"];
    assert_eq!(others["value"], "40");
    assert_eq!(others["returnPercent"], "100");
    assert_eq!(others["accounts"], json!([account]));
    assert_eq!(others["assets"].as_array().unwrap().len(), 2);
}
