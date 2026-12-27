//! Export, import and automatic backups, as the interface uses them.

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use crate::common::App;
use serde_json::{Value, json};
use tempfile::TempDir;

const TITLE: &str = "Any title";

struct Fixture {
    folder: TempDir,
    app: App,
}

impl Fixture {
    /// A portfolio with one account of this name, and a user who chooses `file` of the folder.
    fn new(account: &str) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let app = open(folder.path());
        add_account(&app, account);
        Self { folder, app }
    }

    fn file(&self) -> PathBuf {
        file_of(self.folder.path())
    }
}

fn file_of(folder: &Path) -> PathBuf {
    folder.join("chosen file")
}

fn open(folder: &Path) -> App {
    App::in_folder(&folder.join("data"), Some(file_of(folder)))
}

fn add_account(app: &App, name: &str) {
    let account = json!({ "account": { "name": name, "currency": "EUR" } });
    app.ok("save_account", account);
}

fn names(app: &App) -> Vec<String> {
    let accounts = app.ok("accounts", json!({}));
    let names = accounts.as_array().unwrap().iter();
    names
        .map(|account| account["name"].as_str().unwrap().to_owned())
        .collect()
}

fn export(app: &App) -> Value {
    app.ok("export_backup", json!({ "title": TITLE }))
}

fn import(app: &App) -> Value {
    app.ok("import_backup", json!({ "title": TITLE }))
}

#[test]
fn moves_a_portfolio_to_another_installation() {
    let (from, to) = (Fixture::new("Broker"), Fixture::new("Replaced"));
    add_account(&to.app, "Replaced too");
    assert_eq!(export(&from.app), json!(true));
    let mode = fs::metadata(from.file()).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    fs::copy(from.file(), to.file()).unwrap();

    let comparison = import(&to.app);
    assert_eq!(comparison["backup"]["accounts"], 1);
    assert_eq!(comparison["backup"]["transactions"], 0);
    assert!(comparison["backup"]["lastChange"].is_string());
    assert_eq!(comparison["current"]["accounts"], 2);
    // Nothing happens before the confirmation, and the file is no longer needed.
    assert_eq!(names(&to.app).len(), 2);
    fs::remove_file(to.file()).unwrap();
    to.app.ok("restore_backup", json!({}));
    assert_eq!(names(&to.app), ["Broker"]);
    // The open portfolio is the one in the file.
    add_account(&to.app, "Later");
    let Fixture { folder, app } = to;
    drop(app);
    assert_eq!(names(&open(folder.path())), ["Broker", "Later"]);
}

#[test]
fn undoes_a_restore_with_the_automatic_backup() {
    let Fixture { folder, app } = Fixture::new("Broker");
    assert_eq!(app.ok("automatic_backups", json!({})), json!([]));
    export(&app);
    add_account(&app, "Later");
    import(&app);
    app.ok("restore_backup", json!({}));
    assert_eq!(names(&app), ["Broker"]);

    let list = app.ok("automatic_backups", json!({}));
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["reason"], "before-restore");
    let comparison = app.ok("open_automatic_backup", json!({ "name": list[0]["name"] }));
    assert_eq!(comparison["backup"]["accounts"], 2);
    app.ok("restore_backup", json!({}));
    assert_eq!(names(&app), ["Broker", "Later"]);

    let error = json!({ "code": "not_found", "entity": "backup" });
    for name in ["../portfolio.db", "/etc/passwd", ""] {
        assert_eq!(
            app.err("open_automatic_backup", json!({ "name": name })),
            error
        );
    }
    // Each restore needs a new confirmation.
    assert_eq!(app.err("restore_backup", json!({})), error);
    drop(folder);
}

#[test]
fn cancelling_changes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let app = App::in_folder(folder.path(), None);
    assert_eq!(export(&app), json!(false));
    assert_eq!(import(&app), json!(null));
    app.err("restore_backup", json!({}));

    let fixture = Fixture::new("Broker");
    export(&fixture.app);
    import(&fixture.app);
    fixture.app.ok("forget_backup", json!({}));
    fixture.app.err("restore_backup", json!({}));
    let temporary = fixture.folder.path().join("data/temporary");
    assert_eq!(fs::read_dir(temporary).unwrap().count(), 0);
}

#[test]
fn explains_why_a_file_is_refused() {
    let Fixture { folder, app } = Fixture::new("Broker");
    let file = file_of(folder.path());
    let refused = || app.err("import_backup", json!({ "title": TITLE }));
    assert_eq!(refused(), json!({ "code": "file_unreadable" }));
    fs::create_dir(&file).unwrap();
    assert_eq!(refused(), json!({ "code": "file_unreadable" }));
    fs::remove_dir(&file).unwrap();
    fs::write(&file, "A letter").unwrap();
    assert_eq!(refused(), json!({ "code": "not_a_backup" }));

    export(&app);
    let change = |sql: &str| {
        let connection = rusqlite::Connection::open(&file).unwrap();
        connection.execute_batch(sql).unwrap();
    };
    change("UPDATE account SET currency = 'XXX'");
    assert_eq!(refused(), json!({ "code": "backup_damaged" }));
    change("PRAGMA user_version = 999");
    assert_eq!(refused(), json!({ "code": "backup_newer" }));
    export(&app);
    let content = fs::read(&file).unwrap();
    fs::write(&file, &content[..content.len() - 4096]).unwrap();
    assert_eq!(refused(), json!({ "code": "backup_damaged" }));

    // None of these can be restored by mistake.
    app.err("restore_backup", json!({}));
    assert_eq!(names(&app), ["Broker"]);
}

#[test]
fn a_file_that_cannot_be_written_is_reported() {
    let folder = tempfile::tempdir().unwrap();
    let app = App::in_folder(folder.path(), Some(folder.path().join("missing/file")));
    assert_eq!(
        app.err("export_backup", json!({ "title": TITLE })),
        json!({ "code": "file_not_written" })
    );
}

#[test]
fn restores_a_portfolio_that_cannot_be_opened() {
    let source = Fixture::new("Broker");
    export(&source.app);
    let folder = tempfile::tempdir().unwrap();
    let data = folder.path().join("data");
    fs::create_dir(&data).unwrap();
    // As a killed application left it.
    fs::create_dir(data.join("temporary")).unwrap();
    fs::write(data.join("temporary/copy"), "private").unwrap();
    fs::write(data.join("portfolio.db"), "damaged".repeat(100)).unwrap();
    fs::copy(source.file(), file_of(folder.path())).unwrap();

    let app = open(folder.path());
    assert!(!data.join("temporary").exists());
    assert_eq!(app.err("accounts", json!({})), json!({ "code": "corrupt" }));
    let error = app.err("export_backup", json!({ "title": TITLE }));
    assert_eq!(error, json!({ "code": "corrupt" }));
    assert_eq!(app.ok("automatic_backups", json!({})), json!([]));
    assert_eq!(import(&app)["current"], json!(null));
    app.ok("restore_backup", json!({}));
    assert_eq!(names(&app), ["Broker"]);
}

#[test]
fn the_demo_neither_exports_nor_imports() {
    let app = App::demo();
    for command in [
        "export_backup",
        "import_backup",
        "automatic_backups",
        "restore_backup",
    ] {
        let error = app.err(command, json!({ "title": TITLE }));
        assert_eq!(error, json!({ "code": "demo" }), "{command}");
    }
}
