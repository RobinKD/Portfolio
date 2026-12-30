//! The overview command. Today is 2025-03-31.

use portfolio_core::domain::AccountId;
use rust_decimal::Decimal;
use serde_json::{Value, json};

use crate::common::{App, id_of};

fn trade(app: &App, kind: &str, asset: &Value, date: &str, quantity: &str, price: &str) {
    let transaction = trade_of(app, kind, asset, date, quantity, price);
    app.ok("save_transaction", transaction);
}

fn trade_of(
    app: &App,
    kind: &str,
    asset: &Value,
    date: &str,
    quantity: &str,
    price: &str,
) -> Value {
    json!({ "transaction": {
        "account": id_of(&app.ok("accounts", json!({}))[0]),
        "asset": id_of(asset),
        "kind": kind,
        "date": date,
        "quantity": quantity,
        "unitPrice": price,
        "priceCurrency": asset["currency"],
        "fee": "1",
        "feeCurrency": asset["currency"],
        "note": null,
    }})
}

fn set_price(app: &App, asset: &Value, date: &str, price: &str) {
    let price = json!({ "asset": id_of(asset), "date": date, "price": price });
    app.ok("set_price", json!({ "price": price }));
}

fn overview(app: &App, kind: &str) -> Value {
    app.ok(
        "overview",
        json!({ "period": { "kind": kind }, "currency": "EUR" }),
    )
}

#[test]
fn reports_the_portfolio_its_accounts_and_its_holdings() {
    let app = App::with_holding();
    let asset = app.ok("assets", json!({}))[0].clone();
    trade(&app, "buy", &asset, "2025-03-01", "10", "20");
    trade(&app, "sell", &asset, "2025-03-31", "4", "25");
    set_price(&app, &asset, "2025-03-31", "25");

    let result = overview(&app, "all");
    // Capital: 200 on each of the 31 days. Gain: 4 x 5 + 6 x 5 - 2 of fees = 48.
    let performance = json!({
        "marketValue": "150",
        "investedCapital": "120",
        "netGain": "48",
        "returnPercent": "24",
        "realisedGain": "20",
        "unrealisedGain": "30",
        "unrealisedPercent": "25",
        "fees": "2",
        "income": "0",
        "incomeTax": "0",
        "averageUnitCost": null,
        "short": { "sold": "0", "averagePrice": null, "buyBackCost": "0", "costs": "0" },
        "oldRates": [],
    });
    assert_eq!(result["start"], "2025-03-01");
    assert_eq!(result["end"], "2025-03-31");
    assert_eq!(result["portfolio"]["performance"], performance);
    assert_eq!(result["accounts"][0]["outcome"]["performance"], performance);

    let holding = &result["holdings"][0];
    assert_eq!(holding["asset"], asset["id"]);
    assert_eq!(holding["quantity"], "6");
    assert_eq!(holding["outcome"]["performance"]["averageUnitCost"], "20");
}

#[test]
fn lists_the_holdings_by_account_then_by_name() {
    let app = App::with_holding();
    let account = json!({ "name": "A broker", "currency": "EUR" });
    app.ok("save_account", json!({ "account": account }));
    for name in ["Zinc", "Copper"] {
        let asset = json!({ "name": name, "symbol": null, "kind": "stock", "currency": "EUR" });
        let request = json!({ "asset": asset, "currencyConfirmed": false });
        app.ok("save_asset", request);
    }
    let accounts = app.ok("accounts", json!({}));
    let assets = app.ok("assets", json!({}));
    // The greatest gain is neither first nor last.
    for (asset, price) in assets.as_array().unwrap().iter().zip(["30", "10", "90"]) {
        for account in accounts.as_array().unwrap() {
            let mut request = trade_of(&app, "buy", asset, "2025-03-01", "1", "20");
            request["transaction"]["account"] = account["id"].clone();
            app.ok("save_transaction", request);
        }
        set_price(&app, asset, "2025-03-31", price);
    }

    let result = overview(&app, "all");
    let name = |entities: &Value, id: &Value| {
        let entities = entities.as_array().unwrap();
        let entity = entities.iter().find(|entity| entity["id"] == *id).unwrap();
        entity["name"].as_str().unwrap().to_owned()
    };
    let rows = result["holdings"].as_array().unwrap().iter().map(|held| {
        let gain = held["outcome"]["performance"]["netGain"].as_str().unwrap();
        let (account, asset) = (&held["account"], &held["asset"]);
        let (account, asset) = (name(&accounts, account), name(&assets, asset));
        format!("{account} {asset} {gain}")
    });
    let expected = [
        "A broker Copper 9",
        "A broker World -11",
        "A broker Zinc 69",
        "Broker Copper 9",
        "Broker World -11",
        "Broker Zinc 69",
    ];
    assert_eq!(rows.collect::<Vec<_>>(), expected);

    // Each asset is in both accounts: 2 bought at 20, sold at 10, 30 and 90, with 2 of fees.
    let totals = result["assets"].as_array().unwrap().iter().map(|total| {
        let figures = &total["outcome"]["performance"];
        let gain = figures["netGain"].as_str().unwrap();
        let percent = figures["unrealisedPercent"].as_str().unwrap();
        let units = [&total["held"], &total["owed"]].map(|units| units.as_str().unwrap());
        format!(
            "{} {units:?} {gain} {percent}",
            name(&assets, &total["asset"])
        )
    });
    let expected = [
        r#"Copper ["2", "0"] 18 50"#,
        r#"World ["2", "0"] -22 -50"#,
        r#"Zinc ["2", "0"] 138 350"#,
    ];
    assert_eq!(totals.collect::<Vec<_>>(), expected);
}

#[test]
fn the_total_of_an_asset_counts_both_sides_and_names_what_is_missing() {
    let app = App::with_holding();
    let account = json!({ "name": "Short", "currency": "EUR" });
    app.ok("save_account", json!({ "account": account }));
    let asset = app.ok("assets", json!({}))[0].clone();
    trade(&app, "buy", &asset, "2025-03-01", "10", "20");
    // One account has it all: its row is the holding.
    assert_eq!(overview(&app, "all")["assets"], json!([]));
    let mut request = trade_of(&app, "short_sell", &asset, "2025-03-01", "4", "30");
    request["transaction"]["account"] = app.ok("accounts", json!({}))[1]["id"].clone();
    app.ok("save_transaction", request);

    let total = overview(&app, "all")["assets"][0].clone();
    assert_eq!(total["outcome"]["error"]["code"], "missing_data");
    assert_eq!([&total["held"], &total["owed"]], [&json!(null); 2]);

    set_price(&app, &asset, "2025-03-31", "25");
    let total = overview(&app, "all")["assets"][0].clone();
    assert_eq!([&total["held"], &total["owed"]], ["10", "4"]);
    let figures = &total["outcome"]["performance"];
    // Held: 250, bought for 200. Owed: sold for 120, 100 to buy back.
    let expected = [
        ("marketValue", "270"),
        ("investedCapital", "200"),
        ("unrealisedGain", "70"),
        ("unrealisedPercent", "21.875"),
        ("netGain", "68"),
    ];
    for (figure, value) in expected {
        assert_eq!(figures[figure], value, "{figure}");
    }
    assert_eq!(figures["short"]["sold"], "120");
}

#[test]
fn compares_with_the_purchase_price_in_a_short_period() {
    let app = App::with_holding();
    let asset = app.ok("assets", json!({}))[0].clone();
    trade(&app, "buy", &asset, "2024-03-01", "10", "20");
    set_price(&app, &asset, "2025-02-28", "24");
    set_price(&app, &asset, "2025-03-31", "30");

    // Over the month, 10 x (30 - 24) = 60 on 240. Since the purchase, 10 x (30 - 20) = 100.
    let performance = json!({
        "marketValue": "300",
        "investedCapital": "200",
        "netGain": "60",
        "returnPercent": "25",
        "realisedGain": "0",
        "unrealisedGain": "100",
        "unrealisedPercent": "50",
        "fees": "0",
        "income": "0",
        "incomeTax": "0",
        "averageUnitCost": null,
        "short": { "sold": "0", "averagePrice": null, "buyBackCost": "0", "costs": "0" },
        "oldRates": [],
    });
    let result = overview(&app, "month");
    assert_eq!(result["portfolio"]["performance"], performance);
    assert_eq!(result["accounts"][0]["outcome"]["performance"], performance);
}

#[test]
fn tells_the_effect_of_the_rate_and_old_rates() {
    let app = App::with_holding();
    let asset = app.ok("assets", json!({}))[0].clone();
    trade(&app, "buy", &asset, "2025-03-03", "10", "20");
    set_price(&app, &asset, "2025-03-31", "30");
    let set_rate = |date: &str, rate: &str| {
        let rate = json!({ "date": date, "usdPerEur": rate });
        app.ok("set_exchange_rate", json!({ "rate": rate }));
    };
    let choice = json!({ "period": { "kind": "all" }, "currency": "USD" });
    set_rate("2025-03-03", "1.05");
    let result = app.ok("overview", choice.clone());
    let old = json!([{ "on": "2025-03-31", "rate": "2025-03-03" }]);
    for outcome in [&result["portfolio"], &result["holdings"][0]["outcome"]] {
        assert_eq!(outcome["performance"]["oldRates"], old);
    }
    assert_eq!(app.ok("evolution", choice.clone())["oldRates"], old);

    set_rate("2025-03-31", "1.08");
    let result = app.ok("overview", choice.clone());
    // 300 x 1.08 - 200 x 1.05 = 114, of which (300 - 200) x 1.08 = 108.
    let holding = &result["holdings"][0];
    assert_eq!(holding["outcome"]["performance"]["unrealisedGain"], "114");
    let parts = json!({ "parts": { "asset": "108", "exchangeRate": "6", "oldRates": [] } });
    assert_eq!(holding["parts"], parts);
    assert_eq!(app.ok("evolution", choice)["oldRates"], json!([]));
    assert_eq!(overview(&app, "all")["holdings"][0]["parts"], json!(null));
}

#[test]
fn starts_periods_after_the_day_they_compare_with() {
    let app = App::in_memory();
    for (kind, start) in [
        // February has no 31st: the last month starts after its last day.
        ("month", "2025-03-01"),
        ("year_to_date", "2025-01-01"),
        ("year", "2024-04-01"),
        ("five_years", "2020-04-01"),
        ("all", "2025-03-31"),
    ] {
        let result = overview(&app, kind);
        assert_eq!(
            (&result["start"], &result["end"]),
            (&json!(start), &json!("2025-03-31"))
        );
    }
}

#[test]
fn accepts_a_custom_period_and_refuses_an_impossible_one() {
    let app = App::in_memory();
    let custom = |start: &str, end: &str| {
        let period = json!({ "kind": "custom", "start": start, "end": end });
        app.call("overview", json!({ "period": period, "currency": "USD" }))
    };
    assert_eq!(
        custom("2024-01-01", "2024-02-01").unwrap()["end"],
        "2024-02-01"
    );
    let code = |result: Result<Value, Value>| result.unwrap_err()["code"].clone();
    assert_eq!(code(custom("2024-02-01", "2024-01-01")), "invalid_period");
    assert_eq!(code(custom("", "2024-01-01")), "invalid");
}

#[test]
fn shows_what_it_can_compute_and_names_what_is_missing() {
    let app = App::with_holding();
    let asset = json!({ "name": "Zeta", "symbol": null, "kind": "stock", "currency": "USD" });
    app.ok(
        "save_asset",
        json!({ "asset": asset, "currencyConfirmed": false }),
    );
    let assets = app.ok("assets", json!({}));
    trade(&app, "buy", &assets[0], "2025-03-01", "1", "10");
    trade(&app, "buy", &assets[1], "2025-03-02", "2", "10");
    set_price(&app, &assets[0], "2025-03-31", "12");

    let result = overview(&app, "all");
    let missing = json!({
        "code": "missing_data",
        "missing": [
            { "kind": "price", "asset": assets[1]["id"], "date": "2025-03-31" },
            { "kind": "exchange_rate", "date": "2025-03-02" },
            { "kind": "exchange_rate", "date": "2025-03-31" },
        ],
    });
    assert_eq!(result["portfolio"]["error"], missing);
    assert_eq!(result["accounts"][0]["outcome"]["error"], missing);
    assert_eq!(
        result["holdings"][0]["outcome"]["performance"]["marketValue"],
        "12"
    );
    assert_eq!(result["holdings"][1]["outcome"]["error"], missing);
    assert_eq!(result["holdings"][1]["quantity"], "2");
}

#[test]
fn leaves_out_holdings_closed_before_the_period() {
    let app = App::with_holding();
    let asset = app.ok("assets", json!({}))[0].clone();
    trade(&app, "buy", &asset, "2024-01-01", "1", "10");
    trade(&app, "sell", &asset, "2024-02-01", "1", "12");
    assert_eq!(overview(&app, "month")["holdings"], json!([]));
    let all = overview(&app, "all");
    assert_eq!(all["holdings"][0]["quantity"], "0");
    assert_eq!(
        all["holdings"][0]["outcome"]["performance"]["realisedGain"],
        "2"
    );
}

#[test]
fn counts_dividends_and_interest() {
    let app = App::with_holding();
    let asset = app.ok("assets", json!({}))[0].clone();
    trade(&app, "buy", &asset, "2024-01-01", "1", "10");
    trade(&app, "sell", &asset, "2024-02-01", "1", "12");
    let account = app.ok("accounts", json!({}))[0]["id"].clone();
    for (kind, asset, date, gross, tax) in [
        ("dividend", &asset["id"], "2025-03-10", "5.00", "1.5"),
        ("interest", &json!(null), "2023-12-25", "2", "0"),
    ] {
        let income = json!({
            "account": account, "asset": asset, "kind": kind, "date": date, "gross": gross,
            "tax": tax, "currency": "EUR", "note": null,
        });
        app.ok("save_income", json!({ "income": income }));
    }

    // The dividend came long after the sale: the holding is back for this period.
    let month = overview(&app, "month");
    let holding = &month["holdings"][0];
    assert_eq!(holding["quantity"], "0");
    let performance = &holding["outcome"]["performance"];
    let figures = ["income", "incomeTax", "netGain"].map(|name| performance[name].clone());
    assert_eq!(figures, ["3.5", "1.5", "3.5"]);
    assert_eq!(performance["returnPercent"], json!(null));
    assert_eq!(month["portfolio"], holding["outcome"]);

    // Everything starts with the interest, a week before the purchase. 2 - 2 of fees + 5.5.
    let all = overview(&app, "all");
    assert_eq!(all["start"], "2023-12-25");
    assert_eq!(all["portfolio"]["performance"]["netGain"], "5.5");
    let evolution = app.ok(
        "evolution",
        json!({ "period": { "kind": "all" }, "currency": "EUR" }),
    );
    let points = evolution["points"].as_array().unwrap();
    assert_eq!(points[0]["date"], "2023-12-25");
    assert_eq!(points[0]["value"]["netGain"], "2");
    assert_eq!(points[points.len() - 1]["value"]["netGain"], "5.5");
}

#[test]
fn adds_the_cash_to_the_net_worth() {
    let app = App::with_holding();
    let asset = app.ok("assets", json!({}))[0].clone();
    trade(&app, "buy", &asset, "2025-03-10", "10", "20");
    set_price(&app, &asset, "2025-03-10", "25");
    let before = overview(&app, "all");
    assert_eq!(before["netWorth"], json!(null));
    assert_eq!(before["accounts"][0]["netWorth"], json!(null));
    assert_eq!(before["accounts"][0]["cash"], json!([]));

    let account = app.ok("accounts", json!({}))[0]["id"].clone();
    save_cash(&app, &account, "balance", "2025-03-05", "150.50 EUR");
    let after = overview(&app, "all");
    // The period now starts with it, and the results do not change.
    assert_eq!(after["start"], "2025-03-05");
    assert_eq!(after["portfolio"], before["portfolio"]);
    // 150.5 - 200 - 1 of fee.
    let worth = json!({ "worth": {
        "total": "199.5", "holdings": "250", "cash": "-50.5", "estimated": false,
        "manualAssets": "0", "debts": "0", "shortExchange": "0", "oldRates": [],
    } });
    assert_eq!(after["netWorth"], worth);
    assert_eq!(after["accounts"][0]["netWorth"], worth);
    let cash = json!([{
        "account": account, "currency": "EUR", "amount": "-50.5", "tooLarge": false,
        "disputed": null, "negative": true, "estimated": false, "known": "2025-03-05",
    }]);
    assert_eq!(after["accounts"][0]["cash"], cash);
    assert_eq!(app.ok("cash_balances", json!({})), cash);

    let arguments = json!({ "period": { "kind": "all" }, "currency": "EUR" });
    let evolution = app.ok("net_worth_evolution", arguments);
    let points = evolution["points"].as_array().unwrap();
    assert_eq!(points.len(), 27);
    let value = |index: usize| points[index]["value"]["netWorth"].clone();
    assert_eq!((value(0), value(4)), (json!("150.5"), json!("150.5")));
    assert_eq!((value(5), value(26)), (json!("199.5"), json!("199.5")));
    assert_eq!(evolution["old"].as_array().unwrap().len(), 1);

    // Without a rate, the cash is not shown as zero, and the results stay.
    save_cash(&app, &account, "withdrawal", "2025-03-20", "5 USD");
    let after = overview(&app, "all");
    assert_eq!(after["portfolio"], before["portfolio"]);
    let missing = json!([{ "kind": "exchange_rate", "date": "2025-03-20" }]);
    assert_eq!(after["netWorth"]["error"]["missing"], missing);
    assert_eq!(after["accounts"][0]["cash"][0]["amount"], json!(null));
}

#[test]
fn cash_that_is_too_large_concerns_only_its_account() {
    let app = App::with_holding();
    let asset = app.ok("assets", json!({}))[0].clone();
    set_price(&app, &asset, "2025-03-10", "1");
    let broker = app.ok("accounts", json!({}))[0]["id"].clone();
    let savings = json!("00000000-0000-4000-8000-00000000000a");
    let account = json!({ "id": savings, "name": "Savings", "currency": "EUR" });
    app.ok("save_account", json!({ "account": account, "isNew": true }));
    let huge = "100000000000000000000";
    trade(&app, "buy", &asset, "2025-03-10", huge, huge);
    // Without cash, there is no net worth to fail.
    let result = overview(&app, "all");
    assert_eq!(result["netWorth"], Value::Null);
    assert_eq!(result["accounts"][0]["netWorth"], Value::Null);

    save_cash(&app, &broker, "balance", "2025-03-05", "1 EUR");
    save_cash(&app, &savings, "balance", "2025-03-05", "500 EUR");
    let result = overview(&app, "all");
    let error = json!({ "code": "overflow" });
    assert_eq!(result["netWorth"]["error"], error);
    assert_eq!(result["accounts"][0]["netWorth"]["error"], error);
    assert_eq!(result["accounts"][0]["cash"][0]["tooLarge"], true);
    assert_eq!(result["accounts"][1]["netWorth"]["worth"]["total"], "500");
    let balances = app.ok("cash_balances", json!({}));
    let mut balances = balances.as_array().unwrap().iter();
    let balance = balances.find(|balance| balance["account"] == savings);
    assert_eq!(balance.unwrap()["amount"], "500");

    // A known balance no longer needs what came before it.
    save_cash(&app, &broker, "balance", "2025-03-20", "2 EUR");
    let result = overview(&app, "all");
    assert_eq!(result["accounts"][0]["cash"][0]["amount"], "2");
}

fn save_cash(app: &App, account: &Value, kind: &str, date: &str, amount: &str) {
    let (amount, currency) = amount.split_once(' ').unwrap();
    let entry = json!({
        "id": AccountId::random().to_string(), "account": account, "kind": kind,
        "date": date, "amount": amount, "currency": currency, "note": null,
    });
    app.ok("save_cash", json!({ "entries": [entry], "isNew": true }));
}

#[test]
fn sells_everything_with_the_reported_quantity() {
    let app = App::with_holding();
    let asset = app.ok("assets", json!({}))[0].clone();
    trade(&app, "buy", &asset, "2025-01-01", "10", "30");
    let split = json!({
        "asset": asset["id"], "date": "2025-02-01", "numerator": "1", "denominator": "3",
    });
    app.ok("save_split", json!({ "split": split, "oldDate": null }));

    let holding = |date: &str| {
        let account = &app.ok("accounts", json!({}))[0]["id"];
        json!({ "account": account, "asset": asset["id"], "date": date })
    };
    let units = |date: &str| {
        let units = app.ok("held_units", holding(date));
        assert_eq!(units["short"], false);
        units["quantity"].as_str().unwrap().to_owned()
    };
    assert_eq!(units("2024-12-31"), "0");
    assert_eq!(units("2025-01-31"), "10");
    let held = &units("2025-03-01");
    assert!(held.starts_with("3.33333333"), "{held}");
    trade(&app, "sell", &asset, "2025-03-01", held, "90");
    assert_eq!(units("2025-03-01"), "0");
}

#[test]
fn a_short_sale_is_told_apart_from_what_is_held() {
    let app = App::with_holding();
    let asset = app.ok("assets", json!({}))[0].clone();
    let account = app.ok("accounts", json!({}))[0]["id"].clone();
    // An account never holds and owes the same asset, but it can do one after the other.
    trade(&app, "buy", &asset, "2025-03-01", "1", "50");
    trade(&app, "sell", &asset, "2025-03-05", "1", "50");
    trade(&app, "short_sell", &asset, "2025-03-10", "4", "50");
    set_price(&app, &asset, "2025-03-31", "60");
    let cost = |kind: &str, tax: &str| {
        json!({ "isNew": true, "income": {
            "id": AccountId::random().to_string(), "account": account, "asset": asset["id"],
            "kind": kind, "date": "2025-03-20", "gross": "3", "tax": tax, "currency": "EUR",
            "note": null,
        }})
    };
    app.ok("save_income", cost("borrow_fee", "0"));
    // Nothing is withheld from what the user pays, and it belongs to an asset.
    let invalid = |field: &str| json!({ "code": "invalid", "field": field });
    assert_eq!(
        app.err("save_income", cost("owed_dividend", "1")),
        invalid("tax")
    );
    let mut lost = cost("borrow_fee", "0");
    lost["income"]["asset"] = json!(null);
    assert_eq!(app.err("save_income", lost), invalid("asset"));

    let choice = json!({ "period": { "kind": "month" }, "currency": "EUR" });
    let overview = app.ok("overview", choice);
    let holding = overview["holdings"].as_array().unwrap().iter();
    let holding = holding.last().unwrap();
    assert_eq!(
        (&holding["quantity"], &holding["short"]),
        (&json!("4"), &json!(true))
    );
    let performance = &holding["outcome"]["performance"];
    let short = json!({ "sold": "200", "averagePrice": "50", "buyBackCost": "240", "costs": "3" });
    assert_eq!(performance["short"], short);
    assert_eq!(performance["marketValue"], "-40");
    assert_eq!(performance["investedCapital"], "0");
    assert_eq!(performance["unrealisedPercent"], "-20");

    // The wrong operation names what the account has.
    let refused = |kind: &str, quantity: &str| {
        app.err(
            "save_transaction",
            trade_of(&app, kind, &asset, "2025-03-15", quantity, "50"),
        )["code"]
            .take()
    };
    assert_eq!(refused("buy", "1"), "buy_while_short");
    assert_eq!(refused("sell", "1"), "oversell");
    assert_eq!(refused("buy_back", "5"), "over_buy_back");
    let early = trade_of(&app, "short_sell", &asset, "2025-03-04", "1", "50");
    assert_eq!(
        app.err("save_transaction", early)["code"],
        "short_while_held"
    );

    // A loss of more than everything can be waited for once something was sold short.
    let alert = |percent: &str| {
        json!({ "isNew": true, "alert": {
            "id": AccountId::random().to_string(), "kind": "gain", "side": "below",
            "asset": asset["id"], "threshold": percent, "currency": null, "paused": false,
            "note": null,
        }})
    };
    app.ok("save_alert", alert("150"));
}

#[test]
fn the_demo_computes_every_period_in_both_currencies() {
    let app = App::demo();
    assert_eq!(app.ok("app_info", json!({}))["demo"], true);
    for kind in ["month", "year_to_date", "year", "five_years", "all"] {
        for currency in ["EUR", "USD"] {
            let arguments = json!({ "period": { "kind": kind }, "currency": currency });
            let result = app.ok("overview", arguments);
            assert!(result["portfolio"]["performance"].is_object(), "{result}");
            assert_eq!(result["holdings"].as_array().unwrap().len(), 5);
            let worth = &result["netWorth"]["worth"];
            if currency == "EUR" {
                assert_eq!(worth["manualAssets"], "224000");
                assert_eq!(worth["debts"], "-145700");
            }
            assert!(worth.is_object(), "{result}");
            assert_eq!(result["oldItems"], json!([]));
        }
    }
}

/// The figures of the overview and of the charts of the portfolio, from before returns were named
/// after their period. The assets have random identifiers, so the amounts are added in any order and
/// their last decimals, of 28 digits, can differ. They are also those from before units could be sold
/// short, so what the demo sold short is deleted first, like the fund it buys every month since.
#[test]
fn the_demo_keeps_every_digit() {
    fn figures(value: &Value, found: &mut String) {
        const KNOWN: [&str; 14] = [
            "marketValue",
            "investedCapital",
            "netGain",
            "returnPercent",
            "realisedGain",
            "unrealisedGain",
            "fees",
            "income",
            "incomeTax",
            "averageUnitCost",
            "total",
            "cash",
            "netWorth",
            "date",
        ];
        match value {
            Value::Array(items) => items.iter().for_each(|item| figures(item, found)),
            Value::Object(fields) => {
                for (key, value) in fields {
                    if KNOWN.contains(&key.as_str()) && (value.is_string() || value.is_null()) {
                        let text = value.as_str().unwrap_or("-");
                        let exact = text.parse::<Decimal>();
                        let text = exact.map_or(text.to_owned(), |number| {
                            number.round_dp(15).normalize().to_string()
                        });
                        *found += &format!("{key} {text} ");
                    } else {
                        figures(value, found);
                    }
                }
            }
            _ => {}
        }
    }
    let app = App::demo();
    for (list, delete) in [
        ("transactions", "delete_transaction"),
        ("incomes", "delete_income"),
    ] {
        let mut entries = app.ok(list, json!({}));
        // The buy back before the sale.
        let entries = entries.as_array_mut().unwrap().iter().rev();
        const SHORT: [&str; 4] = ["short_sell", "buy_back", "borrow_fee", "owed_dividend"];
        let is_new = |entry: &&Value| {
            let kind = entry["kind"].as_str().unwrap();
            SHORT.contains(&kind) || (kind == "buy" && entry["date"].as_str() > Some("2024-03-31"))
        };
        for entry in entries.filter(is_new) {
            app.ok(delete, json!({ "id": entry["id"] }));
        }
    }
    let mut found = String::new();
    for kind in ["month", "year_to_date", "year", "five_years", "all"] {
        for currency in ["EUR", "USD"] {
            let choice = json!({ "period": { "kind": kind }, "currency": currency });
            for command in ["overview", "evolution", "net_worth_evolution"] {
                figures(&app.ok(command, choice.clone()), &mut found);
            }
        }
    }
    let digest = found
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |digest, byte| {
            (digest ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    assert_eq!((found.len(), digest), (399_982, 8_703_222_813_641_298_476));
}

#[test]
fn an_evolution_ends_with_the_figures_of_the_overview() {
    let app = App::demo();
    for kind in ["month", "year_to_date", "year", "five_years", "all"] {
        for currency in ["EUR", "USD"] {
            let filters = json!({ "period": { "kind": kind }, "currency": currency });
            let overview = app.ok("overview", filters.clone());
            let evolution = |account: &Value, asset: &Value| {
                let mut arguments = filters.clone();
                arguments["account"] = account.clone();
                arguments["asset"] = asset.clone();
                app.ok("evolution", arguments)
            };
            let check = |evolution: Value, outcome: &Value| {
                let points = evolution["points"].as_array().unwrap();
                assert_eq!(points[0]["date"], overview["start"]);
                let last = &points[points.len() - 1];
                assert_eq!(last["date"], overview["end"]);
                for (name, figure) in last["value"].as_object().unwrap() {
                    let performance = &outcome["performance"];
                    let expected = match name.as_str() {
                        "soldShort" => &performance["short"]["sold"],
                        name => &performance[name],
                    };
                    assert_eq!(figure, expected, "{kind} {name}");
                }
                assert_eq!(evolution["uncertain"], false);
            };
            let worths = app.ok("net_worth_evolution", filters.clone());
            let last = worths["points"].as_array().unwrap().last().unwrap();
            assert_eq!(last["date"], overview["end"]);
            let total = &overview["netWorth"]["worth"]["total"];
            assert_eq!(last["value"]["netWorth"], *total);
            check(
                evolution(&Value::Null, &Value::Null),
                &overview["portfolio"],
            );
            for account in overview["accounts"].as_array().unwrap() {
                check(
                    evolution(&account["account"], &Value::Null),
                    &account["outcome"],
                );
            }
            for holding in overview["holdings"].as_array().unwrap() {
                let evolution = evolution(&holding["account"], &holding["asset"]);
                check(evolution, &holding["outcome"]);
            }
        }
    }
}

#[test]
fn a_part_of_an_evolution_has_the_figures_of_the_whole() {
    let app = App::demo();
    let filters = json!({ "period": { "kind": "all" }, "currency": "EUR" });
    let asset = app.ok("assets", json!({}))[0]["id"].clone();
    for (command, key) in [("evolution", ""), ("price_evolution", "/prices")] {
        let ask = |visible: Value| {
            let mut arguments = filters.clone();
            arguments["visible"] = visible;
            if command == "price_evolution" {
                arguments["asset"] = asset.clone();
            }
            app.ok(command, arguments).pointer(key).unwrap().clone()
        };
        let whole = ask(Value::Null);
        assert!(whole["step"].as_i64().unwrap() > 1);
        let points = whole["points"].as_array().unwrap();
        let (first, last) = (&points[100], &points[120]);
        let part = ask(json!({ "start": first["date"], "end": last["date"] }));
        assert_eq!(part["step"], 1);
        let days = part["points"].as_array().unwrap();
        assert_eq!((&days[0], days.last().unwrap()), (first, last));
        assert!(points[100..=120].iter().all(|point| days.contains(point)));
        assert_eq!(part["old"], whole["old"]);
    }
    let mut wrong = filters;
    wrong["visible"] = json!({ "start": "2025-02-01", "end": "2025-01-01" });
    assert_eq!(app.err("evolution", wrong)["code"], "invalid_period");
}

#[test]
fn an_evolution_has_gaps_where_a_price_is_missing() {
    let app = App::with_holding();
    let asset = app.ok("assets", json!({}))[0].clone();
    trade(&app, "buy", &asset, "2025-03-29", "10", "20");
    set_price(&app, &asset, "2025-03-31", "25");
    let period = json!({ "period": { "kind": "all" }, "currency": "EUR" });
    let expected = json!({
        "step": 1,
        "points": [
            { "date": "2025-03-29", "value": null },
            { "date": "2025-03-30", "value": null },
            { "date": "2025-03-31", "value": {
                "marketValue": "250", "investedCapital": "200",
                "netGain": "49", "returnPercent": "24.5",
                "soldShort": "0",
            } },
        ],
        "uncertain": false,
        "old": [],
        "oldRates": [],
        "oldOpening": [],
    });
    assert_eq!(app.ok("evolution", period), expected);

    let period = json!({ "asset": asset["id"], "period": { "kind": "all" } });
    let evolution = app.ok("price_evolution", period);
    assert_eq!(evolution["prices"]["points"][1]["value"], Value::Null);
    assert_eq!(evolution["prices"]["points"][2]["value"], "25");
    let trades = json!([
        {
            "date": "2025-03-29", "time": null, "kind": "buy", "quantity": "10",
            "unitPrice": "20", "entered": null,
        },
    ]);
    assert_eq!(evolution["trades"], trades);
    assert_eq!(evolution["adjusted"], false);
}

/// Like in the overview: more than a week before the end of the period.
#[test]
fn a_chart_names_the_assets_with_an_old_price() {
    let app = App::with_holding();
    let other = json!({ "name": "Coin", "symbol": null, "kind": "crypto", "currency": "EUR" });
    app.ok(
        "save_asset",
        json!({ "asset": other, "currencyConfirmed": false }),
    );
    let assets = app.ok("assets", json!({}));
    let assets = assets.as_array().unwrap();
    for (asset, price_date) in assets.iter().zip(["2025-03-23", "2025-03-24"]) {
        trade(&app, "buy", asset, "2025-03-01", "1", "20");
        set_price(&app, asset, price_date, "25");
    }
    let period = json!({ "kind": "all" });
    let whole = json!({ "period": period, "currency": "EUR" });
    let old = json!([{ "asset": assets[0]["id"], "date": "2025-03-23" }]);
    assert_eq!(app.ok("evolution", whole.clone())["old"], old);
    let price = |asset: &Value| {
        let arguments = json!({ "asset": asset["id"], "period": period });
        app.ok("price_evolution", arguments)["prices"]["old"].clone()
    };
    assert_eq!(price(&assets[0]), old);
    assert_eq!(price(&assets[1]), json!([]));
    // Once sold, its price no longer matters to the results.
    trade(&app, "sell", &assets[0], "2025-03-31", "1", "25");
    assert_eq!(app.ok("evolution", whole)["old"], json!([]));
}

/// An asset with an old price has a gap alone, and is named next to a well priced one.
#[test]
fn days_without_a_recent_price_are_told() {
    let app = App::with_holding();
    let other = json!({ "name": "Coin", "symbol": null, "kind": "crypto", "currency": "EUR" });
    let other = json!({ "asset": other, "currencyConfirmed": false });
    app.ok("save_asset", other);
    let assets = app.ok("assets", json!({}));
    let account = &app.ok("accounts", json!({}))[0]["id"];
    for asset in assets.as_array().unwrap() {
        trade(&app, "buy", asset, "2025-03-01", "1", "20");
        set_price(&app, asset, "2025-03-01", "20");
    }
    // The first asset has prices again from the 20th on, and the second one never lacks any.
    let old = &assets[0]["id"];
    for day in 2..=31 {
        let date = format!("2025-03-{day:02}");
        set_price(&app, &assets[1], &date, "21");
        if day >= 20 {
            set_price(&app, &assets[0], &date, "30");
        }
    }
    let ask = |command: &str, asset: Option<&Value>, visible: Option<(&str, &str)>| {
        let visible = visible.map(|(start, end)| json!({ "start": start, "end": end }));
        app.ok(
            command,
            json!({
                "account": asset.map(|_| account), "asset": asset, "currency": "EUR",
                "period": { "kind": "all" }, "visible": visible,
            }),
        )
    };
    let capital = json!({
        "marketValue": null, "investedCapital": "20", "soldShort": "0", "netGain": null,
        "returnPercent": null,
    });
    let part = Some(("2025-03-09", "2025-03-20"));
    for (visible, first, count) in [(None, 1, 31), (part, 9, 12)] {
        let holding = ask("evolution", Some(old), visible);
        let whole = ask("evolution", None, visible);
        let worth = ask("net_worth_evolution", None, visible);
        let mut prices = ask("price_evolution", Some(old), visible);
        let prices = prices["prices"].take();
        assert_eq!(holding["points"].as_array().unwrap().len(), count);
        for index in 0..count {
            // 8 days after the price is more than a week.
            let is_old = (9..20).contains(&(index + first));
            let named = if is_old { json!([old]) } else { json!(null) };
            for series in [&holding, &whole, &worth, &prices] {
                assert_eq!(series["points"][index]["old"], named, "{index}");
            }
            assert_eq!(holding["points"][index]["value"] == capital, is_old);
            assert_eq!(prices["points"][index]["value"].is_null(), is_old);
            let value = &whole["points"][index]["value"];
            assert!(
                value["marketValue"].is_string() && worth["points"][index]["value"].is_object()
            );
        }
        assert_eq!(whole["oldOpening"], json!([]));
    }

    let since = json!({ "kind": "custom", "start": "2025-03-15", "end": "2025-03-31" });
    let since = json!({ "period": since, "currency": "EUR" });
    let result = app.ok("overview", since.clone());
    for holding in result["holdings"].as_array().unwrap() {
        let is_old = holding["asset"] == *old;
        let expected = is_old.then_some("2025-03-01");
        assert_eq!(holding["oldOpening"], json!(expected));
    }
    let opening = json!([{ "asset": old, "date": "2025-03-01" }]);
    assert_eq!(app.ok("evolution", since)["oldOpening"], opening);
}

/// Without an exchange rate there is no value at all, whatever the age of the price: the chart must
/// not blame the price, nor announce dashes.
#[test]
fn a_day_without_a_value_does_not_name_old_prices() {
    let app = App::in_memory();
    let account = json!({ "name": "Broker", "currency": "EUR" });
    app.ok("save_account", json!({ "account": account }));
    let asset = json!({ "name": "Share", "symbol": null, "kind": "stock", "currency": "USD" });
    let asset = json!({ "asset": asset, "currencyConfirmed": false });
    app.ok("save_asset", asset);
    let asset = &app.ok("assets", json!({}))[0];
    trade(&app, "buy", asset, "2025-03-01", "1", "20");
    set_price(&app, asset, "2025-03-01", "20");
    let account = &app.ok("accounts", json!({}))[0]["id"];
    for holding in [false, true] {
        let scope = holding.then_some((account, &asset["id"]));
        let series = app.ok(
            "evolution",
            json!({
                "account": scope.map(|scope| scope.0), "asset": scope.map(|scope| scope.1),
                "currency": "EUR", "period": { "kind": "all" },
            }),
        );
        for point in series["points"].as_array().unwrap() {
            assert_eq!(
                (&point["value"], &point["old"]),
                (&json!(null), &json!(null))
            );
        }
    }
}

#[test]
fn a_purchase_in_the_other_currency_is_placed_with_its_rate() {
    let app = App::with_holding();
    let account = &app.ok("accounts", json!({}))[0]["id"];
    let asset = &app.ok("assets", json!({}))[0]["id"];
    for date in ["2025-03-28", "2025-03-29"] {
        let purchase = json!({
            "account": account, "asset": asset, "kind": "buy", "date": date, "time": "10:30",
            "quantity": "1", "unitPrice": "100", "priceCurrency": "USD",
            "fee": "0", "feeCurrency": "EUR", "note": null,
        });
        app.ok("save_transaction", json!({ "transaction": purchase }));
    }
    let rate = json!({ "date": "2025-03-29", "usdPerEur": "1.0823" });
    app.ok("set_exchange_rate", json!({ "rate": rate }));
    let period = json!({ "asset": asset, "period": { "kind": "all" } });
    let trades = app.ok("price_evolution", period)["trades"].clone();
    let entered = json!({ "price": "100", "currency": "USD" });
    let placed = |index: usize| (&trades[index]["unitPrice"], &trades[index]["entered"]);
    assert_eq!(placed(0), (&Value::Null, &entered));
    // 92.39582...
    assert_eq!(placed(1), (&json!("92.3958"), &entered));
    assert_eq!(trades[1]["time"], "10:30");
}

#[test]
fn a_price_evolution_starts_with_the_first_price_without_transactions() {
    let app = App::with_holding();
    let asset = app.ok("assets", json!({}))[0].clone();
    set_price(&app, &asset, "2025-03-01", "25");
    let period = json!({ "asset": asset["id"], "period": { "kind": "all" } });
    let evolution = app.ok("price_evolution", period);
    assert_eq!(evolution["prices"]["points"][0]["date"], "2025-03-01");
    assert_eq!(evolution["trades"], json!([]));
}
