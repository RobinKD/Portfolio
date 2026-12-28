use std::{
    io::{self, ErrorKind, Read, Write},
    net::{SocketAddr, TcpListener},
    sync::{Mutex, mpsc},
    thread,
    time::{Duration, Instant, SystemTime},
};

use portfolio_sync::{
    Cancel, Endpoint, Error, Event, Identity, Offer, Progress, Received, Result, Session, Stage,
};

use crate::common::{Attack, Device, middle, ports, random, say, settings};

/// Data larger than what the system keeps for a connection, so that both sides must take part.
const LARGE: usize = 20_000_000;

type Outcome = Result<Vec<u8>>;

impl Device {
    fn session(&self) -> Session {
        match self.event() {
            Event::Session(session) => session,
            other => panic!("{other:?}"),
        }
    }
}

/// Two devices that already trust each other.
fn paired() -> [Device; 2] {
    let ports = ports();
    let devices = ["Computer", "Phone"].map(|name| Device::new(name, settings(&ports)));
    devices[0].endpoint.trust(devices[1].endpoint.key());
    devices[1].endpoint.trust(devices[0].endpoint.key());
    devices
}

fn connect(from: &Device, to: &Device, address: SocketAddr) -> Result<Session> {
    from.endpoint
        .connect(&to.endpoint.key(), &[address], &Cancel::default(), &|_| {})
}

fn offer(data: &[u8]) -> Offer<'static> {
    Offer {
        purpose: "test",
        version: 1,
        length: data.len() as u64,
        accept: 100_000_000,
        now: SystemTime::now(),
    }
}

fn exchange(session: Session, data: &[u8]) -> Result<Vec<u8>> {
    exchange_until(session, data, &Cancel::default()).map(|(_, received)| received)
}

fn exchange_until(session: Session, data: &[u8], cancel: &Cancel) -> Result<(Received, Vec<u8>)> {
    let mut sink = Vec::new();
    session
        .exchange(&offer(data), &mut &*data, &mut sink, cancel, &mut |_| {})
        .map(|received| (received, sink))
}

/// Both sides of an exchange that `from` starts through this address.
fn both(from: &Device, to: &Device, address: SocketAddr, data: [&[u8]; 2]) -> [Outcome; 2] {
    thread::scope(|scope| {
        let answer = scope.spawn(|| match to.event_within(1500) {
            Some(Event::Session(session)) => exchange(session, data[1]),
            _ => Err(Error::NotFound),
        });
        let session = connect(from, to, address);
        let ours = session.and_then(|session| exchange(session, data[0]));
        [ours, answer.join().unwrap()]
    })
}

fn after(time: u64, action: impl FnOnce() + Send + 'static) {
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(time));
        action();
    });
}

#[test]
fn a_pairing_leads_to_sessions_in_both_directions() {
    let ports = ports();
    let [computer, phone] = ["Computer", "Phone"].map(|name| Device::new(name, settings(&ports)));
    let code = computer
        .listener
        .open_pairing(Duration::from_secs(60))
        .unwrap();
    let there = phone.endpoint.pair(&code, &Cancel::default()).unwrap();
    let Some(Event::Paired(here)) = computer.event_within(3000) else {
        panic!("not paired");
    };

    // Nothing is trusted before the application says so.
    assert_eq!(
        connect(&phone, &computer, there.address).unwrap_err(),
        Error::Forgotten
    );
    phone.endpoint.trust(there.key);
    computer.endpoint.trust(here.key);
    for (from, to) in [(&phone, &computer), (&computer, &phone)] {
        let session = connect(from, to, to.address()).unwrap();
        let other = to.session();
        assert_eq!(other.peer(), from.endpoint.key());
        let answer = thread::spawn(move || exchange(other, b"theirs"));
        assert_eq!(exchange(session, b"ours").unwrap(), b"theirs");
        assert_eq!(answer.join().unwrap().unwrap(), b"ours");
    }
}

#[test]
fn fifty_megabytes_go_each_way() {
    let [one, two] = paired();
    let (ours, theirs) = (random(50_000_000), random(49_999_999));
    let started = Instant::now();
    let [here, there] = both(&one, &two, two.address(), [&ours, &theirs]);
    let elapsed = started.elapsed();
    assert!(here.unwrap() == theirs && there.unwrap() == ours);
    assert!(elapsed < Duration::from_secs(20), "{elapsed:?}");
    // Nothing at all is also an exchange.
    let [here, there] = both(&two, &one, one.address(), [b"", b""]);
    assert_eq!([here, there], [Ok(vec![]), Ok(vec![])]);
}

#[test]
fn an_exchange_altered_or_cut_on_its_way_never_gives_wrong_data() {
    // The handshake is 120 bytes long one way and 48 the other; the offer, the data, the end follow.
    let places = [
        [0, 121, 60, 65_600],
        [7, 130, 119, 90_000],
        [8, 160, 170, 100_200],
        [47, 200, 300, 40_000],
    ];
    thread::scope(|scope| {
        for places in places {
            scope.spawn(move || places.map(attack_at));
        }
    });
}

fn attack_at(at: usize) {
    let [one, two] = paired();
    let data: [&[u8]; 2] = [&random(100_000), &random(90_000)];
    for attack in [Attack::Alter(at), Attack::Cut(at)] {
        for (from, to) in [(attack, Attack::Watch), (Attack::Watch, attack)] {
            let address = middle(two.address(), from, to).0;
            let outcomes = both(&one, &two, address, data);
            // An answer that is not the one of the device makes the call search for it, and find it.
            if (120..90_000).contains(&at) {
                assert!(outcomes.iter().any(Result::is_err), "{from:?} {to:?}");
            }
            for (outcome, expected) in outcomes.iter().zip([data[1], data[0]]) {
                assert!(outcome.as_ref().map_or(true, |got| got == expected));
            }
        }
    }
    let [here, there] = both(&one, &two, two.address(), data);
    assert!(here.is_ok() && there.is_ok());
}

#[test]
fn a_recorded_session_cannot_be_replayed_and_shows_nothing() {
    let [one, two] = paired();
    let (address, seen) = middle(two.address(), Attack::Watch, Attack::Watch);
    let text = b"a text that would be easy to find".as_slice();
    let [here, there] = both(&one, &two, address, [text, b"x"]);
    assert_eq!([here.unwrap(), there.unwrap()], [b"x", text]);
    let seen = seen.lock().unwrap().clone();
    let shows = |bytes: &[u8]| seen.windows(bytes.len()).any(|part| part == bytes);
    for key in [one.endpoint.key(), two.endpoint.key()] {
        assert!(!shows(key.as_bytes()));
    }
    assert!(!shows(&text[..8]));
    // The device answers the first message, with a new key, and nothing more.
    assert_eq!(say(two.address(), &seen).len(), 48);
    assert!(two.is_quiet());
}

#[test]
fn an_unknown_or_forgotten_device_has_no_access() {
    let [one, two] = paired();
    // Knows the key of the other device, which does not know its own.
    let stranger = Device::new("Stranger", settings(&ports()));
    stranger.endpoint.trust(two.endpoint.key());
    let refused = connect(&stranger, &two, two.address());
    assert_eq!(refused.unwrap_err(), Error::Forgotten);
    // Looks for a device that is not at this address.
    let absent = Identity::generate().unwrap().key();
    one.endpoint.trust(absent);
    let none = one
        .endpoint
        .connect(&absent, &[two.address()], &Cancel::default(), &|_| {});
    assert_eq!(none.unwrap_err(), Error::NotFound);

    two.endpoint.forget(&one.endpoint.key());
    let forgotten = connect(&one, &two, two.address());
    assert_eq!(forgotten.unwrap_err(), Error::Forgotten);
    assert!(two.is_quiet());
}

#[test]
fn forgetting_ends_a_session_under_way() {
    let [one, two] = paired();
    let session = connect(&one, &two, two.address()).unwrap();
    let other = two.session();
    let (endpoint, key) = (two.endpoint.clone(), one.endpoint.key());
    after(200, move || endpoint.forget(&key));
    // The other device waits for an offer that never comes.
    let there = thread::spawn(move || exchange(other, b""));
    assert_eq!(there.join().unwrap(), Err(Error::Forgotten));
    // Even if it comes late, the device that was forgotten learns why nothing happens.
    assert_eq!(exchange(session, b""), Err(Error::StoppedByPeer));
}

#[test]
fn a_device_that_moved_is_found_by_its_key() {
    let ports = ports();
    let names = ["Other", "Computer", "Phone"];
    let [_other, computer, phone] = names.map(|name| Device::new(name, settings(&ports)));
    computer.endpoint.trust(phone.endpoint.key());
    phone.endpoint.trust(computer.endpoint.key());
    // Nothing listens there any more, and the phone uses the third port.
    let old = ([127, 0, 0, 9], ports[0]).into();
    let stages = Mutex::new(Vec::new());
    let session = computer.endpoint.connect(
        &phone.endpoint.key(),
        &[old],
        &Cancel::default(),
        &|stage| stages.lock().unwrap().push(stage),
    );
    assert!(session.is_ok());
    assert_eq!(phone.session().peer(), computer.endpoint.key());
    assert_eq!(
        *stages.lock().unwrap(),
        [Stage::Connecting, Stage::Searching]
    );
}

/// Both users press the button at once, or nearly.
#[test]
fn two_starts_at_once_give_one_session() {
    let [one, two] = paired();
    for round in 0..30 {
        let start = |from: &Device, to: &Device, wait: u64| {
            thread::sleep(Duration::from_millis(wait));
            let key = to.endpoint.key();
            let known = [to.address()];
            let called = from
                .endpoint
                .connect(&key, &known, &Cancel::default(), &|_| {});
            // A little late, the session has already come in.
            let session = match called {
                Err(Error::Busy) => from.session(),
                other => other.unwrap(),
            };
            exchange(session, from.endpoint.key().as_bytes())
        };
        // The one that is too late finds the slot taken by the session that came in.
        let (first, second) = thread::scope(|scope| {
            let first = scope.spawn(|| start(&one, &two, round % 3));
            let second = start(&two, &one, round % 2);
            (first.join().unwrap(), second)
        });
        assert_eq!(first.unwrap(), two.endpoint.key().as_bytes(), "{round}");
        assert_eq!(second.unwrap(), one.endpoint.key().as_bytes(), "{round}");
        assert!(one.event_within(0).is_none() && two.event_within(0).is_none());
    }
}

/// Starts, cancellations and drops at any moment never leave a device busy.
#[test]
fn a_device_is_free_again_after_any_mix_of_starts_and_cancellations() {
    let [one, two] = paired();
    let times = random(200);
    for round in times.chunks(4) {
        let run = |from: &Device, to: &Device, wait: u8, stop: u8| {
            thread::sleep(Duration::from_millis(u64::from(wait % 40)));
            let cancel = Cancel::default();
            let later = cancel.clone();
            after(u64::from(stop % 80), move || later.cancel());
            let (key, known) = (to.endpoint.key(), [to.address()]);
            let called = from.endpoint.connect(&key, &known, &cancel, &|_| {});
            if stop % 2 == 0
                && let Ok(session) = called
            {
                let _ = exchange_until(session, b"data", &cancel);
            }
        };
        thread::scope(|scope| {
            scope.spawn(|| run(&one, &two, round[0], round[1]));
            run(&two, &one, round[2], round[3]);
        });
    }
    // What came in is dropped by an application that does not want it.
    while one.event_within(300).is_some() || two.event_within(300).is_some() {}
    let [here, there] = both(&one, &two, two.address(), [b"a", b"b"]);
    assert_eq!([here, there], [Ok(b"b".to_vec()), Ok(b"a".to_vec())]);
    let [here, there] = both(&two, &one, one.address(), [b"a", b"b"]);
    assert_eq!([here, there], [Ok(b"b".to_vec()), Ok(b"a".to_vec())]);
}

/// The preferred connection, of the device with the smaller key, does not get through.
#[test]
fn two_starts_at_once_work_through_a_firewall() {
    let mut devices = paired();
    devices.sort_by_key(|device| device.endpoint.key());
    let [small, large] = devices;
    // Accepts connections and says nothing, as a firewall that drops everything looks.
    let firewall = TcpListener::bind("127.0.0.5:0").unwrap();
    let blocked = firewall.local_addr().unwrap();
    let (ours, theirs) = thread::scope(|scope| {
        let ours = scope.spawn(|| exchange(connect(&small, &large, blocked)?, b"small"));
        thread::sleep(Duration::from_millis(100));
        let theirs = connect(&large, &small, small.address())
            .and_then(|session| exchange(session, b"large"));
        (ours.join().unwrap(), theirs)
    });
    assert_eq!(ours.unwrap(), b"large");
    assert_eq!(theirs.unwrap(), b"small");
}

#[test]
fn a_third_device_is_told_to_wait() {
    let [one, two] = paired();
    let third = Device::new("Third", settings(&ports()));
    third.endpoint.trust(two.endpoint.key());
    two.endpoint.trust(third.endpoint.key());
    let session = connect(&one, &two, two.address()).unwrap();
    let other = two.session();
    let busy = |from: &Device, to: &Device| connect(from, to, to.address()).unwrap_err();
    assert_eq!(busy(&third, &two), Error::PeerBusy);
    assert_eq!(busy(&two, &third), Error::Busy);
    drop((session, other));
    assert!(connect(&third, &two, two.address()).is_ok());
}

#[test]
fn different_data_is_refused_on_both_sides() {
    let [one, two] = paired();
    let run = |ours: Offer<'static>, theirs: Offer<'static>| {
        let session = connect(&one, &two, two.address()).unwrap();
        let other = two.session();
        let start = |session: Session, offer: Offer<'static>| {
            let mut sink = Vec::new();
            let source = &mut &b"1234"[..];
            let result =
                session.exchange(&offer, source, &mut sink, &Cancel::default(), &mut |_| {});
            assert!(sink.is_empty());
            result.unwrap_err()
        };
        let answer = thread::spawn(move || start(other, theirs));
        (start(session, ours), answer.join().unwrap())
    };
    let base = offer(b"1234");
    let newer = Offer { version: 2, ..base };
    let versions = |ours, theirs| Error::OtherVersion { ours, theirs };
    assert_eq!(run(base, newer), (versions(1, 2), versions(2, 1)));
    let other = Offer {
        purpose: "other",
        ..base
    };
    assert_eq!(run(base, other), (Error::OtherPurpose, Error::OtherPurpose));
    let small = Offer { accept: 3, ..base };
    assert_eq!(run(base, small), (Error::StoppedByPeer, Error::TooLarge));
}

#[test]
fn either_side_can_cancel_at_any_moment() {
    let data = random(LARGE);
    for (starts, when) in [
        (true, 0.0),
        (false, 0.0),
        (true, 0.5),
        (false, 0.5),
        (true, 1.5),
        (false, 1.5),
    ] {
        let [one, two] = paired();
        let session = connect(&one, &two, two.address()).unwrap();
        let other = two.session();
        let (mine, theirs) = if starts {
            (session, other)
        } else {
            (other, session)
        };
        let cancel = Cancel::default();
        let result = thread::scope(|scope| {
            let peer = scope.spawn(|| exchange(theirs, &data));
            let limit = (LARGE as f64 * when) as u64;
            let mut stop = |progress: Progress| {
                if progress.sent + progress.received > limit {
                    cancel.cancel();
                }
            };
            let result = mine.exchange(
                &offer(&data),
                &mut &*data,
                &mut io::sink(),
                &cancel,
                &mut stop,
            );
            assert_eq!(result.unwrap_err(), Error::Cancelled, "{starts} {when}");
            peer.join().unwrap()
        });
        assert_eq!(result.unwrap_err(), Error::StoppedByPeer, "{starts} {when}");
        // Both are free again.
        assert!(connect(&one, &two, two.address()).is_ok());
    }
}

#[test]
fn a_call_can_be_cancelled_while_connecting_searching_and_waiting() {
    let [one, two] = paired();
    let key = two.endpoint.key();
    let silent = TcpListener::bind("127.0.0.6:0").unwrap();
    let nowhere = [silent.local_addr().unwrap()];
    drop(two);
    for (known, stage) in [(&nowhere[..], Stage::Connecting), (&[], Stage::Searching)] {
        let cancel = Cancel::default();
        let (reached, seen) = mpsc::channel();
        let started = Instant::now();
        let later = cancel.clone();
        let result = one.endpoint.connect(&key, known, &cancel, &|now| {
            reached.send(now).unwrap();
            if now == stage {
                let later = later.clone();
                after(150, move || later.cancel());
            }
        });
        assert_eq!(result.unwrap_err(), Error::Cancelled);
        assert_eq!(seen.try_iter().last(), Some(stage));
        assert!(started.elapsed() < Duration::from_millis(500));
    }
    // While the other device prepares its data.
    let [one, two] = paired();
    let session = connect(&one, &two, two.address()).unwrap();
    let cancel = Cancel::default();
    let later = cancel.clone();
    after(150, move || later.cancel());
    let result = exchange_until(session, b"", &cancel);
    assert_eq!(result.unwrap_err(), Error::Cancelled);
}

#[test]
fn a_device_that_stays_silent_is_given_up() {
    let mut quick = settings(&ports());
    quick.prepare = Duration::from_millis(300);
    let one = Device::new("One", quick);
    let two = Device::new("Two", settings(&ports()));
    one.endpoint.trust(two.endpoint.key());
    two.endpoint.trust(one.endpoint.key());
    let session = connect(&one, &two, two.address()).unwrap();
    let other = two.session();
    assert_eq!(exchange(session, b"x"), Err(Error::TimedOut));
    assert_eq!(exchange(other, b"x"), Err(Error::StoppedByPeer));
}

/// Begins after a while, as an answer does on a slow network.
struct Late<'a>(Option<Duration>, &'a [u8]);

impl Read for Late<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if let Some(time) = self.0.take() {
            thread::sleep(time);
        }
        self.1.read(buffer)
    }
}

#[test]
fn the_other_device_has_time_to_receive_everything_before_it_answers() {
    let mut quick = settings(&ports());
    quick.message = Duration::from_millis(300);
    let one = Device::new("One", quick);
    let two = Device::new("Two", settings(&ports()));
    one.endpoint.trust(two.endpoint.key());
    two.endpoint.trust(one.endpoint.key());
    let session = connect(&one, &two, two.address()).unwrap();
    let other = two.session();
    let answer = thread::spawn(move || {
        let mut late = Late(Some(Duration::from_millis(900)), b"theirs");
        let mut sink = Vec::new();
        let cancel = Cancel::default();
        other.exchange(
            &offer(b"theirs"),
            &mut late,
            &mut sink,
            &cancel,
            &mut |_| {},
        )
    });
    assert_eq!(exchange(session, b"ours").unwrap(), b"theirs");
    assert!(answer.join().unwrap().is_ok());
}

struct Full;

impl Write for Full {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(ErrorKind::StorageFull.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_failure_of_the_storage_stops_both_sides() {
    let [one, two] = paired();
    let data = random(LARGE);
    let session = connect(&one, &two, two.address()).unwrap();
    let other = two.session();
    let (here, there) = thread::scope(|scope| {
        let there = scope.spawn(|| exchange(other, &data));
        // The source is shorter than announced.
        let here = session.exchange(
            &offer(&data),
            &mut &data[..1000],
            &mut Full,
            &Cancel::default(),
            &mut |_| {},
        );
        (here, there.join().unwrap())
    });
    assert_eq!(here, Err(Error::Local(ErrorKind::UnexpectedEof)));
    assert_eq!(there, Err(Error::StoppedByPeer));

    let session = connect(&two, &one, one.address()).unwrap();
    let other = one.session();
    let (here, there) = thread::scope(|scope| {
        let there = scope.spawn(|| exchange(session, &data));
        let here = other.exchange(
            &offer(&data),
            &mut &*data,
            &mut Full,
            &Cancel::default(),
            &mut |_| {},
        );
        (here, there.join().unwrap())
    });
    assert_eq!(here, Err(Error::Local(ErrorKind::StorageFull)));
    assert_eq!(there, Err(Error::StoppedByPeer));
}

#[test]
fn nothing_listens_after_the_listener_is_dropped() {
    let [one, two] = paired();
    let (address, key) = (two.address(), two.endpoint.key());
    let endpoint: Endpoint = two.endpoint.clone();
    drop(two);
    assert!(std::net::TcpStream::connect(address).is_err());
    // A device that does not listen can still call.
    assert_eq!(endpoint.key(), key);
    let called = endpoint.connect(
        &one.endpoint.key(),
        &[one.address()],
        &Cancel::default(),
        &|_| {},
    );
    assert!(called.is_ok());
}
