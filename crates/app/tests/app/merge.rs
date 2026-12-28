//! What a merge can leave.

use rusqlite::Connection;
use serde_json::{Value, json};
use tempfile::tempdir;

use crate::common::{App, id_of};

fn save(app: &App, kind: &str, id: &str, entity: Value) {
    let mut entity = entity;
    entity["id"] = json!(format!("00000000-0000-4000-8000-0000000000{id}"));
    app.ok(
        &format!("save_{kind}"),
        json!({ kind: entity, "isNew": true, "currencyConfirmed": false }),
    );
}

/// A merge never drops what breaks a rule. Every screen must still work, to correct it.
#[test]
fn every_screen_works_with_records_that_break_a_rule() {
    let folder = tempdir().unwrap();
    let app = App::in_folder(folder.path(), None);
    for (id, name) in [("01", "Broker"), ("02", "Other")] {
        save(
            &app,
            "account",
            id,
            json!({ "name": name, "currency": "EUR" }),
        );
    }
    let asset = json!({ "name": "Share", "symbol": null, "kind": "stock", "currency": "EUR" });
    save(&app, "asset", "0a", asset);
    let accounts = app.ok("accounts", json!({}));
    let asset = app.ok("assets", json!({}))[0]["id"].clone();
    app.ok(
        "set_price",
        json!({ "price": { "asset": asset, "date": "2025-03-03", "price": "10" } }),
    );
    let (broker, other) = (id_of(&accounts[0]), id_of(&accounts[1]));
    for (id, account, kind) in [
        ("11", broker, "buy"),
        ("12", other, "buy"),
        ("13", broker, "sell"),
    ] {
        let transaction = json!({
            "account": account, "asset": asset, "kind": kind, "date": "2025-03-04", "time": null,
            "quantity": "2", "unitPrice": "10", "priceCurrency": "EUR",
            "fee": "0", "feeCurrency": "EUR", "note": null,
        });
        save(&app, "transaction", id, transaction);
    }
    for (id, day) in [("21", "2025-03-05"), ("22", "2025-03-06")] {
        let entry = json!({
            "id": format!("00000000-0000-4000-8000-0000000000{id}"), "account": broker,
            "kind": "balance", "date": day, "amount": id, "currency": "EUR", "note": null,
        });
        app.ok("save_cash", json!({ "entries": [entry], "isNew": true }));
    }
    let db = Connection::open(folder.path().join("portfolio.db")).unwrap();
    db.execute_batch(
        "UPDATE \"transaction\" SET quantity = '3' WHERE kind = 'sell';
         UPDATE cash_entry SET date = '2025-03-06'",
    )
    .unwrap();

    let period = json!({ "kind": "all" });
    let all = json!({ "period": period, "currency": "EUR" });
    let overview = app.ok("overview", all.clone());
    let oversell = json!({
        "code": "oversell", "account": broker, "asset": asset, "date": "2025-03-04",
    });
    let balances = json!({ "code": "two_balances", "date": "2025-03-06" });
    assert_eq!(overview["portfolio"]["error"], oversell);
    assert_eq!(overview["accounts"][0]["outcome"]["error"], oversell);
    assert_eq!(overview["accounts"][0]["cash"][0]["disputed"], "2025-03-06");
    let performance = &overview["accounts"][1]["outcome"]["performance"];
    assert_eq!(performance["marketValue"], "20");
    let holdings = overview["holdings"].as_array().unwrap();
    let holding = holdings.iter().find(|holding| holding["account"] == broker);
    let holding = holding.unwrap();
    assert_eq!(holding["quantity"], Value::Null);
    assert_eq!(holding["outcome"]["error"], oversell);
    let worth = &overview["accounts"][0]["netWorth"]["error"];
    assert!(*worth == balances || *worth == oversell, "{worth}");
    for command in [
        "accounts",
        "assets",
        "transactions",
        "incomes",
        "cash_entries",
        "cash_balances",
    ] {
        app.ok(command, json!({}));
    }
    // The chart of what is wrong says why, and the others work.
    assert_eq!(app.err("evolution", all.clone()), oversell);
    app.err("net_worth_evolution", all.clone());
    let mut of_other = all.clone();
    of_other["account"] = json!(other);
    app.ok("evolution", of_other);
    app.ok(
        "price_evolution",
        json!({ "asset": asset, "period": period }),
    );

    // One correction each, and all is as before.
    let id = |id: &str| json!({ "id": format!("00000000-0000-4000-8000-0000000000{id}") });
    app.ok("delete_cash", id("21"));
    app.ok("delete_transaction", id("13"));
    let overview = app.ok("overview", all);
    assert_eq!(overview["portfolio"]["performance"]["marketValue"], "40");
    assert_eq!(overview["netWorth"]["worth"]["total"], "62");
}
