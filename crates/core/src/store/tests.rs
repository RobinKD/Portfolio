//! Failures and kills between the steps of a restore or an upgrade, and upgrades to a schema that
//! does not exist yet.

use std::{
    env, fs,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

use super::*;
use crate::{
    AutomaticBackup,
    domain::Name,
    exchange::{Choices, ImportFile, Layout},
    fault::tests::{Fault, plan},
};

const NOW: Timestamp = Timestamp::UNIX_EPOCH;
const NEXT: Migrations = Migrations::new(NEXT_SQL);
const NEXT_SQL: &[&str] = &[
    include_str!("../schema.sql"),
    include_str!("../schema_2.sql"),
    include_str!("../schema_3.sql"),
    include_str!("../schema_4.sql"),
    include_str!("../schema_5.sql"),
    include_str!("../schema_6.sql"),
    include_str!("../schema_7.sql"),
    include_str!("../schema_8.sql"),
    "UPDATE account SET name = name || ' (upgraded)'; CREATE TABLE next (id TEXT) STRICT;",
];
const KILL_FOLDER: &str = "PORTFOLIO_TEST_KILL_FOLDER";
const KILL_STEP: &str = "PORTFOLIO_TEST_KILL_STEP";

fn clock() -> Clock {
    Box::new(|| NOW)
}

/// Creates a portfolio with this many accounts, all with the same name.
fn create(path: &Path, name: &str, accounts: usize) {
    let mut store = Store::open(path, clock()).unwrap();
    let transaction = store.connection.transaction().unwrap();
    for _ in 0..accounts {
        let account = Account {
            id: AccountId::random(),
            name: Name::new(name).unwrap(),
            currency: Currency::Eur,
        };
        insert(&transaction, &account, &stamp(NOW)).unwrap();
    }
    transaction.commit().unwrap();
}

fn names(store: &Store) -> Vec<String> {
    let accounts = store.accounts().unwrap();
    accounts
        .iter()
        .map(|a| a.name.as_str().to_owned())
        .collect()
}

fn names_in(path: &Path) -> Vec<String> {
    names(&Store::open(path, clock()).unwrap())
}

fn read(path: &Path) -> Backup {
    let workspace = path.parent().unwrap();
    Backup::read(fs::File::open(path).unwrap(), workspace).unwrap()
}

fn automatic(path: &Path) -> Vec<AutomaticBackup> {
    AutomaticBackups::of(path).list().unwrap()
}

/// Runs in a process of its own, started by the tests below: restores `new.db` until it is killed.
#[test]
#[ignore = "killed by other tests"]
fn restore_until_killed() {
    let Some(folder) = env::var_os(KILL_FOLDER) else {
        return;
    };
    let folder = Path::new(&folder);
    let step = env::var(KILL_STEP).unwrap();
    plan(Some(Fault::Kill(String::leak(step))));
    let backups = [read(&folder.join("new.db")), read(&folder.join("old.db"))];
    fs::write(folder.join("ready"), "").unwrap();
    for backup in backups.iter().cycle() {
        Store::restore(&folder.join("live.db"), backup, clock()).unwrap();
    }
}

fn restore_in_another_process(folder: &Path, step: &str) -> std::process::Child {
    run_in_another_process("store::tests::restore_until_killed", folder, step)
}

fn run_in_another_process(test: &str, folder: &Path, step: &str) -> std::process::Child {
    Command::new(env::current_exe().unwrap())
        .args(["--exact", test, "--include-ignored"])
        .env(KILL_FOLDER, folder)
        .env(KILL_STEP, step)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

#[test]
fn a_failure_or_kill_at_any_step_leaves_one_whole_portfolio() {
    const DAMAGED: [u8; 2000] = [b'x'; 2000];
    // With the file before, and the name in the portfolio after. Without a name, the unreadable
    // file is as it was.
    for (step, damaged, expected) in [
        ("backed up", false, Some("Old")),
        ("rows replaced", false, Some("Old")),
        ("committed", false, Some("New")),
        ("set aside", true, None),
        ("journal removed", true, None),
        ("file replaced", true, Some("New")),
    ] {
        for kill in [false, true] {
            let folder = tempfile::tempdir().unwrap();
            let live = folder.path().join("live.db");
            let new = folder.path().join("new.db");
            create(&folder.path().join("old.db"), "Old", 1);
            create(&new, "New", 1);
            if damaged {
                fs::write(&live, DAMAGED).unwrap();
            } else {
                create(&live, "Old", 1);
            }
            if kill {
                let mut process = restore_in_another_process(folder.path(), step);
                assert!(!process.wait().unwrap().success());
                assert!(folder.path().join("ready").exists(), "{step}");
            } else {
                plan(Some(Fault::Fail(step)));
                Store::restore(&live, &read(&new), clock()).unwrap_err();
                plan(None);
                // A backup of a restore that did not happen has no use.
                let backups = usize::from(step == "committed");
                assert_eq!(automatic(&live).len(), backups, "{step}");
            }
            match expected {
                Some(name) => assert_eq!(names_in(&live), [name], "{step}"),
                None => assert_eq!(fs::read(&live).unwrap(), DAMAGED, "{step}"),
            }
            let store = Store::restore(&live, &read(&new), clock()).unwrap();
            assert_eq!(names(&store), ["New"], "{step}");
        }
    }
}

/// Runs in a process of its own, started by the test below: imports until it is killed.
#[test]
#[ignore = "killed by another test"]
fn import_until_killed() {
    let Some(folder) = env::var_os(KILL_FOLDER) else {
        return;
    };
    let step = env::var(KILL_STEP).unwrap();
    plan(Some(Fault::Kill(String::leak(step))));
    import_one_account(&Path::new(&folder).join("live.db")).unwrap();
}

fn import_one_account(path: &Path) -> Result<()> {
    let file = r#"{"format": "portfolio-exchange", "version": 1, "events": [], "assets": [],
        "accounts": [{"account": "New", "account_currency": "EUR"}]}"#;
    let file = ImportFile::read(file.as_bytes(), Layout::default())?;
    let mut store = Store::open(path, clock())?;
    let plan = store.plan_import(&file, &Choices::default())?;
    store.import(&plan)
}

#[test]
fn a_failed_or_killed_import_adds_nothing() {
    for step in ["import backed up", "import written"] {
        let folder = tempfile::tempdir().unwrap();
        let live = folder.path().join("live.db");
        create(&live, "Old", 1);
        plan(Some(Fault::Fail(step)));
        import_one_account(&live).unwrap_err();
        plan(None);
        assert_eq!(names_in(&live), ["Old"], "{step}");
        assert!(automatic(&live).is_empty(), "{step}");

        let test = "store::tests::import_until_killed";
        let mut process = run_in_another_process(test, folder.path(), step);
        assert!(!process.wait().unwrap().success());
        assert_eq!(names_in(&live), ["Old"], "{step}");
        // Made before the kill, it is whole.
        let backup = automatic(&live).pop().unwrap();
        let backup = AutomaticBackups::of(&live).open(&backup.name()).unwrap();
        let backup = Backup::read(backup, folder.path()).unwrap();
        import_one_account(&live).unwrap();
        assert_eq!(names_in(&live), ["New", "Old"], "{step}");
        let store = Store::restore(&live, &backup, clock()).unwrap();
        assert_eq!(names(&store), ["Old"], "{step}");
    }
}

#[test]
fn a_kill_at_any_moment_leaves_one_whole_portfolio() {
    let folder = tempfile::tempdir().unwrap();
    let live = folder.path().join("live.db");
    // Large enough for SQLite to write to the file at several moments.
    create(&live, "Old", 3000);
    create(&folder.path().join("old.db"), "Old", 3000);
    create(&folder.path().join("new.db"), "New", 2000);
    for delay in (0..120).step_by(12) {
        let _ = fs::remove_file(folder.path().join("ready"));
        let mut process = restore_in_another_process(folder.path(), "none");
        while !folder.path().join("ready").exists() {
            assert!(process.try_wait().unwrap().is_none());
            thread::sleep(Duration::from_millis(1));
        }
        thread::sleep(Duration::from_millis(delay));
        process.kill().unwrap();
        process.wait().unwrap();

        let names = names_in(&live);
        let count = if names[0] == "Old" { 3000 } else { 2000 };
        assert_eq!(names, vec![names[0].clone(); count]);
        // None of the automatic backups is cut short either.
        for backup in automatic(&live) {
            let file = AutomaticBackups::of(&live).open(&backup.name()).unwrap();
            Backup::read(file, folder.path()).unwrap();
        }
    }
}

#[test]
fn an_upgrade_first_backs_up_the_old_schema() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("live.db");
    // A new file needs no backup.
    open_upgraded(&folder.path().join("empty.db"), || NOW, NEXT).unwrap();
    assert!(!folder.path().join("backups").exists());
    create(&path, "Old", 1);

    plan(Some(Fault::Fail("upgrade backed up")));
    open_upgraded(&path, || NOW, NEXT).unwrap_err();
    plan(None);
    assert_eq!(names_in(&path), ["Old"]);
    assert_eq!(automatic(&path), []);

    let upgraded = open_upgraded(&path, || NOW, NEXT).unwrap();
    let store = Store::ready(upgraded, clock()).unwrap();
    assert_eq!(names(&store), ["Old (upgraded)"]);
    let [backup] = automatic(&path)[..] else {
        panic!("one backup expected");
    };
    assert_eq!(backup.reason, Reason::Update);

    // The old version of the application refuses the new file, but can restore the backup.
    assert!(matches!(
        Store::open(&path, clock()),
        Err(Error::NewerSchema { .. })
    ));
    let file = AutomaticBackups::of(&path).open(&backup.name()).unwrap();
    let backup = Backup::read(file, folder.path()).unwrap();
    assert_eq!(
        names(&Store::restore(&path, &backup, clock()).unwrap()),
        ["Old"]
    );
}

#[test]
fn an_upgrade_does_not_happen_without_its_backup() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("live.db");
    create(&path, "Old", 1);
    fs::write(folder.path().join("backups"), "in the way").unwrap();
    open_upgraded(&path, || NOW, NEXT).unwrap_err();
    assert_eq!(names_in(&path), ["Old"]);
}

#[test]
fn a_failed_upgrade_changes_nothing() {
    const BROKEN: Migrations = Migrations::new(&[
        include_str!("../schema.sql"),
        include_str!("../schema_2.sql"),
        include_str!("../schema_3.sql"),
        include_str!("../schema_4.sql"),
        include_str!("../schema_5.sql"),
        include_str!("../schema_6.sql"),
        include_str!("../schema_7.sql"),
        include_str!("../schema_8.sql"),
        "DELETE FROM account; CREATE TABLE account (id TEXT);",
    ]);
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("live.db");
    create(&path, "Old", 1);
    open_upgraded(&path, || NOW, BROKEN).unwrap_err();
    assert_eq!(names_in(&path), ["Old"]);
    assert_eq!(automatic(&path), []);
}

/// Version 8 needs new pages: a disk that is full at any of them leaves version 7 as it was.
#[test]
fn a_full_disk_during_the_upgrade_changes_nothing() {
    let version_7 = Migrations::new(&NEXT_SQL[..7]);
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("live.db");
    let mut db = open_upgraded(&path, || NOW, version_7).unwrap();
    db.execute(
        "INSERT INTO account VALUES ('c0a80101-0000-4000-8000-000000000001', 'Old', 'EUR', ?1, NULL)",
        [stamp(NOW)],
    )
    .unwrap();
    let number = |db: &Connection, name| -> i64 {
        db.pragma_query_value(None, name, |row| row.get(0)).unwrap()
    };
    let pages = number(&db, "page_count");
    let mut failures = 0;
    loop {
        db.pragma_update(None, "max_page_count", pages + failures)
            .unwrap();
        let Err(error) = MIGRATIONS.apply(&mut db, |_| Ok(())) else {
            break;
        };
        let code = match &error {
            Error::Sqlite(error) => error.sqlite_error_code(),
            _ => None,
        };
        assert_eq!(code, Some(rusqlite::ErrorCode::DiskFull), "{error:?}");
        assert_eq!(number(&db, "user_version"), 7);
        assert_eq!(number(&db, "page_count"), pages);
        let tags = "SELECT count(*) FROM sqlite_schema WHERE name LIKE '%tag%'";
        assert_eq!(db.query_row(tags, [], |row| row.get(0)), Ok(0));
        failures += 1;
    }
    assert!(failures > 3, "{failures}");
    drop(db);
    assert_eq!(names_in(&path), ["Old"]);
}

#[test]
fn an_older_backup_is_upgraded_on_a_copy() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("old.db");
    create(&path, "Old", 1);
    let before = fs::read(&path).unwrap();
    let file = fs::File::open(&path).unwrap();
    let backup = Backup::read_with(file, folder.path(), NEXT).unwrap();
    let name: String = backup
        .connection()
        .query_row("SELECT name FROM account", [], |row| row.get(0))
        .unwrap();
    assert_eq!(name, "Old (upgraded)");
    assert_eq!(fs::read(&path).unwrap(), before);
}
