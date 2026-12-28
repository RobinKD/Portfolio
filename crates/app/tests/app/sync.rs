//! Pairing two applications on the loopback.

use std::{
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU16, Ordering},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};

use crate::common::App;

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
}

#[test]
fn a_phone_is_only_reachable_in_front() {
    let folder = tempdir().unwrap();
    let (one, _two) = pair(&folder);
    let first = one.code();
    one.app.set_in_front(false);
    assert!(!one.listens());
    assert_eq!(one.state()["pairing"]["codes"], json!([]));

    // It shows another code by itself: the first one was lost with the listener.
    one.app.set_in_front(true);
    assert!(one.listens());
    let state = one.wait(|state| state["pairing"]["codes"][0].is_object());
    assert_ne!(state["pairing"]["codes"][0]["written"], first);
}

#[test]
fn the_demo_neither_pairs_nor_listens() {
    let app = App::demo();
    let demo = json!({ "code": "demo" });
    let channel = json!({ "interface": "__CHANNEL__:7" });
    assert_eq!(app.err("watch_sync", channel), demo);
    assert_eq!(app.err("open_pairing", json!({})), demo);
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
