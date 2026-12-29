//! Tags, and the notes of accounts and assets, as the interface uses them.

use serde_json::{Value, json};

use crate::common::{App, id_of};

const RISK: &str = "00000000-0000-4000-8000-0000000000a1";
const HOME: &str = "00000000-0000-4000-8000-0000000000a2";

fn tag(id: &str, name: &str, is_new: bool) -> Value {
    json!({ "tag": { "id": id, "name": name }, "isNew": is_new })
}

#[test]
fn tags_are_created_renamed_joined_and_deleted() {
    let app = App::demo();
    let asset = app.ok("assets", json!({}))[0]["id"].clone();
    let trade = app.ok("transactions", json!({}))[0]["id"].clone();
    let income = app.ok("incomes", json!({}))[0]["id"].clone();
    app.ok("save_tag", tag(RISK, " risk ", true));
    // Sent again after an answer that was lost.
    app.ok("save_tag", tag(RISK, "risk", true));
    app.ok("save_tag", tag(HOME, "Home", true));
    app.ok("save_tag", tag(RISK, "Risk", false));
    let code = |tag: Value| app.err("save_tag", tag)["code"].clone();
    assert_eq!(code(tag(RISK, "HOME", false)), "tag_name_taken");
    assert_eq!(code(tag(HOME, "a;b", false)), "invalid_tag");
    assert_eq!(code(tag(HOME, " ", false)), "empty_name");
    assert_eq!(code(tag(HOME, "Other", true)), "id_taken");

    for (kind, id, tags) in [
        ("asset", &asset, json!([RISK, HOME])),
        ("transaction", &trade, json!([RISK])),
        ("income", &income, json!([RISK])),
    ] {
        app.ok(
            "set_tags",
            json!({ "kind": kind, "id": id, "known": [], "tags": tags }),
        );
    }
    let used = |id: &str, name: &str, count: [usize; 3]| {
        json!({
            "id": id, "name": name,
            "assets": count[0], "transactions": count[1], "incomes": count[2],
        })
    };
    let expected = json!([used(HOME, "Home", [1, 0, 0]), used(RISK, "Risk", [1, 1, 1])]);
    assert_eq!(app.ok("tags", json!({})), expected);
    let found = app.ok("record_tags", json!({}));
    assert_eq!(
        found["assets"][id_of(&json!({ "id": asset }))],
        json!([HOME, RISK])
    );
    assert_eq!(
        found["transactions"][trade.as_str().unwrap()],
        json!([RISK])
    );
    assert_eq!(found["incomes"][income.as_str().unwrap()], json!([RISK]));

    app.ok("join_tags", json!({ "from": HOME, "into": RISK }));
    assert_eq!(
        app.ok("tags", json!({})),
        json!([used(RISK, "Risk", [1, 1, 1])])
    );
    let missing = json!({ "code": "not_found", "entity": "tag" });
    assert_eq!(app.err("delete_tag", json!({ "id": HOME })), missing);
    app.ok("delete_tag", json!({ "id": RISK }));
    assert_eq!(app.ok("tags", json!({})), json!([]));
}

#[test]
fn accounts_and_assets_have_a_note() {
    let app = App::with_holding();
    let ids = ["account", "asset"].map(|kind| {
        let id = app.ok(&format!("{kind}s"), json!({}))[0]["id"].clone();
        let note = json!({ "kind": kind, "id": id, "note": format!(" Note of the {kind} ") });
        app.ok("set_note", note);
        id.as_str().unwrap().to_owned()
    });
    let expected = json!({
        "accounts": { &ids[0]: "Note of the account" }, "assets": { &ids[1]: "Note of the asset" },
    });
    assert_eq!(app.ok("notes", json!({})), expected);
    let long = json!({ "kind": "asset", "id": ids[1], "note": "x".repeat(2_001) });
    assert_eq!(app.err("set_note", long)["code"], "note_too_long");
    app.ok(
        "set_note",
        json!({ "kind": "asset", "id": ids[1], "note": "" }),
    );
    assert_eq!(app.ok("notes", json!({}))["assets"], json!({}));
}

#[test]
fn the_allocation_has_the_tags_of_the_assets() {
    let app = App::demo();
    let request = json!({ "base": "holdings", "account": null, "currency": "EUR" });
    let whole = app.ok("allocation", request.clone());
    assert_eq!(whole["tag"][0]["kind"], "untagged");
    assert_eq!(whole["tag"][0]["value"], whole["total"]);
    let first = &whole["asset"]["all"][0];
    app.ok("save_tag", tag(RISK, "Risk", true));
    app.ok(
        "set_tags",
        json!({ "kind": "asset", "id": first["id"], "known": [], "tags": [RISK] }),
    );
    let tagged = app.ok("allocation", request)["tag"].clone();
    let risk = tagged
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["kind"] == "tag")
        .unwrap();
    assert_eq!(
        (&risk["id"], &risk["share"]),
        (&json!(RISK), &first["share"])
    );
}
