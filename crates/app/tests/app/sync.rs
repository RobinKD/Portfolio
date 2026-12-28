//! Pairing two applications on the loopback, and synchronising them.

use std::{
    fs,
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU16, Ordering},
    thread,
    time::{Duration, Instant},
};

use rusqlite::{Connection, types::Value as Cell};
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};

use crate::common::{App, id_of};

/// No other test uses it.
pub fn port() -> u16 {
    static NEXT: AtomicU16 = AtomicU16::new(23_000);
    std::iter::repeat_with(|| NEXT.fetch_add(1, Ordering::Relaxed))
        .find(|&port| TcpListener::bind(("127.0.0.1", port)).is_ok())
        .unwrap()
}

/// An application with its own data folder.
pub struct Device {
    pub app: App,
    pub folder: PathBuf,
    pub port: u16,
}

impl Device {
    pub fn new(folder: &Path, name: &str) -> Self {
        Self::on(&folder.join(name), port())
    }

    fn on(folder: &Path, port: u16) -> Self {
        let app = App::synchronising(folder, &[port], Some(folder.with_extension("chosen")));
        app.ok("watch_sync", json!({ "interface": "__CHANNEL__:7" }));
        Self {
            app,
            folder: folder.to_owned(),
            port,
        }
    }

    /// Closed and opened again.
    fn restart(self) -> Self {
        let Self { app, folder, port } = self;
        // The threads of a test outlive it, unlike those of a process.
        app.set_in_front(false);
        drop(app);
        Self::on(&folder, port)
    }

    pub fn state(&self) -> Value {
        self.app.told.lock().unwrap().clone()
    }

    #[track_caller]
    pub fn wait(&self, is_done: impl Fn(&Value) -> bool) -> Value {
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            let state = self.state();
            if is_done(&state) {
                return state;
            }
            assert!(Instant::now() < end, "{state:#}");
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn listens(&self) -> bool {
        TcpStream::connect((Ipv4Addr::LOCALHOST, self.port)).is_ok()
    }

    /// The code it shows.
    pub fn code(&self) -> String {
        self.app.ok("open_pairing", json!({}));
        let state = self.wait(|state| state["pairing"]["codes"][0].is_object());
        state["pairing"]["codes"][0]["written"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    pub fn enter(&self, code: &str) -> Result<Value, Value> {
        self.app.ok("open_pairing", json!({}));
        self.app.call("enter_pairing_code", json!({ "code": code }))
    }

    pub fn start(&self) {
        let id = self.state()["devices"][0]["id"].clone();
        self.app.ok("start_sync", json!({ "id": id }));
    }

    /// How the last synchronisation ended.
    #[track_caller]
    pub fn last(&self) -> Value {
        self.wait(|state| state["last"].is_object())["last"].clone()
    }

    /// Synchronises with this device until both have ended.
    #[track_caller]
    pub fn with(&self, other: &Self) {
        let before = [self, other].map(|device| device.state()["last"]["number"].clone());
        self.start();
        for (device, before) in [self, other].into_iter().zip(before) {
            device.wait(|state| {
                state["activity"].is_null()
                    && state["last"].is_object()
                    && state["last"]["number"] != before
            });
        }
    }

    #[track_caller]
    pub fn merge(&self) -> Value {
        let last = self.last();
        assert_eq!(last["error"], Value::Null);
        self.app
            .ok("received_merge", json!({ "id": last["merge"] }))
    }

    pub fn account(&self, name: &str) {
        let account = json!({ "name": name, "currency": "EUR" });
        self.app.ok("save_account", json!({ "account": account }));
    }

    fn rename(&self, from: &str, to: &str) {
        let accounts = self.app.ok("accounts", json!({}));
        let accounts = accounts.as_array().unwrap();
        let account = accounts.iter().find(|a| a["name"] == from).unwrap();
        let account = json!({ "id": id_of(account), "name": to, "currency": "EUR" });
        self.app.ok("save_account", json!({ "account": account }));
    }

    pub fn names(&self) -> Vec<String> {
        let accounts = self.app.ok("accounts", json!({}));
        let accounts = accounts.as_array().unwrap().iter();
        accounts
            .map(|a| a["name"].as_str().unwrap().to_owned())
            .collect()
    }

    /// Every row of the database, deleted ones included.
    pub fn rows(&self) -> Vec<String> {
        let db = Connection::open(self.folder.join("portfolio.db")).unwrap();
        let mut tables = db
            .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name")
            .unwrap();
        let tables = tables.query_map([], |row| row.get::<_, String>(0)).unwrap();
        let mut rows = Vec::new();
        for table in tables {
            let table = table.unwrap();
            let mut query = db.prepare(&format!("SELECT * FROM \"{table}\"")).unwrap();
            let width = query.column_count();
            let found = query.query_map([], |row| {
                (0..width).map(|i| row.get::<_, Cell>(i)).collect()
            });
            let found = found.unwrap().map(|row: Result<Vec<_>, _>| row.unwrap());
            rows.extend(found.map(|row| format!("{table} {row:?}")));
        }
        rows.sort();
        rows
    }
}

pub fn pair(folder: &TempDir) -> (Device, Device) {
    let one = Device::new(folder.path(), "one");
    let two = Device::new(folder.path(), "two");
    two.enter(&one.code()).unwrap();
    one.wait(|state| state["paired"].is_string());
    for device in [&one, &two] {
        device.app.ok("close_pairing", json!({}));
    }
    (one, two)
}

#[test]
fn nothing_listens_before_the_pairing_nor_after_the_last_device() {
    let folder = tempdir().unwrap();
    let one = Device::new(folder.path(), "one");
    let file = one.folder.join("devices.json");
    assert!(!one.listens());
    let state = one.state();
    assert_eq!(state["devices"], json!([]));
    assert_eq!(state["pairing"], Value::Null);

    let code = one.code();
    assert!(one.listens());
    assert!(!file.exists(), "a key without any device");
    let qr = &one.state()["pairing"]["qr"];
    assert_eq!(qr["size"], 37);
    assert!(qr["path"].as_str().unwrap().starts_with("M4 4h1v1h-1z"));
    one.app.ok("close_pairing", json!({}));
    assert!(!one.listens());

    // The code was closed.
    let two = Device::new(folder.path(), "two");
    assert_eq!(two.enter(&code).unwrap_err()["code"], "device_not_found");
    two.app.ok("close_pairing", json!({}));
    assert!(!two.listens());

    let two_code = two.code();
    one.enter(&two_code).unwrap();
    one.app.ok("close_pairing", json!({}));
    assert!(one.listens());
    assert!(file.exists());
    let id = one.state()["devices"][0]["id"].clone();
    one.app.ok("forget_device", json!({ "id": id }));
    assert_eq!(one.state()["devices"], json!([]));
    assert!(!one.listens());
    assert!(!file.exists());
    let error = one.app.err("start_sync", json!({ "id": id }));
    assert_eq!(error, json!({ "code": "not_found", "entity": "device" }));
}

/// Android can make the page anew while the pairing is open.
#[test]
fn a_new_page_ends_the_pairing_of_the_page_before() {
    let folder = tempdir().unwrap();
    let one = Device::new(folder.path(), "one");
    one.code();
    assert!(one.listens());
    one.app
        .ok("watch_sync", json!({ "interface": "__CHANNEL__:8" }));
    assert_eq!(one.state()["pairing"], Value::Null);
    assert!(!one.listens());
}

#[test]
fn a_phone_is_only_reachable_in_front() {
    let folder = tempdir().unwrap();
    let (one, two) = pair(&folder);
    let first = one.code();
    one.app.set_in_front(false);
    assert!(!one.listens());
    assert_eq!(one.state()["pairing"]["codes"], json!([]));
    two.start();
    assert_eq!(two.last()["error"]["code"], "device_not_found");

    // It shows another code by itself: the first one was lost with the listener.
    one.app.set_in_front(true);
    assert!(one.listens());
    let state = one.wait(|state| state["pairing"]["codes"][0].is_object());
    assert_ne!(state["pairing"]["codes"][0]["written"], first);
    two.with(&one);
    assert_eq!(two.last()["error"], Value::Null);
}

#[test]
fn the_demo_neither_pairs_nor_listens() {
    let app = App::demo();
    let demo = json!({ "code": "demo" });
    let channel = json!({ "interface": "__CHANNEL__:7" });
    assert_eq!(app.err("watch_sync", channel), demo);
    assert_eq!(app.err("open_pairing", json!({})), demo);
    assert_eq!(app.err("start_sync", json!({ "id": "" })), demo);
}

#[test]
fn a_code_with_a_mistake_or_of_this_device_is_explained() {
    let folder = tempdir().unwrap();
    let one = Device::new(folder.path(), "one");
    let own = one.code();
    let written = own.replace('-', " ").to_lowercase();
    let wrong = |code: &str| one.enter(code).unwrap_err()["code"].clone();
    assert_eq!(wrong(&own[..20]), "code_incomplete");
    assert_eq!(wrong("PORTFOLIO9:ABC"), "code_other_version");
    let last = if own.ends_with('0') { "1" } else { "0" };
    assert_eq!(
        wrong(&format!("{}{last}", &own[..own.len() - 1])),
        "code_mistyped"
    );
    // It was replaced: opening the pairing again shows a new one.
    assert_eq!(wrong(&written), "code_refused");
    let own = one.code();
    let entered = one.app.err("enter_pairing_code", json!({ "code": own }));
    assert_eq!(entered["code"], "same_device");
}

#[test]
fn a_code_ends_after_too_many_wrong_ones() {
    let folder = tempdir().unwrap();
    let (one, two) = (
        Device::new(folder.path(), "one"),
        Device::new(folder.path(), "two"),
    );
    let old = one.code();
    let new = one.code();
    assert_ne!(old, new);
    for _ in 0..5 {
        assert_eq!(two.enter(&old).unwrap_err()["code"], "code_refused");
    }
    let state = one.wait(|state| !state["pairing"]["error"].is_null());
    assert_eq!(state["pairing"]["error"]["code"], "pairing_attempts");
    assert_eq!(state["pairing"]["codes"], json!([]));
    assert_eq!(two.enter(&new).unwrap_err()["code"], "code_refused");
    two.enter(&one.code()).unwrap();
}

#[test]
fn both_devices_have_everything_after_one_button() {
    let folder = tempdir().unwrap();
    let one = Device::new(folder.path(), "one");
    one.account("Broker");
    one.account("Closed");
    drop(one);
    let (one, two) = pair(&folder);
    // The second device starts empty.
    two.with(&one);
    assert_eq!(two.merge()["counts"][0]["count"], 2);
    assert_eq!(one.merge()["counts"], json!([]));
    assert_eq!(two.last()["isIncoming"], false);
    assert_eq!(one.last()["isIncoming"], true);
    assert_eq!(one.rows(), two.rows());
    assert!(two.state()["devices"][0]["synchronised"].is_string());

    // Changes on both sides, the later one of the same account on the first device.
    two.rename("Broker", "Two");
    two.account("Second");
    one.rename("Broker", "One");
    let accounts = one.app.ok("accounts", json!({}));
    one.app
        .ok("delete_account", json!({ "id": id_of(&accounts[0]) }));
    one.with(&two);
    let merge = two.merge();
    let effects = |effect: &str| {
        let counts = merge["counts"].as_array().unwrap().iter();
        counts.filter(|c| c["effect"] == effect).count()
    };
    assert_eq!((effects("replaced"), effects("deleted")), (1, 1));
    let id = two.last()["merge"].clone();
    let changes = two.app.ok("merge_changes", json!({ "id": id, "start": 0 }));
    assert_eq!(changes.as_array().unwrap().len(), 2);
    assert_eq!(one.merge()["counts"][0]["effect"], "added");
    assert_eq!(one.names(), ["One", "Second"]);
    assert_eq!(one.rows(), two.rows());
    for device in [&one, &two] {
        let automatic = device.app.ok("automatic_backups", json!({}));
        assert_eq!(automatic[0]["reason"], "before-merge");
    }

    // Again, without any difference.
    let before = one.rows();
    two.with(&one);
    assert_eq!(two.merge()["counts"], json!([]));
    assert_eq!(one.merge()["counts"], json!([]));
    assert_eq!(one.rows(), before);
}

#[test]
fn both_users_can_press_the_button_at_once() {
    let folder = tempdir().unwrap();
    let (one, two) = pair(&folder);
    for round in 0..8 {
        one.account(&format!("One {round}"));
        two.account(&format!("Two {round}"));
        let id = |device: &Device| device.state()["devices"][0]["id"].clone();
        let (from_one, from_two) = (id(&one), id(&two));
        thread::scope(|scope| {
            for (device, id) in [(&one, from_one), (&two, from_two)] {
                let window = device.app.window.clone();
                scope.spawn(move || window.call("start_sync", json!({ "id": id })));
            }
        });
        for device in [&one, &two] {
            device.wait(|state| state["activity"].is_null() && state["last"]["merge"].is_u64());
        }
        assert_eq!(one.rows(), two.rows());
        assert_eq!(one.names().len(), 2 * (round + 1));
    }
}

#[test]
fn the_pairing_is_outside_the_portfolio() {
    let folder = tempdir().unwrap();
    let (one, two) = pair(&folder);
    let id = one.state()["devices"][0]["id"].clone();
    one.app
        .ok("rename_device", json!({ "id": id, "name": " Phone " }));
    let empty = one
        .app
        .err("rename_device", json!({ "id": id, "name": " " }));
    assert_eq!(empty["code"], "empty_name");
    one.app
        .ok("export_backup", json!({ "title": "", "password": null }));
    let stored = fs::read_to_string(one.folder.join("devices.json")).unwrap();
    let stored: Value = serde_json::from_str(&stored).unwrap();
    let secrets = [&stored["private_key"], &stored["devices"][0]["key"]];
    let chosen = fs::read(one.folder.with_extension("chosen")).unwrap();
    let database = fs::read(one.folder.join("portfolio.db")).unwrap();
    for secret in secrets {
        let hex = secret.as_str().unwrap();
        let bytes: Vec<u8> = (0..32)
            .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
            .collect();
        for file in [&chosen, &database] {
            assert!(!file.windows(64).any(|w| w == hex.as_bytes()));
            assert!(!file.windows(32).any(|w| w == bytes));
        }
    }

    // Neither a restored backup nor a restart changes it.
    one.account("Later");
    let id = one.app.ok("import_backup", json!({ "title": "" }))["id"].clone();
    one.app.ok("restore_backup", json!({ "id": id }));
    let (one, two) = (one.restart(), two.restart());
    assert_eq!(one.state()["devices"][0]["name"], "Phone");
    two.with(&one);
    assert_eq!(two.last()["error"], Value::Null);
}
