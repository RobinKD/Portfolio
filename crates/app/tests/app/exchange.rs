//! Files for a spreadsheet or another application, as the interface uses them.

use std::{fs, os::unix::fs::PermissionsExt};

use crate::common::App;
use serde_json::json;

fn export(app: &App, format: &str) -> serde_json::Value {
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
