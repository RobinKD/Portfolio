//! A paired device that does not do what this application does.

use std::{
    fs,
    net::{Ipv4Addr, SocketAddr},
    sync::mpsc::Receiver,
    time::{Duration, SystemTime},
};

use portfolio_core::Store;
use portfolio_sync::{
    Cancel, Endpoint, Error, Event, Identity, Listener, Offer, PairingCode, Reach, Received,
    Session, Settings,
};
use serde_json::{Value, json};
use tempfile::tempdir;

use crate::sync::{Device, pair, port};

const PURPOSE: &str = "portfolio-database-zlib";

/// Another device, whose application does what a test wants.
struct Peer {
    endpoint: Endpoint,
    _listener: Listener,
    events: Receiver<Event>,
}

impl Peer {
    fn paired_with(device: &Device) -> Self {
        let settings = Settings {
            reach: Reach::Loopback,
            ports: vec![port()],
            ..Settings::default()
        };
        let endpoint = Endpoint::new(Identity::generate().unwrap(), "Peer", [], settings);
        let (listener, events) = endpoint.listen().unwrap();
        let code = PairingCode::parse(&device.code()).unwrap();
        let paired = endpoint.pair(&code, &Cancel::default()).unwrap();
        endpoint.trust(paired.key);
        device.wait(|state| state["paired"].is_string());
        device.app.ok("close_pairing", json!({}));
        Self {
            endpoint,
            _listener: listener,
            events,
        }
    }

    fn connect(&self, device: &Device) -> Result<Session, Error> {
        let key = {
            let content = fs::read(device.folder.join("devices.json")).unwrap();
            let stored: Value = serde_json::from_slice(&content).unwrap();
            let private = stored["private_key"].as_str().unwrap();
            let bytes = std::array::from_fn(|i| {
                u8::from_str_radix(&private[2 * i..2 * i + 2], 16).unwrap()
            });
            Identity::from_bytes(&bytes).unwrap().key()
        };
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, device.port));
        self.endpoint
            .connect(&key, &[address], &Cancel::default(), &|_| {})
    }

    fn session(&self) -> Session {
        match self.events.recv_timeout(Duration::from_secs(10)).unwrap() {
            Event::Session(session) => session,
            other => panic!("{other:?}"),
        }
    }
}

fn offer(data: &[u8]) -> Offer<'static> {
    Offer {
        purpose: PURPOSE,
        version: Store::SCHEMA_VERSION,
        length: data.len() as u64,
        accept: 1 << 30,
        now: SystemTime::now(),
    }
}

fn exchange(session: Session, offer: Offer<'_>, mut data: &[u8]) -> Result<Received, Error> {
    let mut sink = Vec::new();
    session.exchange(
        &offer,
        &mut data,
        &mut sink,
        &Cancel::default(),
        &mut |_| {},
    )
}

#[test]
fn a_forgotten_device_is_told_to_pair_again() {
    let folder = tempdir().unwrap();
    let (one, two) = pair(&folder);
    let peer = Peer::paired_with(&one);
    let devices = one.state()["devices"].clone();
    let forgotten = devices
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["name"] != "Peer");
    one.app
        .ok("forget_device", json!({ "id": forgotten.unwrap()["id"] }));
    two.account("Not for one");
    two.start();
    assert_eq!(two.last()["error"]["code"], "device_forgotten");
    assert_eq!(one.names(), Vec::<String>::new());
    // The other one still has access.
    drop(peer.connect(&one).unwrap());

    // Paired again, with the same key and no second entry.
    two.enter(&one.code()).unwrap();
    assert_eq!(two.state()["devices"].as_array().unwrap().len(), 1);
    two.with(&one);
    assert_eq!(two.last()["error"], Value::Null);
    assert_eq!(one.names(), ["Not for one"]);
}

#[test]
fn what_a_device_sends_is_checked() {
    let folder = tempdir().unwrap();
    let one = Device::new(folder.path(), "one");
    one.account("Broker");
    let peer = Peer::paired_with(&one);
    let before = one.rows();
    let error = |offer: Offer<'_>, data: &[u8]| {
        one.start();
        let done = exchange(peer.session(), offer, data);
        (one.last()["error"].clone(), done.err())
    };
    let ours = Store::SCHEMA_VERSION;
    for (version, code) in [
        (ours + 1, "update_this_device"),
        (ours - 1, "update_other_device"),
    ] {
        let other = Offer {
            version,
            ..offer(b"")
        };
        let (here, there) = error(other, b"");
        assert_eq!(here["code"], code);
        assert!(matches!(there, Some(Error::OtherVersion { .. })));
    }
    let other = Offer {
        purpose: "something-else",
        ..offer(b"")
    };
    assert_eq!(error(other, b"").0["code"], "update_both_devices");
    assert_eq!(error(offer(b"garbage"), b"garbage").0["code"], "peer_data");
    let huge = Offer {
        length: 1 << 40,
        ..offer(b"")
    };
    assert_eq!(error(huge, b"").0["code"], "peer_data");
    for (minutes, now) in [
        (60, SystemTime::now() + Duration::from_mins(60)),
        (-60, SystemTime::now() - Duration::from_mins(60)),
    ] {
        let (here, _) = error(Offer { now, ..offer(b"") }, b"");
        assert_eq!(here["code"], "clocks_differ");
        let found = here["minutes"].as_i64().unwrap();
        assert!((found - minutes).abs() <= 1, "{found}");
    }
    // The other device stops, or disappears.
    one.start();
    drop(peer.session());
    assert_eq!(one.last()["error"]["code"], "sync_interrupted");
    one.start();
    let session = peer.session();
    // Before, it is only a connection that closes.
    one.wait(|state| state["activity"]["step"] == "exchanging");
    one.app.ok("cancel_sync", json!({}));
    let stopped = exchange(session, offer(b""), b"");
    assert!(matches!(stopped, Err(Error::StoppedByPeer)), "{stopped:?}");
    assert_eq!(one.last()["error"]["code"], "sync_cancelled");
    assert_eq!(one.rows(), before);
    assert_eq!(one.app.ok("automatic_backups", json!({})), json!([]));
}

/// The portfolio is not locked while the other device answers.
#[test]
fn changes_during_an_exchange_stay_unless_a_backup_was_restored() {
    let folder = tempdir().unwrap();
    let one = Device::new(folder.path(), "one");
    one.account("Before");
    one.app
        .ok("export_backup", json!({ "title": "", "password": null }));
    let peer = Peer::paired_with(&one);
    // What the peer sends back is what it received the first time.
    one.start();
    let mut copy = Vec::new();
    let _ = peer.session().exchange(
        &offer(b"x"),
        &mut &b"x"[..],
        &mut copy,
        &Cancel::default(),
        &mut |_| {},
    );
    assert_eq!(one.last()["error"]["code"], "peer_data");

    one.start();
    let session = peer.session();
    one.wait(|state| state["activity"]["step"] == "exchanging");
    one.account("During");
    let busy = one.app.err(
        "start_sync",
        json!({ "id": one.state()["devices"][0]["id"] }),
    );
    assert_eq!(busy["code"], "sync_busy");
    exchange(session, offer(&copy), &copy).unwrap();
    one.merge();
    assert_eq!(one.names(), ["Before", "During"]);

    one.start();
    let session = peer.session();
    one.wait(|state| state["activity"]["step"] == "exchanging");
    let id = one.app.ok("import_backup", json!({ "title": "" }))["id"].clone();
    one.app.ok("restore_backup", json!({ "id": id }));
    let restored = one.rows();
    exchange(session, offer(&copy), &copy).unwrap();
    assert_eq!(one.last()["error"]["code"], "replaced_meanwhile");
    assert_eq!(one.rows(), restored);
}

#[test]
fn a_third_device_waits_and_the_user_can_stop_an_incoming_exchange() {
    let folder = tempdir().unwrap();
    let one = Device::new(folder.path(), "one");
    let (peer, third) = (Peer::paired_with(&one), Peer::paired_with(&one));
    let session = peer.connect(&one).unwrap();
    let state = one.wait(|state| state["activity"]["step"] == "exchanging");
    assert_eq!(state["activity"]["isIncoming"], true);
    assert_eq!(state["activity"]["device"], "Peer");
    assert!(matches!(third.connect(&one), Err(Error::PeerBusy)));
    one.app.ok("cancel_sync", json!({}));
    assert_eq!(one.last()["error"]["code"], "sync_cancelled");
    assert!(exchange(session, offer(b""), b"").is_err());
    assert!(third.connect(&one).is_ok());
}
