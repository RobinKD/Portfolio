//! The command of the best and worst assets. Today is 2025-03-31.

use portfolio_core::domain::AccountId;
use rust_decimal::Decimal;
use serde_json::{Value, json};

use crate::common::{App, id_of};

fn ranking(app: &App, kind: &str, currency: &str, account: Option<&str>) -> Value {
    let period = json!({ "kind": kind });
    let request = json!({ "period": period, "currency": currency, "account": account });
    app.ok("ranking", request)
}

fn cents(text: &Value) -> Decimal {
    let number: Decimal = text.as_str().unwrap().parse().unwrap();
    number.round_dp(2)
}

#[test]
fn adds_up_to_the_overview_of_the_demo() {
    let app = App::demo();
    for kind in ["month", "year_to_date", "year", "five_years", "all"] {
        for currency in ["EUR", "USD"] {
            let request = json!({ "period": { "kind": kind }, "currency": currency });
            let overview = app.ok("overview", request);
            let mut scopes = vec![(None, &overview["portfolio"])];
            for account in overview["accounts"].as_array().unwrap() {
                scopes.push((account["account"].as_str(), &account["outcome"]));
            }
            for (account, outcome) in scopes {
                let found = ranking(&app, kind, currency, account);
                let net_gain = &outcome["performance"]["netGain"];
                assert_eq!(cents(&found["netGain"]), cents(net_gain));
                let sum = cents(&found["assetsGain"]) + cents(&found["interest"]);
                let rounding = (sum - cents(net_gain)).abs();
                assert!(rounding <= Decimal::new(1, 2), "{found}");
                assert_eq!(found["leftOut"], json!([]));
                assert_eq!(found["start"], overview["start"]);
                assert_eq!(found["end"], "2025-03-31");
            }
        }
    }

    let found = ranking(&app, "all", "EUR", None);
    assert_eq!(found["count"], 4);
    let gain = &found["byGain"];
    let ranked = |end: &str| gain[end].as_array().unwrap().clone();
    let all = [ranked("best"), ranked("worst")].concat();
    assert_eq!(all.len(), 4);
    let short = all.iter().filter(|ranked| ranked["short"] == true);
    assert_eq!(short.count(), 1);
    assert_eq!(gain["others"], json!([]));
}

#[test]
fn names_what_has_no_result() {
    let app = App::with_holding();
    let account = app.ok("accounts", json!({}))[0].clone();
    let asset = app.ok("assets", json!({}))[0].clone();
    let transaction = json!({ "transaction": {
        "account": id_of(&account),
        "asset": id_of(&asset),
        "kind": "buy",
        "date": "2025-03-10",
        "quantity": "1",
        "unitPrice": "10",
        "priceCurrency": "EUR",
        "fee": "0",
        "feeCurrency": "EUR",
        "note": null,
    }});
    app.ok("save_transaction", transaction);
    let found = ranking(&app, "all", "EUR", None);
    let none = json!({ "best": [], "worst": [], "others": [] });
    assert_eq!((&found["byGain"], &found["byReturn"]), (&none, &none));
    let missing = json!([{ "kind": "price", "asset": id_of(&asset), "date": "2025-03-31" }]);
    let error = json!({ "code": "missing_data", "missing": missing });
    let left_out = json!([{ "asset": id_of(&asset), "error": error }]);
    assert_eq!(found["leftOut"], left_out);
    assert_eq!(found["netGain"], Value::Null);
    assert_eq!(found["interest"], "0");

    // An account that is gone has nothing.
    let unknown = AccountId::random().to_string();
    let found = ranking(&app, "all", "EUR", Some(&unknown));
    assert_eq!(
        (&found["count"], &found["netGain"]),
        (&json!(0), &json!("0"))
    );
    let request = json!({ "period": { "kind": "all" }, "currency": "GBP", "account": null });
    let invalid = json!({ "code": "invalid", "field": "currency" });
    assert_eq!(app.err("ranking", request), invalid);
}
