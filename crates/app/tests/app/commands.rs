//! The commands, called through Tauri's message layer as the interface calls them.

use crate::common::{App, id_of};
use serde_json::{Value, json};

fn transaction(app: &App, kind: &str, date: &str, quantity: &str) -> serde_json::Value {
    json!({
        "account": id_of(&app.ok("accounts", json!({}))[0]),
        "asset": id_of(&app.ok("assets", json!({}))[0]),
        "kind": kind,
        "date": date,
        "quantity": quantity,
        "unitPrice": "10.50",
        "priceCurrency": "EUR",
        "fee": "0",
        "feeCurrency": "EUR",
        "note": "  ",
    })
}

#[test]
fn reports_the_configured_name() {
    let app = App::in_memory();
    let info = json!({ "name": "Test build", "demo": false });
    assert_eq!(app.ok("app_info", json!({})), info);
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
    assert_eq!(saved["time"], json!(null));

    saved["time"] = json!("09:05");
    saved["priceCurrency"] = json!("USD");
    saved["fee"] = json!("1.25");
    saved["note"] = json!("First");
    app.ok("save_transaction", json!({ "transaction": saved }));
    assert_eq!(app.ok("transactions", json!({})), json!([saved]));

    app.ok("delete_transaction", json!({ "id": id_of(&saved) }));
    assert_eq!(app.ok("transactions", json!({})), json!([]));
}

#[test]
fn lists_each_transaction_with_its_total() {
    let app = App::with_holding();
    let cases = [
        ("3", json!("31.5")),
        ("0.25", json!("2.625")),
        // Too large to be written: only this total is missing.
        ("79228162514264337593543950335", json!(null)),
    ];
    for (quantity, total) in cases {
        let new = transaction(&app, "buy", "2024-01-10", quantity);
        app.ok("save_transaction", json!({ "transaction": new }));
        let saved = app.ok("transactions", json!({}))[0].clone();
        assert_eq!(saved["total"], total, "{quantity}");
        app.ok("delete_transaction", json!({ "id": id_of(&saved) }));
    }
}

/// Of whole numbers with this many decimals in all, written like the application does.
fn written(product: u128, decimals: usize) -> String {
    let digits = format!("{product:0>width$}", width = decimals + 1);
    let (whole, rest) = digits.split_at(digits.len() - decimals);
    let text = format!("{whole}.{rest}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[test]
fn totals_agree_with_whole_numbers() {
    let app = App::with_holding();
    let mut state: u128 = 7;
    for round in 0..200 {
        state = state * 6_364_136_223_846_793_005 % 1_000_000_000_000_000_003;
        let (units, unit_decimals) = (state % 9_999_999 + 1, round % 9);
        let (cents, price_decimals) = (state / 7 % 99_999_999 + 1, round % 7);
        // Alternately held and sold short, in both currencies, never with the fee.
        let kind = ["buy", "short_sell"][round % 2];
        let mut new = transaction(&app, kind, "2024-01-10", &written(units, unit_decimals));
        new["unitPrice"] = json!(written(cents, price_decimals));
        new["priceCurrency"] = json!(["EUR", "USD"][round / 2 % 2]);
        new["fee"] = json!("3");
        app.ok("save_transaction", json!({ "transaction": new }));
        let mut closing = new.clone();
        closing["kind"] = json!(["sell", "buy_back"][round % 2]);
        closing["date"] = json!("2024-01-11");
        app.ok("save_transaction", json!({ "transaction": closing }));
        let saved = app.ok("transactions", json!({}));
        let total = written(units * cents, unit_decimals + price_decimals);
        for listed in saved.as_array().unwrap().iter().rev() {
            assert_eq!(listed["total"], json!(total), "{listed}");
            app.ok("delete_transaction", json!({ "id": id_of(listed) }));
        }
    }
}

fn dividend(app: &App) -> serde_json::Value {
    json!({
        "account": id_of(&app.ok("accounts", json!({}))[0]),
        "asset": id_of(&app.ok("assets", json!({}))[0]),
        "kind": "dividend",
        "date": "2024-01-10",
        "gross": "12.50",
        "tax": "0",
        "currency": "USD",
        "note": " ",
    })
}

#[test]
fn creates_edits_and_deletes_a_dividend() {
    let app = App::with_holding();
    app.ok("save_income", json!({ "income": dividend(&app) }));
    let mut saved = app.ok("incomes", json!({}))[0].clone();
    assert_eq!(
        (&saved["gross"], &saved["note"]),
        (&json!("12.5"), &json!(null))
    );
    for (key, entity) in [("account", "accounts"), ("asset", "assets")] {
        let id = app.ok(entity, json!({}))[0]["id"].clone();
        let error = app.err(&format!("delete_{key}"), json!({ "id": id }));
        assert_eq!(error, json!({ "code": "in_use", "entity": key }));
    }

    saved["kind"] = json!("interest");
    saved["asset"] = json!(null);
    saved["tax"] = json!("12.5");
    saved["note"] = json!("Savings");
    app.ok("save_income", json!({ "income": saved }));
    assert_eq!(app.ok("incomes", json!({})), json!([saved]));

    app.ok("delete_income", json!({ "id": id_of(&saved) }));
    assert_eq!(app.ok("incomes", json!({})), json!([]));
}

#[test]
fn refuses_an_impossible_dividend() {
    let app = App::with_holding();
    for (field, value, code, reported) in [
        ("gross", "0", "not_positive", "gross"),
        ("gross", "-1", "negative", "gross"),
        ("gross", "", "invalid", "gross"),
        ("tax", "-1", "negative", "tax"),
        ("asset", "", "invalid", "asset"),
        ("kind", "gift", "invalid", "kind"),
        ("currency", "GBP", "invalid", "currency"),
        ("date", "", "invalid", "date"),
    ] {
        let mut data = dividend(&app);
        data[field] = json!(value);
        assert_eq!(
            app.err("save_income", json!({ "income": data })),
            json!({ "code": code, "field": reported }),
            "{field} = {value:?}"
        );
    }
    let mut data = dividend(&app);
    data["tax"] = json!("12.51");
    let error = app.err("save_income", json!({ "income": data }));
    assert_eq!(error, json!({ "code": "tax_above_gross" }));
}

#[test]
fn records_known_balances_deposits_and_withdrawals() {
    let app = App::with_holding();
    let account = app.ok("accounts", json!({}))[0]["id"].clone();
    let entry = |number: u32, kind: &str, amount: &str, currency: &str| {
        json!({
            "id": format!("00000000-0000-4000-8000-{number:012}"), "account": account,
            "kind": kind, "date": "2025-01-10", "amount": amount, "currency": currency,
            "note": null,
        })
    };
    let save = |entries: Value| json!({ "entries": entries, "isNew": true });
    // An exchange is saved in one go. Its answer can be lost, and it is then saved again.
    let exchange = json!([
        entry(1, "withdrawal", "100", "EUR"),
        entry(2, "deposit", "103.25", "USD"),
    ]);
    for _ in 0..2 {
        app.ok("save_cash", save(exchange.clone()));
        assert_eq!(app.ok("cash_entries", json!({})), exchange);
    }
    let error = app.err(
        "save_cash",
        save(json!([entry(1, "deposit", "100", "EUR")])),
    );
    assert_eq!(error, json!({ "code": "id_taken" }));

    let mut balance = entry(3, "balance", "-1.50", "EUR");
    balance["date"] = json!("2025-01-11");
    assert_eq!(app.ok("cash_gap", json!({ "entry": balance })), Value::Null);
    app.ok("save_cash", save(json!([balance])));
    let mut second = entry(4, "balance", "10", "EUR");
    second["date"] = json!("2025-01-11");
    let error = app.err("save_cash", save(json!([second])));
    assert_eq!(
        error,
        json!({ "code": "balance_taken", "date": "2025-01-11" })
    );
    second["date"] = json!("2025-01-12");
    let gap = json!({ "computed": "-1.5", "difference": "11.5", "estimated": false });
    assert_eq!(app.ok("cash_gap", json!({ "entry": second })), gap);

    balance["note"] = json!(" statement ");
    app.ok("save_cash", json!({ "entries": [balance], "isNew": false }));
    let entries = app.ok("cash_entries", json!({}));
    assert_eq!(entries[2]["note"], "statement");
    let error = app.err("delete_account", json!({ "id": account }));
    assert_eq!(error, json!({ "code": "in_use", "entity": "account" }));
    for entry in entries.as_array().unwrap() {
        app.ok("delete_cash", json!({ "id": entry["id"] }));
    }
    assert_eq!(app.ok("cash_entries", json!({})), json!([]));

    for (kind, amount, currency, error) in [
        (
            "deposit",
            "0",
            "EUR",
            json!({ "code": "not_positive", "field": "amount" }),
        ),
        (
            "withdrawal",
            "-5",
            "EUR",
            json!({ "code": "not_positive", "field": "amount" }),
        ),
        (
            "balance",
            "1,5",
            "EUR",
            json!({ "code": "invalid", "field": "amount" }),
        ),
        (
            "gift",
            "1",
            "EUR",
            json!({ "code": "invalid", "field": "kind" }),
        ),
        (
            "deposit",
            "1",
            "GBP",
            json!({ "code": "invalid", "field": "currency" }),
        ),
    ] {
        let refused = save(json!([entry(9, kind, amount, currency)]));
        assert_eq!(app.err("save_cash", refused), error, "{kind} {amount}");
    }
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
        ("time", "24:00", "invalid", "time"),
        ("priceCurrency", "", "invalid", "currency"),
        ("feeCurrency", "GBP", "invalid", "currency"),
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

/// A purchase of 200 units and the sale of all of them.
#[cfg(test)]
fn sold_out(app: &App) -> (Value, Value) {
    let mut buy = transaction(app, "buy", "2024-01-10", "200");
    buy["id"] = json!("00000000-0000-4000-8000-000000000001");
    let mut sale = transaction(app, "sell", "2024-02-10", "200");
    sale["id"] = json!("00000000-0000-4000-8000-000000000002");
    for transaction in [&buy, &sale] {
        app.ok(
            "save_transaction",
            json!({ "transaction": transaction, "isNew": true }),
        );
    }
    (buy, sale)
}

#[test]
fn changes_a_purchase_with_the_sale_that_blocks_it() {
    let app = App::with_holding();
    let (mut buy, _) = sold_out(&app);
    buy["quantity"] = json!("20");
    let change = json!({ "kind": "save", "transaction": buy, "isNew": false });
    let ask = |quantities: Value| {
        let arguments = json!({ "change": change, "quantities": quantities });
        app.ok("blockers", arguments)
    };
    let saved = app.ok("transactions", json!({}));
    let mut blocking = saved[1].clone();
    // Only the list tells the total.
    blocking.as_object_mut().unwrap().remove("total");
    let proposal = ask(json!([]));
    assert_eq!(
        proposal,
        json!({ "own": null, "sales": [{ "sale": blocking, "held": "20" }] })
    );
    let quantity = |units: &str| json!([{ "id": saved[1]["id"], "quantity": units }]);
    // Checked again with what the user typed.
    assert_eq!(ask(quantity("21"))["sales"][0]["held"], "20");
    assert_eq!(ask(quantity("0"))["sales"], json!([]));

    let save = |shown: &Value, units: &str| {
        let arguments = json!({ "change": change, "shown": shown, "quantities": quantity(units) });
        app.call("save_with_sales", arguments)
    };
    let refused = save(&proposal["sales"], "20.01").unwrap_err();
    assert_eq!(refused["code"], "oversell");
    assert_eq!(
        save(&json!([]), "20").unwrap_err(),
        json!({ "code": "outdated" })
    );
    let refused = save(&proposal["sales"], "-1").unwrap_err();
    assert_eq!(refused, json!({ "code": "negative", "field": "quantity" }));
    assert_eq!(app.ok("transactions", json!({})), saved);

    save(&proposal["sales"], "15").unwrap();
    let after = app.ok("transactions", json!({}));
    let mut sale = saved[1].clone();
    sale["quantity"] = json!("15");
    sale["total"] = json!("157.5");
    assert_eq!(after[0]["quantity"], "20");
    assert_eq!(after[1], sale);
}

#[test]
fn deletes_a_purchase_and_its_sale() {
    let app = App::with_holding();
    let (buy, sale) = sold_out(&app);
    let change = json!({ "kind": "delete", "id": buy["id"] });
    let blockers = app.ok("blockers", json!({ "change": change, "quantities": [] }));
    assert_eq!(blockers["sales"][0]["held"], "0");
    app.ok(
        "save_with_sales",
        json!({
            "change": change,
            "shown": blockers["sales"],
            "quantities": [{ "id": sale["id"], "quantity": "0" }],
        }),
    );
    assert_eq!(app.ok("transactions", json!({})), json!([]));
}

#[test]
fn proposes_the_most_a_sale_can_sell() {
    let app = App::with_holding();
    sold_out(&app);
    let mut early = transaction(&app, "sell", "2024-01-20", "201");
    early["id"] = json!("00000000-0000-4000-8000-000000000003");
    let ask = |sale: &Value| {
        let change = json!({ "kind": "save", "transaction": sale, "isNew": true });
        app.ok("blockers", json!({ "change": change, "quantities": [] }))
    };
    assert_eq!(ask(&early), json!({ "own": "200", "sales": [] }));
    early["quantity"] = json!("50");
    let blockers = ask(&early);
    assert_eq!(blockers["sales"][0]["held"], "150");

    // The answer to the first try was lost.
    let arguments = json!({
        "change": { "kind": "save", "transaction": early, "isNew": true },
        "shown": blockers["sales"],
        "quantities": [{ "id": blockers["sales"][0]["sale"]["id"], "quantity": "150" }],
    });
    app.ok("save_with_sales", arguments.clone());
    let after = app.ok("transactions", json!({}));
    app.ok("save_with_sales", arguments);
    assert_eq!(app.ok("transactions", json!({})), after);
    assert_eq!(ask(&early), json!({ "own": null, "sales": [] }));
}

#[test]
fn changes_a_split_with_the_sale_that_blocks_it() {
    let app = App::with_holding();
    let mut buy = transaction(&app, "buy", "2024-01-10", "10");
    let asset = buy["asset"].clone();
    let split = |day: &str, numerator: &str| json!({ "asset": asset, "date": day, "numerator": numerator, "denominator": "1" });
    app.ok("save_transaction", json!({ "transaction": buy }));
    app.ok(
        "save_split",
        json!({ "split": split("2024-02-01", "4"), "oldDate": null }),
    );
    buy["kind"] = json!("sell");
    buy["date"] = json!("2024-03-01");
    buy["quantity"] = json!("40");
    app.ok("save_transaction", json!({ "transaction": buy }));
    let held = |change: Value| {
        let blockers = app.ok("blockers", json!({ "change": change, "quantities": [] }));
        blockers["sales"][0]["held"].clone()
    };
    let smaller = split("2024-02-01", "3");
    let edited = json!({ "kind": "save_split", "split": smaller, "oldDate": "2024-02-01" });
    assert_eq!(held(edited), "30");
    let gone = json!({ "kind": "delete_split", "asset": asset, "date": "2024-02-01" });
    assert_eq!(held(gone), "10");
    // A new one does not replace the other.
    let new = json!({ "kind": "save_split", "split": smaller, "oldDate": null });
    assert_eq!(
        app.err("blockers", json!({ "change": new, "quantities": [] })),
        json!({ "code": "date_taken", "date": "2024-02-01" })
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
    let kept = app.ok("transactions", json!({}))[0].clone();
    assert_eq!(kept["priceCurrency"], "EUR");
}

#[test]
fn creates_edits_and_deletes_splits() {
    let app = App::with_holding();
    let of_asset = json!({ "asset": id_of(&app.ok("assets", json!({}))[0]) });
    let split = |date: &str, numerator: &str| {
        json!({
            "asset": of_asset["asset"],
            "date": date,
            "numerator": numerator,
            "denominator": "1",
        })
    };
    let save = |split, old_date: Option<&str>| {
        app.call("save_split", json!({ "split": split, "oldDate": old_date }))
    };
    save(split("2024-01-10", "2"), None).unwrap();
    save(split("2024-02-10", "3"), None).unwrap();
    let taken = json!({ "code": "date_taken", "date": "2024-02-10" });
    assert_eq!(save(split("2024-02-10", "4"), None).unwrap_err(), taken);
    let moved = save(split("2024-02-10", "4"), Some("2024-01-10"));
    assert_eq!(moved.unwrap_err(), taken);
    save(split("2024-01-11", "4"), Some("2024-01-10")).unwrap();
    assert_eq!(
        app.ok("splits", of_asset.clone()),
        json!([split("2024-01-11", "4"), split("2024-02-10", "3")])
    );
    for bad in ["0", "1.5", "4294967296"] {
        assert_eq!(
            save(split("2024-03-10", bad), None).unwrap_err(),
            json!({ "code": "invalid", "field": "numerator" })
        );
    }

    let mut deleted = of_asset.clone();
    deleted["date"] = json!("2024-01-11");
    app.ok("delete_split", deleted);
    assert_eq!(
        app.ok("splits", of_asset.clone()),
        json!([split("2024-02-10", "3")])
    );
}

#[test]
fn records_replaces_and_deletes_prices() {
    let app = App::with_holding();
    let of_asset = json!({ "asset": id_of(&app.ok("assets", json!({}))[0]) });
    let mut price = json!({ "asset": of_asset["asset"], "date": "2024-01-10", "price": "10.123", "fetched": false });
    app.ok("set_price", json!({ "price": price }));
    price["price"] = json!("11");
    app.ok("set_price", json!({ "price": price }));
    price["recentUntil"] = json!("2024-01-17");
    assert_eq!(app.ok("prices", of_asset.clone()), json!([price]));

    let mut bad = price.clone();
    bad["price"] = json!("-1");
    assert_eq!(
        app.err("set_price", json!({ "price": bad })),
        json!({ "code": "negative", "field": "price" })
    );

    let day = json!({ "asset": of_asset["asset"], "date": "2024-01-10" });
    app.ok("delete_price", day.clone());
    assert_eq!(app.ok("prices", of_asset), json!([]));
    let gone = json!({ "code": "not_found", "entity": "price" });
    assert_eq!(app.err("delete_price", day), gone);
}

#[test]
fn records_replaces_and_deletes_exchange_rates() {
    let app = App::in_memory();
    for value in ["1.05", "1.1"] {
        let rate = json!({ "date": "2024-01-10", "usdPerEur": value, "fetched": false });
        app.ok("set_exchange_rate", json!({ "rate": rate }));
        assert_eq!(app.ok("exchange_rates", json!({})), json!([rate]));
    }
    let zero = json!({ "rate": { "date": "2024-01-10", "usdPerEur": "0" } });
    assert_eq!(
        app.err("set_exchange_rate", zero),
        json!({ "code": "not_positive", "field": "rate" })
    );
    app.ok("delete_exchange_rate", json!({ "date": "2024-01-10" }));
    assert_eq!(app.ok("exchange_rates", json!({})), json!([]));
}

#[test]
fn saving_a_new_entry_again_neither_duplicates_nor_replaces() {
    let app = App::with_holding();
    let mut buy = transaction(&app, "buy", "2024-01-10", "2");
    buy["id"] = json!("11111111-1111-4111-8111-111111111111");
    let account = json!({ "id": buy["account"], "name": "Broker", "currency": "EUR" });
    let asset = app.ok("assets", json!({}))[0].clone();
    let mut income = dividend(&app);
    income["id"] = buy["id"].clone();
    for (command, list, key, entity) in [
        ("save_income", "incomes", "income", income),
        ("save_transaction", "transactions", "transaction", buy),
        ("save_account", "accounts", "account", account),
        ("save_asset", "assets", "asset", asset),
    ] {
        let save = |entity: &serde_json::Value| {
            let arguments = json!({ key: entity, "isNew": true, "currencyConfirmed": false });
            app.call(command, arguments)
        };
        save(&entity).unwrap();
        save(&entity).unwrap();
        let saved = app.ok(list, json!({}));
        assert_eq!(saved.as_array().unwrap().len(), 1);

        let mut other = entity.clone();
        let has_name = ["account", "asset"].contains(&key);
        let field = if has_name { "name" } else { "note" };
        other[field] = json!("Something else");
        assert_eq!(save(&other), Err(json!({ "code": "id_taken" })));
        assert_eq!(app.ok(list, json!({})), saved);

        if !has_name {
            app.ok(&format!("delete_{key}"), json!({ "id": id_of(&entity) }));
            assert_eq!(save(&entity), Err(json!({ "code": "id_taken" })));
            assert_eq!(app.ok(list, json!({})), json!([]));
        }
    }
}
