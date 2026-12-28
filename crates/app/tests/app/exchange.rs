//! Files for a spreadsheet or another application, as the interface uses them.

use std::{fs, os::unix::fs::PermissionsExt, path::Path};

use crate::common::App;
use serde_json::{Value, json};

fn export(app: &App, format: &str) -> Value {
    app.ok(
        "export_data",
        json!({ "title": "Any title", "format": format }),
    )
}

#[test]
fn exports_to_a_private_file() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("chosen");
    let app = App::in_folder(&folder.path().join("data"), Some(file.clone()));
    let account = json!({ "name": "Broker", "currency": "EUR" });
    app.ok("save_account", json!({ "account": account }));

    assert_eq!(export(&app, "csv_fr"), json!(true));
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("\u{feff}date;time;type;account;"));
    let mode = fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    // It replaces the file of this name.
    assert_eq!(export(&app, "json"), json!(true));
    assert!(fs::read_to_string(&file).unwrap().contains("Broker"));

    let unknown = json!({ "title": "", "format": "xls" });
    let error = json!({ "code": "invalid", "field": "kind" });
    assert_eq!(app.err("export_data", unknown), error);
    let cancelled = App::in_folder(&folder.path().join("data"), None);
    assert_eq!(export(&cancelled, "csv"), json!(false));
}

#[test]
fn never_exports_over_the_database() {
    let folder = tempfile::tempdir().unwrap();
    let app = App::in_folder(folder.path(), Some(folder.path().join("portfolio.db")));
    let arguments = json!({ "title": "", "format": "csv" });
    let error = json!({ "code": "file_not_written" });
    assert_eq!(app.err("export_data", arguments), error);
    app.ok("accounts", json!({}));
}

/// An application whose user always chooses a file with this text.
fn importing(folder: &Path, text: &[u8]) -> App {
    let file = folder.join("chosen");
    fs::write(&file, text).unwrap();
    App::in_folder(&folder.join("data"), Some(file))
}

const TITLE: &str = "Any title";

#[test]
fn imports_a_table_as_it_was_shown() {
    let folder = tempfile::tempdir().unwrap();
    let text = "Date;Sens;Titre;Quantit\u{e9};Cours\n02/01/2024;Achat;Fonds;2;10,5\n03/01/2024;Vente;Fonds;5;11\n";
    let app = importing(folder.path(), text.as_bytes());
    let opened = app.ok("open_import", json!({ "title": TITLE }));
    let table = &opened["table"];
    assert_eq!(table["separator"], ";");
    assert_eq!(
        (&table["hasHeader"], &table["rows"]),
        (&json!(true), &json!(2))
    );
    let column = json!({ "name": "Cours", "examples": ["10,5", "11"] });
    assert_eq!(table["columns"][4], column);
    let mut choices = opened["choices"].clone();
    let columns = json!({ "date": 0, "type": 1, "asset": 2, "quantity": 3, "price": 4 });
    assert_eq!(choices["columns"], columns);

    let plan = |choices: &Value| app.ok("plan_import", json!({ "choices": choices }));
    let first = plan(&choices);
    assert_eq!(
        first["untold"],
        json!(["account", "currency", "asset_kind"])
    );
    assert_eq!(first["dates"], "ambiguous");
    assert_eq!(first["counts"], json!({ "refused": 2 }));
    choices["dates"] = json!("day_first");
    choices["currency"] = json!("EUR");
    choices["accountName"] = json!("Broker");
    choices["defaultAssetKind"] = json!("etf");
    let second = plan(&choices);
    assert_eq!(second["counts"], json!({ "add": 1, "refused": 1 }));
    assert_eq!(second["assets"][0]["target"], "new");
    assert_eq!(
        (&second["newAccounts"], &second["newAssets"]),
        (&json!(1), &json!(1))
    );

    let page = |id: &Value, status: Value, start: usize| json!({ "id": id, "status": status, "start": start, "count": 1000 });
    let refused = app.ok("import_rows", page(&second["id"], json!("refused"), 0));
    let refusal = json!({ "cause": "oversell", "field": null });
    assert_eq!(
        (&refused[0]["number"], &refused[0]["refusal"]),
        (&json!(3), &refusal)
    );
    let rows = app.ok("import_rows", page(&second["id"], json!(null), 0));
    let texts = &rows[0]["texts"];
    assert_eq!(
        (&texts["date"], &texts["price"]),
        (&json!("2024-01-02"), &json!("10.5"))
    );
    assert_eq!(
        (&texts["asset"], &texts["account"]),
        (&json!("Fonds"), &json!("Broker"))
    );

    // A row by its line.
    let mut without = choices.clone();
    without["rows"] = json!({ "2": false });
    without["assets"] = json!({ "asset:fonds": "new" });
    assert_eq!(
        plan(&without)["counts"],
        json!({ "left_out": 1, "refused": 1 })
    );
    let second = plan(&choices);

    // Only the plan shown last can be confirmed, once.
    let outdated = json!({ "code": "outdated" });
    assert_eq!(
        app.err("run_import", json!({ "id": first["id"] })),
        outdated
    );
    app.ok("run_import", json!({ "id": second["id"] }));
    assert_eq!(
        app.ok("transactions", json!({})).as_array().unwrap().len(),
        1
    );
    assert_eq!(
        app.err("run_import", json!({ "id": second["id"] })),
        outdated
    );
    let backups = app.ok("automatic_backups", json!({}));
    assert_eq!(backups[0]["reason"], "before-import");
}

#[test]
fn an_import_can_be_read_again_cancelled_or_refused() {
    let folder = tempfile::tempdir().unwrap();
    let app = importing(folder.path(), b"a,b;c\n1,2;3\n");
    app.ok("open_import", json!({ "title": TITLE }));
    let layout = json!({ "separator": ",", "hasHeader": false });
    let read = app.ok("read_import", layout.clone());
    assert_eq!(read["table"]["rows"], 2);
    let column = json!({ "name": "", "examples": ["b;c", "2;3"] });
    assert_eq!(read["table"]["columns"][1], column);
    app.ok("forget_import", json!({}));
    let outdated = json!({ "code": "outdated" });
    assert_eq!(app.err("read_import", layout), outdated);

    let newer = br#"{"format": "portfolio-exchange", "version": 9}"#;
    for (content, error) in [
        (&b"\x00\x01"[..], json!({ "code": "not_a_table" })),
        (newer, json!({ "code": "export_newer" })),
        (
            b"a;b\n1;\"2\n3;4",
            json!({ "code": "malformed_table", "line": 2 }),
        ),
    ] {
        let app = importing(folder.path(), content);
        assert_eq!(app.err("open_import", json!({ "title": TITLE })), error);
    }
    let cancelled = App::in_folder(&folder.path().join("data"), None);
    let nothing = cancelled.ok("open_import", json!({ "title": TITLE }));
    assert_eq!(nothing, json!(null));
}

#[test]
fn the_demo_reads_an_export_of_another_installation() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("chosen");
    let app = App::in_folder(&folder.path().join("data"), Some(file.clone()));
    let account = json!({ "name": "Elsewhere", "currency": "EUR" });
    app.ok("save_account", json!({ "account": account }));
    export(&app, "json");
    let demo = App::demo_choosing(file);
    let opened = demo.ok("open_import", json!({ "title": TITLE }));
    assert_eq!(opened["table"], json!(null));
    let plan = demo.ok("plan_import", json!({ "choices": opened["choices"] }));
    assert_eq!(
        (&plan["counts"], &plan["newAccounts"]),
        (&json!({}), &json!(1))
    );
    demo.ok("run_import", json!({ "id": plan["id"] }));
    let accounts = demo.ok("accounts", json!({}));
    let mut accounts = accounts.as_array().unwrap().iter();
    assert!(accounts.any(|account| account["name"] == "Elsewhere"));
}
