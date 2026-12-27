//! The database file: its access rights, and files that cannot be opened.

use std::{fs, os::unix::fs::PermissionsExt, path::Path};

use crate::common::App;
use portfolio_app::{ApiError, open_store};
use serde_json::json;

const FILE_NAME: &str = "portfolio.db";

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn creates_a_private_folder_and_file() {
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("new/app");
    let app = App::new(open_store(&folder));
    app.ok(
        "save_account",
        json!({ "account": { "name": "Broker", "currency": "EUR" } }),
    );
    drop(app);
    assert_eq!(mode(&folder), 0o700);
    assert_eq!(mode(&folder.join(FILE_NAME)), 0o600);

    let reopened = App::new(open_store(&folder));
    assert_eq!(reopened.ok("accounts", json!({}))[0]["name"], "Broker");
}

#[test]
fn makes_an_existing_folder_and_file_private() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join(FILE_NAME);
    fs::write(&file, "").unwrap();
    fs::set_permissions(folder.path(), fs::Permissions::from_mode(0o755)).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
    open_store(folder.path()).unwrap();
    assert_eq!((mode(folder.path()), mode(&file)), (0o700, 0o600));
}

/// Checks the error of every command and that the file keeps its content.
#[track_caller]
fn assert_refused(folder: &Path, code: &str) {
    let file = folder.join(FILE_NAME);
    let before = fs::read(&file).unwrap();
    let app = App::new(open_store(folder));
    assert_eq!(app.err("accounts", json!({})), json!({ "code": code }));
    let account = json!({ "account": { "name": "Broker", "currency": "EUR" } });
    assert_eq!(app.err("save_account", account), json!({ "code": code }));
    assert_eq!(fs::read(&file).unwrap(), before);
}

#[test]
fn leaves_a_newer_file_unchanged() {
    let folder = tempfile::tempdir().unwrap();
    drop(open_store(folder.path()).unwrap());
    let connection = rusqlite::Connection::open(folder.path().join(FILE_NAME)).unwrap();
    connection.pragma_update(None, "user_version", 999).unwrap();
    drop(connection);
    assert_refused(folder.path(), "newer_schema");
}

#[test]
fn leaves_a_file_that_is_not_a_database_unchanged() {
    let folder = tempfile::tempdir().unwrap();
    let text = "This is not a database. ".repeat(100);
    fs::write(folder.path().join(FILE_NAME), text).unwrap();
    assert_refused(folder.path(), "corrupt");
}

#[test]
fn reports_a_folder_that_cannot_be_created() {
    let parent = tempfile::tempdir().unwrap();
    let blocker = parent.path().join("file");
    fs::write(&blocker, "").unwrap();
    let error = open_store(&blocker.join("app")).unwrap_err();
    assert_eq!(error, ApiError::StoreUnavailable);
}
