//! The commands, called through Tauri's message layer as the interface calls them.

use crate::common::{App, id_of};
use serde_json::json;

fn transaction(app: &App, kind: &str, date: &str, quantity: &str) -> serde_json::Value {
    json!({
        "account": id_of(&app.ok("accounts", json!({}))[0]),
        "asset": id_of(&app.ok("assets", json!({}))[0]),
        "kind": kind,
        "date": date,
        "quantity": quantity,
        "unitPrice": "10.50",
        "fee": "0",
        "note": "  ",
    })
}

#[test]
fn reports_the_configured_name() {
    let app = App::in_memory();
    assert_eq!(app.ok("app_info", json!({}))["name"], "Test build");
}

#[test]
fn creates_edits_and_deletes_an_account() {
    let app = App::in_memory();
    app.ok(
        "save_account",
        json!({ "account": { "name": " Broker ", "currency": "EUR" } }),
    );
    let mut account = app.ok("accounts", json!({}))[0].clone();
    assert_eq!(account["name"], "Broker");

    account["name"] = json!("Bank");
    account["currency"] = json!("USD");
    app.ok("save_account", json!({ "account": account }));
    assert_eq!(app.ok("accounts", json!({})), json!([account]));

    app.ok("delete_account", json!({ "id": id_of(&account) }));
    assert_eq!(app.ok("accounts", json!({})), json!([]));
    assert_eq!(
        app.err("delete_account", json!({ "id": id_of(&account) })),
        json!({ "code": "not_found", "entity": "account" })
    );
}

#[test]
fn creates_edits_and_deletes_an_asset() {
    let app = App::in_memory();
    app.ok(
        "save_asset",
        json!({
            "asset": { "name": "World", "symbol": "", "kind": "etf", "currency": "EUR" },
            "currencyConfirmed": false,
        }),
    );
    let mut asset = app.ok("assets", json!({}))[0].clone();
    assert_eq!(asset["symbol"], json!(null));

    asset["symbol"] = json!("WRLD");
    asset["currency"] = json!("USD");
    // No amounts yet: nothing to confirm.
    app.ok(
        "save_asset",
        json!({ "asset": asset, "currencyConfirmed": false }),
    );
    assert_eq!(app.ok("assets", json!({})), json!([asset]));

    app.ok("delete_asset", json!({ "id": id_of(&asset) }));
    assert_eq!(app.ok("assets", json!({})), json!([]));
}

#[test]
fn creates_edits_and_deletes_a_transaction() {
    let app = App::with_holding();
    let new = transaction(&app, "buy", "2024-01-10", "0.1000000000000000000000000001");
    app.ok("save_transaction", json!({ "transaction": new }));
    let mut saved = app.ok("transactions", json!({}))[0].clone();
    // Decimals keep every digit and lose trailing zeros; a blank note is no note.
    assert_eq!(saved["quantity"], "0.1000000000000000000000000001");
    assert_eq!(saved["unitPrice"], "10.5");
    assert_eq!(saved["note"], json!(null));

    saved["fee"] = json!("1.25");
    saved["note"] = json!("First");
    app.ok("save_transaction", json!({ "transaction": saved }));
    assert_eq!(app.ok("transactions", json!({})), json!([saved]));

    app.ok("delete_transaction", json!({ "id": id_of(&saved) }));
    assert_eq!(app.ok("transactions", json!({})), json!([]));
}

#[test]
fn refuses_invalid_fields() {
    let app = App::with_holding();
    for (field, value, code, reported) in [
        ("quantity", "0", "not_positive", "quantity"),
        ("quantity", "1,5", "invalid", "quantity"),
        (
            "quantity",
            "0.12345678901234567890123456789",
            "invalid",
            "quantity",
        ),
        ("unitPrice", "-1", "negative", "unit_price"),
        ("fee", "-1", "negative", "fee"),
        ("fee", "", "invalid", "fee"),
        ("date", "2024-02-30", "invalid", "date"),
        ("kind", "gift", "invalid", "kind"),
        ("account", "x", "invalid", "account"),
    ] {
        let mut data = transaction(&app, "buy", "2024-01-10", "1");
        data[field] = json!(value);
        assert_eq!(
            app.err("save_transaction", json!({ "transaction": data })),
            json!({ "code": code, "field": reported }),
            "{field} = {value:?}"
        );
    }
    assert_eq!(
        app.err(
            "save_account",
            json!({ "account": { "name": " ", "currency": "EUR" } })
        ),
        json!({ "code": "empty_name" })
    );
    assert_eq!(
        app.err(
            "save_account",
            json!({ "account": { "name": "A", "currency": "GBP" } })
        ),
        json!({ "code": "invalid", "field": "currency" })
    );
}

#[test]
fn refuses_to_sell_more_than_held() {
    let app = App::with_holding();
    let buy = transaction(&app, "buy", "2024-01-10", "2");
    app.ok("save_transaction", json!({ "transaction": buy }));
    let sale = transaction(&app, "sell", "2024-01-11", "3");
    assert_eq!(
        app.err("save_transaction", json!({ "transaction": sale })),
        json!({
            "code": "oversell",
            "account": sale["account"],
            "asset": sale["asset"],
            "date": "2024-01-11",
        })
    );
}

#[test]
fn protects_accounts_and_assets_in_use() {
    let app = App::with_holding();
    let buy = transaction(&app, "buy", "2024-01-10", "2");
    app.ok("save_transaction", json!({ "transaction": buy }));
    assert_eq!(
        app.err("delete_account", json!({ "id": buy["account"] })),
        json!({ "code": "in_use", "entity": "account" })
    );
    assert_eq!(
        app.err("delete_asset", json!({ "id": buy["asset"] })),
        json!({ "code": "in_use", "entity": "asset" })
    );

    let mut asset = app.ok("assets", json!({}))[0].clone();
    asset["currency"] = json!("USD");
    let unconfirmed = json!({ "asset": asset, "currencyConfirmed": false });
    assert_eq!(
        app.err("save_asset", unconfirmed),
        json!({ "code": "currency_in_use" })
    );
    assert_eq!(app.ok("assets", json!({}))[0]["currency"], "EUR");
    app.ok(
        "save_asset",
        json!({ "asset": asset, "currencyConfirmed": true }),
    );
    assert_eq!(app.ok("assets", json!({}))[0]["currency"], "USD");
}
