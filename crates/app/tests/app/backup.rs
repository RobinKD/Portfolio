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
    to.app.ok("restore_backup", json!({ "id": 1 }));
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
    app.ok("restore_backup", json!({ "id": 1 }));
    assert_eq!(names(&app), ["Broker"]);

    let list = app.ok("automatic_backups", json!({}));
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["reason"], "before-restore");
    let comparison = app.ok("open_automatic_backup", json!({ "name": list[0]["name"] }));
    assert_eq!(comparison["backup"]["accounts"], 2);
    app.ok("restore_backup", json!({ "id": 2 }));
    assert_eq!(names(&app), ["Broker", "Later"]);

    let error = json!({ "code": "not_found", "entity": "backup" });
    for name in ["../portfolio.db", "/etc/passwd", ""] {
        assert_eq!(
            app.err("open_automatic_backup", json!({ "name": name })),
            error
        );
    }
    // Each restore needs a new confirmation.
    assert_eq!(app.err("restore_backup", json!({ "id": 2 })), error);
    drop(folder);
}

#[test]
fn restores_only_the_backup_that_was_shown() {
    let Fixture { folder, app } = Fixture::new("Broker");
    export(&app);
    let shown = import(&app);
    add_account(&app, "Later");
    export(&app);
    // For example, a slow import whose dialog was closed.
    let latest = import(&app);
    app.err("restore_backup", json!({ "id": shown["id"] }));
    assert_eq!(names(&app), ["Broker", "Later"]);
    app.ok("restore_backup", json!({ "id": latest["id"] }));
    drop(folder);
}

#[test]
fn cancelling_changes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let app = App::in_folder(folder.path(), None);
    assert_eq!(export(&app), json!(false));
    assert_eq!(import(&app), json!(null));
    app.err("restore_backup", json!({ "id": 1 }));

    let fixture = Fixture::new("Broker");
    export(&fixture.app);
    import(&fixture.app);
    fixture.app.ok("forget_backup", json!({}));
    fixture.app.err("restore_backup", json!({ "id": 1 }));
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
    app.err("restore_backup", json!({ "id": 1 }));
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
fn an_export_never_replaces_a_database_in_use() {
    let parent = tempfile::tempdir().unwrap();
    let release = App::in_folder(&parent.path().join("release"), None);
    add_account(&release, "Broker");
    let dev = parent.path().join("dev");
    for target in ["dev/portfolio.db", "release/portfolio.db", "dev/backups/x"] {
        let target = parent.path().join(target);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        let app = App::next_to_release(&dev, Some(target));
        let error = app.err("export_backup", json!({ "title": TITLE }));
        assert_eq!(error, json!({ "code": "file_not_written" }));
    }
    add_account(&release, "Later");
    drop(release);
    let release = App::in_folder(&parent.path().join("release"), None);
    assert_eq!(names(&release), ["Broker", "Later"]);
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
    app.ok("restore_backup", json!({ "id": 1 }));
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
        "other_installation",
    ] {
        let error = app.err(command, json!({ "title": TITLE, "id": 1 }));
        assert_eq!(error, json!({ "code": "demo" }), "{command}");
    }
}

/// What the interface sends for a password.
fn protected(password: &str) -> Value {
    json!({ "title": TITLE, "password": password })
}

#[test]
fn a_password_protects_a_backup() {
    let Fixture { folder, app } = Fixture::new("Broker");
    assert_eq!(app.ok("export_backup", protected("correct horse")), true);
    let content = fs::read(file_of(folder.path())).unwrap();
    assert!(content.starts_with(b"age-encryption.org/v1\n-> scrypt "));
    assert!(!content.windows(6).any(|bytes| bytes == b"Broker"));
    add_account(&app, "Later");

    let code = |code: &str| json!({ "code": code });
    let unlock = |password: &str| app.call("unlock_backup", json!({ "password": password }));
    unlock("correct horse").unwrap_err();
    let import = || app.err("import_backup", json!({ "title": TITLE }));
    assert_eq!(import(), code("password_needed"));
    app.err("restore_backup", json!({ "id": 1 }));
    assert_eq!(unlock("wrong"), Err(code("wrong_password")));
    assert_eq!(unlock(""), Err(code("wrong_password")));
    assert_eq!(unlock("correct horse").unwrap()["backup"]["accounts"], 1);
    app.ok("restore_backup", json!({ "id": 1 }));
    assert_eq!(names(&app), ["Broker"]);

    // Cut short or changed, at the end, in the content and in the header.
    let header = content.windows(5).position(|bytes| bytes == b"\n--- ");
    let mut changed = content.clone();
    changed[header.unwrap() + 10] ^= 1;
    let mut flipped = content.clone();
    flipped[content.len() / 2] ^= 1;
    for damaged in [
        &content[..content.len() - 1],
        &content[..content.len() / 2],
        &changed,
        &flipped,
    ] {
        fs::write(file_of(folder.path()), damaged).unwrap();
        assert_eq!(import(), code("password_needed"));
        assert_eq!(unlock("correct horse"), Err(code("backup_damaged")));
    }
    let temporary = folder.path().join("data/temporary");
    app.ok("forget_backup", json!({}));
    assert_eq!(fs::read_dir(temporary).unwrap().count(), 0);
}

#[test]
fn an_encrypted_file_cannot_exhaust_the_device() {
    let Fixture { folder, app } = Fixture::new("Broker");
    let refused = |header: &str| {
        fs::write(file_of(folder.path()), header).unwrap();
        app.err("import_backup", json!({ "title": TITLE }));
        app.err("unlock_backup", json!({ "password": "any" }))
    };
    let header = |stanza: &str| {
        let (key, mac) = ("A".repeat(43), "A".repeat(43));
        let nonce = "0123456789abcdef";
        format!("age-encryption.org/v1\n-> {stanza}\n{key}\n--- {mac}\n{nonce}")
    };
    let salt = "A".repeat(22);
    let costly = refused(&header(&format!("scrypt {salt} 30")));
    assert_eq!(costly, json!({ "code": "backup_too_costly" }));
    let for_a_key = refused(&header(&format!("X25519 {}", "A".repeat(43))));
    assert_eq!(for_a_key, json!({ "code": "not_a_backup" }));
    let endless = refused(&header(&"-> a\n\n".repeat(100_000)));
    assert_eq!(endless, json!({ "code": "backup_damaged" }));
}

/// Name, content and modification time of every file of a folder.
fn state(folder: &Path) -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
    let entries = fs::read_dir(folder).unwrap().map(|entry| {
        let path = entry.unwrap().path();
        let modified = fs::metadata(&path).unwrap().modified().unwrap();
        (path.clone(), fs::read(path).unwrap(), modified)
    });
    let mut files: Vec<_> = entries.collect();
    files.sort();
    files
}

#[test]
fn copies_the_release_without_touching_it() {
    let parent = tempfile::tempdir().unwrap();
    let release_folder = parent.path().join("release");
    let app = App::next_to_release(&parent.path().join("dev"), None);
    add_account(&app, "Replaced");
    assert_eq!(app.ok("other_installation", json!({})), json!(null));
    let missing = json!({ "code": "not_found", "entity": "backup" });
    assert_eq!(app.err("open_other_installation", json!({})), missing);
    assert!(!release_folder.exists());

    // The release is running, and in the middle of a change.
    let release = App::in_folder(&release_folder, None);
    add_account(&release, "Broker");
    let database = release_folder.join("portfolio.db");
    let mut connection = rusqlite::Connection::open(&database).unwrap();
    let change = connection.transaction().unwrap();
    change
        .execute("UPDATE account SET name = 'Unfinished'", [])
        .unwrap();
    let before = state(&release_folder);
    assert_eq!(app.ok("other_installation", json!({})), "Release");
    let comparison = app.ok("open_other_installation", json!({}));
    assert_eq!(comparison["backup"]["accounts"], 1);
    app.ok("restore_backup", json!({ "id": 1 }));
    assert_eq!(names(&app), ["Broker"]);
    assert_eq!(state(&release_folder), before);
    drop(change);
    // It can go on, and the copy has its own life.
    add_account(&release, "Later");
    assert_eq!(names(&app), ["Broker"]);

    let list = app.ok("automatic_backups", json!({}));
    assert_eq!(list.as_array().unwrap().len(), 1);
}

#[test]
fn a_release_with_a_newer_format_is_left_alone() {
    let parent = tempfile::tempdir().unwrap();
    let release_folder = parent.path().join("release");
    drop(App::in_folder(&release_folder, None));
    let connection = rusqlite::Connection::open(release_folder.join("portfolio.db")).unwrap();
    connection.pragma_update(None, "user_version", 999).unwrap();
    drop(connection);
    let before = state(&release_folder);
    let app = App::next_to_release(&parent.path().join("dev"), None);
    let error = app.err("open_other_installation", json!({}));
    assert_eq!(error, json!({ "code": "backup_newer" }));
    assert_eq!(state(&release_folder), before);
}

#[test]
fn a_release_killed_during_a_change_repairs_its_own_data() {
    let parent = tempfile::tempdir().unwrap();
    let running = parent.path().join("running");
    add_account(&App::in_folder(&running, None), "Broker");
    let mut connection = rusqlite::Connection::open(running.join("portfolio.db")).unwrap();
    // Without a cache, the change is in the file before it is complete.
    connection.pragma_update(None, "cache_size", 0).unwrap();
    let change = connection.transaction().unwrap();
    let long = "Unfinished".repeat(10_000);
    change
        .execute("UPDATE account SET name = ?1", [long])
        .unwrap();
    // What a kill at this moment leaves.
    let killed = parent.path().join("release");
    fs::create_dir(&killed).unwrap();
    for name in ["portfolio.db", "portfolio.db-journal"] {
        fs::copy(running.join(name), killed.join(name)).unwrap();
    }
    let before = state(&killed);

    let app = App::next_to_release(&parent.path().join("dev"), None);
    let error = app.err("open_other_installation", json!({}));
    assert_eq!(error, json!({ "code": "other_interrupted" }));
    assert_eq!(state(&killed), before);
    assert_eq!(names(&App::in_folder(&killed, None)), ["Broker"]);
    app.ok("open_other_installation", json!({}));
}
