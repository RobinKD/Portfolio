//! Merging a backup, and what a merge can leave.

use std::path::Path;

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

    // The sale can be corrected from the error, without any other change.
    let correction = json!({ "kind": "correct", "account": broker, "asset": asset });
    let arguments = json!({ "change": correction, "quantities": [] });
    let blockers = app.ok("blockers", arguments);
    assert_eq!(blockers["sales"][0]["sale"]["quantity"], "3");
    assert_eq!(blockers["sales"][0]["sale"]["date"], "2025-03-04");
    assert_eq!(blockers["sales"].as_array().unwrap().len(), 1);

    // One correction each, and all is as before.
    let id = |id: &str| json!({ "id": format!("00000000-0000-4000-8000-0000000000{id}") });
    app.ok("delete_cash", id("21"));
    app.ok("delete_transaction", id("13"));
    let overview = app.ok("overview", all);
    assert_eq!(overview["portfolio"]["performance"]["marketValue"], "40");
    assert_eq!(overview["netWorth"]["worth"]["total"], "62");
}

/// Two installations next to each other, which start with the same portfolio.
fn pair(folder: &Path) -> (App, App) {
    let release = App::in_folder(&folder.join("release"), None);
    let account = json!({ "name": "Broker", "currency": "EUR" });
    save(&release, "account", "01", account);
    let own = App::next_to_release(&folder.join("own"), Some(folder.join("chosen")));
    let id = own.ok("open_other_installation", json!({}))["id"].clone();
    own.ok("restore_backup", json!({ "id": id }));
    (release, own)
}

fn accounts(app: &App) -> Value {
    app.ok("accounts", json!({}))
}

fn rename(app: &App, name: &str) {
    let account = json!({ "id": id_of(&accounts(app)[0]), "name": name, "currency": "EUR" });
    app.ok(
        "save_account",
        json!({ "account": account, "isNew": false }),
    );
}

#[test]
fn merges_the_data_of_the_other_installation() {
    let folder = tempdir().unwrap();
    let (release, own) = pair(folder.path());
    save(
        &own,
        "account",
        "02",
        json!({ "name": "Own", "currency": "EUR" }),
    );
    save(
        &release,
        "account",
        "03",
        json!({ "name": "Theirs", "currency": "USD" }),
    );
    rename(&release, "Renamed");

    let id = own.ok("open_other_installation", json!({}))["id"].clone();
    let id = json!({ "id": id });
    let preview = own.ok("preview_merge", id.clone());
    let expected = json!({
        "counts": [
            { "kind": "account", "effect": "added", "count": 1 },
            { "kind": "account", "effect": "replaced", "count": 1 },
        ],
        "changes": 1, "page": 20, "problems": [], "lookalikes": [], "ahead": null,
    });
    assert_eq!(preview, expected);
    let page = json!({ "id": id["id"], "start": 0 });
    let changes = own.ok("merge_changes", page.clone());
    let broker = |name: &str| json!({ "id": id_of(&accounts(&release)[0]), "name": name, "currency": "EUR" });
    let expected = json!([{
        "kind": "account", "effect": "replaced", "old": broker("Broker"), "new": broker("Renamed"),
        "names": [], "currency": null,
    }]);
    assert_eq!(changes, expected);
    // Nothing happens before the confirmation.
    assert_eq!(accounts(&own).as_array().unwrap().len(), 2);

    assert_eq!(own.ok("merge_backup", id.clone()), preview);
    assert_eq!(own.ok("merge_changes", page), changes);
    let names: Vec<_> = accounts(&own)
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["name"].clone())
        .collect();
    assert_eq!(names, ["Own", "Renamed", "Theirs"]);
    let automatic = own.ok("automatic_backups", json!({}));
    assert_eq!(automatic[0]["reason"], "before-merge");
    // The release has not changed.
    assert_eq!(accounts(&release).as_array().unwrap().len(), 2);

    // Once only, and never without a preview.
    let missing = json!({ "code": "not_found", "entity": "backup" });
    assert_eq!(own.err("merge_backup", id), missing);
    let id = json!({ "id": own.ok("open_other_installation", json!({}))["id"] });
    assert_eq!(own.err("merge_backup", id.clone()), missing);
    assert_eq!(own.ok("preview_merge", id.clone())["counts"], json!([]));
    own.ok("forget_backup", json!({}));
    assert_eq!(own.err("preview_merge", id), missing);
}

#[test]
fn merges_a_file_and_says_what_to_check() {
    let folder = tempdir().unwrap();
    let from = App::in_folder(
        &folder.path().join("from"),
        Some(folder.path().join("chosen")),
    );
    let to = App::in_folder(
        &folder.path().join("to"),
        Some(folder.path().join("chosen")),
    );
    // Started apart.
    save(
        &from,
        "account",
        "01",
        json!({ "name": "Broker", "currency": "EUR" }),
    );
    save(
        &to,
        "account",
        "02",
        json!({ "name": "broker", "currency": "EUR" }),
    );
    from.ok(
        "export_backup",
        json!({ "title": "", "password": "secret" }),
    );
    let locked = to.err("import_backup", json!({ "title": "" }));
    assert_eq!(locked["code"], "password_needed");
    let id = to.ok("unlock_backup", json!({ "password": "secret" }))["id"].clone();
    let preview = to.ok("preview_merge", json!({ "id": id }));
    assert_eq!(
        preview["lookalikes"],
        json!([{ "kind": "account", "name": "broker" }])
    );
    to.ok("merge_backup", json!({ "id": id }));
    assert_eq!(accounts(&to).as_array().unwrap().len(), 2);
}

/// Tags and notes are written as another device leaves them.
#[test]
fn merges_tags_and_notes() {
    let folder = tempdir().unwrap();
    let (release, own) = pair(folder.path());
    let broker = accounts(&own)[0]["id"].clone();
    let write = |app: &str, tag: &str, name: &str| {
        let db = Connection::open(folder.path().join(app).join("portfolio.db")).unwrap();
        let at = format!("2024-01-0{tag}T00:00:00.000000Z");
        db.execute_batch(&format!(
            "INSERT INTO tag VALUES ('00000000-0000-4000-8000-00000000000{tag}', '{name}', NULL, '{at}', NULL);
             INSERT INTO account_note VALUES ('{}', '{name}', '{at}', NULL);",
            broker.as_str().unwrap(),
        ))
        .unwrap();
    };
    write("own", "1", "risk");
    write("release", "2", "Risk");
    drop(release);
    let id = own.ok("open_other_installation", json!({}))["id"].clone();
    let merge = own.ok("preview_merge", json!({ "id": id }));
    assert_eq!(merge["lookalikes"][0]["kind"], "tag");
    assert_eq!(merge["counts"][0]["kind"], "tag");
    let changes = own.ok("merge_changes", json!({ "id": id, "start": 0 }));
    let expected = json!([{
        "kind": "note", "effect": "replaced", "old": { "note": "risk" }, "new": { "note": "Risk" },
        "names": ["Broker"], "currency": null,
    }]);
    assert_eq!(changes, expected);
}

#[test]
fn a_file_with_times_no_clock_gives_is_damaged() {
    let folder = tempdir().unwrap();
    let (release, own) = pair(folder.path());
    drop(release);
    let db = Connection::open(folder.path().join("release/portfolio.db")).unwrap();
    db.execute(
        "UPDATE account SET updated_at = '9999-01-01T00:00:00.000000Z'",
        [],
    )
    .unwrap();
    drop(db);
    let error = own.err("open_other_installation", json!({}));
    assert_eq!(error, json!({ "code": "backup_damaged" }));
}
