//! Failures and kills during a merge.

use std::{
    env, fs,
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};

use super::*;
use crate::{
    Clock,
    domain::{Account, AccountId, Currency, Name},
    fault::tests::{Fault, plan},
    record::insert,
};

const KILL_FOLDER: &str = "PORTFOLIO_TEST_MERGE_FOLDER";
const KILL_STEP: &str = "PORTFOLIO_TEST_MERGE_STEP";

fn clock() -> Clock {
    Box::new(|| jiff::Timestamp::UNIX_EPOCH)
}

fn create(path: &Path, accounts: usize) {
    let mut store = Store::open(path, clock()).unwrap();
    store
        .write(|db, now| {
            (0..accounts).try_for_each(|_| {
                let account = Account {
                    id: AccountId::random(),
                    name: Name::new("Broker").unwrap(),
                    currency: Currency::Eur,
                };
                insert(db, &account, now)
            })
        })
        .unwrap();
}

fn read(path: &Path) -> Backup {
    Backup::read(fs::File::open(path).unwrap(), path.parent().unwrap()).unwrap()
}

fn count(path: &Path) -> usize {
    let store = Store::open(path, clock()).unwrap();
    store.accounts().unwrap().len()
}

/// Runs in a process of its own, started by the tests below: merges `new.db` into the live file, and
/// starts again from `old.db`, until it is killed.
#[test]
#[ignore = "killed by other tests"]
fn merge_until_killed() {
    let Some(folder) = env::var_os(KILL_FOLDER) else {
        return;
    };
    let folder = Path::new(&folder);
    let live = folder.join("live.db");
    let step = env::var(KILL_STEP).unwrap();
    plan(Some(Fault::Kill(String::leak(step))));
    let (old, new) = (read(&folder.join("old.db")), read(&folder.join("new.db")));
    let mut store = Store::open(&live, clock()).unwrap();
    fs::write(folder.join("ready"), "").unwrap();
    loop {
        store.merge(&live, &new).unwrap();
        drop(store);
        store = Store::restore(&live, &old, clock()).unwrap();
    }
}

fn merge_in_another_process(folder: &Path, step: &str) -> Child {
    let mut process = Command::new(env::current_exe().unwrap())
        .args([
            "--exact",
            "merge::tests::merge_until_killed",
            "--include-ignored",
        ])
        .env(KILL_FOLDER, folder)
        .env(KILL_STEP, step)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    while !folder.join("ready").exists() {
        assert!(process.try_wait().unwrap().is_none());
        thread::sleep(Duration::from_millis(1));
    }
    process
}

#[test]
fn a_failure_or_kill_at_any_step_merges_all_or_nothing() {
    for (step, expected) in [
        ("merge backed up", 1),
        ("rows merged", 1),
        ("merge committed", 3),
    ] {
        for kill in [false, true] {
            let folder = tempfile::tempdir().unwrap();
            let path = |name: &str| folder.path().join(name);
            let live = path("live.db");
            create(&live, 1);
            create(&path("new.db"), 2);
            fs::copy(&live, path("old.db")).unwrap();
            if kill {
                let mut process = merge_in_another_process(folder.path(), step);
                assert!(!process.wait().unwrap().success());
            } else {
                let mut store = Store::open(&live, clock()).unwrap();
                plan(Some(Fault::Fail(step)));
                store.merge(&live, &read(&path("new.db"))).unwrap_err();
                plan(None);
                // A backup of a merge that did not happen has no use.
                let backups = AutomaticBackups::of(&live).list().unwrap();
                assert_eq!(backups.len(), usize::from(expected == 3), "{step}");
            }
            assert_eq!(count(&live), expected, "{step}");
            let mut store = Store::open(&live, clock()).unwrap();
            store.merge(&live, &read(&path("new.db"))).unwrap();
            assert_eq!(count(&live), 3, "{step}");
        }
    }
}

#[test]
fn a_kill_at_any_moment_merges_all_or_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let path = |name: &str| folder.path().join(name);
    // Large enough for SQLite to write to the file at several moments.
    create(&path("old.db"), 3000);
    create(&path("new.db"), 2000);
    fs::copy(path("old.db"), path("live.db")).unwrap();
    for delay in (0..160).step_by(16) {
        let _ = fs::remove_file(path("ready"));
        let mut process = merge_in_another_process(folder.path(), "none");
        thread::sleep(Duration::from_millis(delay));
        process.kill().unwrap();
        process.wait().unwrap();
        let count = count(&path("live.db"));
        assert!(count == 3000 || count == 5000, "{count}");
        let backups = AutomaticBackups::of(&path("live.db"));
        for backup in backups.list().unwrap() {
            Backup::read(backups.open(&backup.name()).unwrap(), folder.path()).unwrap();
        }
    }
}

#[test]
fn nothing_is_merged_without_a_backup() {
    let folder = tempfile::tempdir().unwrap();
    let path = |name: &str| folder.path().join(name);
    create(&path("live.db"), 1);
    create(&path("new.db"), 2);
    fs::write(path("backups"), "not a folder").unwrap();
    let mut store = Store::open(path("live.db"), clock()).unwrap();
    let new = read(&path("new.db"));
    store.merge(&path("live.db"), &new).unwrap_err();
    assert_eq!(store.accounts().unwrap().len(), 1);
}
