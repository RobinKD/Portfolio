use std::{
    io::{Read, Write},
    net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket},
    thread,
    time::{Duration, Instant},
};

use portfolio_sync::{Cancel, Endpoint, Error, Event, Identity, PairingCode, PairingEnd};

use crate::common::{Attack, Device, middle, ports, random, say, settings};

const MINUTE: Duration = Duration::from_secs(60);

fn devices() -> [Device; 2] {
    let ports = ports();
    ["Computer", "Phone \u{202e}"].map(|name| Device::new(name, settings(&ports)))
}

/// The code as typed by a user whose connections go through the attacker.
fn through(address: SocketAddr, code: &PairingCode) -> PairingCode {
    let IpAddr::V4(ip) = address.ip() else {
        unreachable!()
    };
    PairingCode::parse(&code.with_first(ip).written()).unwrap()
}

#[test]
fn two_devices_pair_once_with_a_typed_code() {
    let [computer, phone] = devices();
    let code = computer.listener.open_pairing(MINUTE).unwrap();
    let typed = PairingCode::parse(&code.written().to_lowercase()).unwrap();
    let there = phone.endpoint.pair(&typed, &Cancel::default()).unwrap();
    let Event::Paired(here) = computer.event() else {
        panic!("not paired");
    };
    assert_eq!(
        (there.key, &*there.name),
        (computer.endpoint.key(), "Computer")
    );
    assert_eq!((here.key, &*here.name), (phone.endpoint.key(), "Phone"));
    assert_eq!(there.address, computer.address());
    assert_eq!(here.address, phone.address());

    // A code is good for one success.
    let again = phone.endpoint.pair(&typed, &Cancel::default());
    assert_eq!(again, Err(Error::Refused));
}

#[test]
fn a_code_ends_after_its_time_or_when_closed() {
    let [computer, phone] = devices();
    let code = computer
        .listener
        .open_pairing(Duration::from_millis(100))
        .unwrap();
    assert!(matches!(
        computer.event(),
        Event::PairingEnded(PairingEnd::Expired)
    ));
    let pair = |code| phone.endpoint.pair(code, &Cancel::default());
    assert_eq!(pair(&code), Err(Error::Refused));

    let closed = computer.listener.open_pairing(MINUTE).unwrap();
    computer.listener.close_pairing();
    assert_eq!(pair(&closed), Err(Error::Refused));
    assert!(computer.is_quiet());
}

#[test]
fn five_wrong_codes_end_the_pairing() {
    let [computer, phone] = devices();
    let wrong = computer.listener.open_pairing(MINUTE).unwrap();
    let right = computer.listener.open_pairing(MINUTE).unwrap();
    let pair = |code| phone.endpoint.pair(code, &Cancel::default());
    for _ in 0..5 {
        assert_eq!(pair(&wrong), Err(Error::Refused));
    }
    assert!(matches!(
        computer.event(),
        Event::PairingEnded(PairingEnd::TooManyAttempts)
    ));
    assert_eq!(pair(&right), Err(Error::Refused));

    // Fewer do no harm.
    let right = computer.listener.open_pairing(MINUTE).unwrap();
    for _ in 0..4 {
        assert_eq!(pair(&wrong), Err(Error::Refused));
    }
    assert!(pair(&right).is_ok());
}

#[test]
fn a_device_does_not_pair_with_itself() {
    let [computer, _] = devices();
    let code = computer.listener.open_pairing(MINUTE).unwrap();
    let own = computer.endpoint.pair(&code, &Cancel::default());
    assert_eq!(own, Err(Error::SameDevice));
}

#[test]
fn a_stranger_gets_no_answer() {
    let [computer, _phone] = devices();
    let _code = computer.listener.open_pairing(MINUTE).unwrap();
    let address = computer.address();
    let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
    udp.set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    for round in 0..60 {
        let mut bytes = random(round * 5);
        // Half of them announce the protocol properly.
        if round % 2 == 0 {
            let start = [
                b'P',
                b'F',
                b'S',
                b'Y',
                b'N',
                b'C',
                1,
                1 + (round % 6 / 2) as u8,
            ];
            let count = bytes.len().min(8);
            bytes[..count].copy_from_slice(&start[..count]);
        }
        assert_eq!(say(address, &bytes), b"", "{round}");
        udp.send_to(&bytes, address).unwrap();
    }
    assert!(udp.recv(&mut [0; 100]).is_err());
}

#[test]
fn a_pairing_altered_or_cut_on_its_way_fails() {
    let [computer, phone] = devices();
    // Each part of each message: preamble, ephemeral key, tags, static keys, introduction, end.
    let from = [0, 5, 6, 7, 8, 40, 56, 57, 90, 110, 120, 122, 140];
    let to = [0, 31, 32, 80, 95, 96, 97, 100, 130, 141];
    let attacks = [Attack::Alter as fn(usize) -> Attack, Attack::Cut]
        .into_iter()
        .flat_map(|attack| {
            let from = from.map(|at| (attack(at), Attack::Watch));
            let to = to.map(|at| (Attack::Watch, attack(at)));
            from.into_iter().chain(to)
        });
    for (from, to) in attacks {
        let code = computer.listener.open_pairing(MINUTE).unwrap();
        let middle = middle(computer.address(), from, to).0;
        let result = phone
            .endpoint
            .pair(&through(middle, &code), &Cancel::default());
        assert!(
            matches!(
                result,
                Err(Error::Refused | Error::Closed | Error::Damaged | Error::TimedOut)
            ),
            "{from:?} {to:?} {result:?}"
        );
        assert!(!format!("{result:?}").contains("Phone"));
    }
}

#[test]
fn a_recorded_pairing_cannot_be_replayed_and_shows_nothing() {
    let [computer, phone] = devices();
    let code = computer.listener.open_pairing(MINUTE).unwrap();
    let (address, seen) = middle(computer.address(), Attack::Watch, Attack::Watch);
    let paired = phone
        .endpoint
        .pair(&through(address, &code), &Cancel::default());
    assert_eq!(paired.unwrap().key, computer.endpoint.key());
    assert!(matches!(computer.event(), Event::Paired(_)));
    let seen = seen.lock().unwrap().clone();
    let shows = |bytes: &[u8]| seen.windows(bytes.len()).any(|part| part == bytes);
    assert!(!shows(phone.endpoint.key().as_bytes()) && !shows(b"Phone"));
    assert_eq!(say(computer.address(), &seen), b"");
    // Even while the same first message would still be understood.
    let code = computer.listener.open_pairing(MINUTE).unwrap();
    let (address, seen) = middle(computer.address(), Attack::Cut(56), Attack::Watch);
    let _ = phone
        .endpoint
        .pair(&through(address, &code), &Cancel::default());
    let opening = seen.lock().unwrap().clone();
    assert_eq!(
        say(computer.address(), &[opening, vec![0; 200]].concat()).len(),
        96
    );
    assert!(computer.is_quiet());
    assert!(phone.endpoint.pair(&code, &Cancel::default()).is_ok());
}

/// Another version is refused, not negotiated: nobody on the way can lower it.
#[test]
fn another_version_is_refused_and_told_once() {
    let [computer, phone] = devices();
    let code = computer.listener.open_pairing(MINUTE).unwrap();
    let address = middle(computer.address(), Attack::Alter(6), Attack::Watch).0;
    let code = through(address, &code);
    for _ in 0..2 {
        let result = phone.endpoint.pair(&code, &Cancel::default());
        assert_eq!(result, Err(Error::Refused));
    }
    assert!(matches!(computer.event(), Event::OtherVersion));
    assert!(computer.is_quiet());
}

#[test]
fn a_silent_or_slow_stranger_is_dropped_and_others_are_served() {
    let [computer, phone] = devices();
    let address = computer.address();
    let started = Instant::now();
    let slow: Vec<TcpStream> = (0..3)
        .map(|_| TcpStream::connect(address).unwrap())
        .collect();
    for at in 0..8 {
        for mut stream in &slow {
            let _ = stream.write_all(&[at]);
        }
        thread::sleep(Duration::from_millis(100));
    }
    for mut stream in &slow {
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        assert!(!matches!(stream.read(&mut [0]), Ok(1..)));
    }
    assert!(started.elapsed() < Duration::from_secs(3));
    let code = computer.listener.open_pairing(MINUTE).unwrap();
    assert!(phone.endpoint.pair(&code, &Cancel::default()).is_ok());
}

#[test]
fn a_pairing_can_be_cancelled_while_the_other_side_says_nothing() {
    let [computer, phone] = devices();
    let code = computer.listener.open_pairing(MINUTE).unwrap();
    let silent = TcpListener::bind(("127.0.0.3", computer.address().port())).unwrap();
    let cancel = Cancel::default();
    let later = cancel.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(200));
        later.cancel();
    });
    let code = through(silent.local_addr().unwrap(), &code);
    let started = Instant::now();
    assert_eq!(phone.endpoint.pair(&code, &cancel), Err(Error::Cancelled));
    assert!(started.elapsed() < Duration::from_millis(600));

    // Not cancelled, the silent address is given up for the next one of the code.
    let good = computer.listener.open_pairing(MINUTE).unwrap();
    let IpAddr::V4(ip) = silent.local_addr().unwrap().ip() else {
        unreachable!()
    };
    let both = good.with_first(ip);
    assert_eq!(both.addresses().len(), 2);
    assert!(phone.endpoint.pair(&both, &Cancel::default()).is_ok());
}

#[test]
fn nothing_secret_is_shown_for_debugging() {
    let identity = Identity::generate().unwrap();
    let (private, key) = (*identity.private_bytes(), identity.key());
    let endpoint = Endpoint::new(identity, "Computer", [key], settings(&ports()));
    let (listener, _events) = endpoint.listen().unwrap();
    let code = listener.open_pairing(MINUTE).unwrap();
    let shown = format!("{endpoint:?} {listener:?} {code:?} {code:#?} {key:?}").to_uppercase();
    let hex: String = private.iter().map(|byte| format!("{byte:02X}")).collect();
    let decimal = format!("{}, {}, {}", private[0], private[1], private[2]);
    // The secret, without the address and the checksum.
    let written = code.written().replace('-', "");
    for secret in [&hex[..8], &decimal, &code.written()[5..], &written[5..15]] {
        assert!(!shown.contains(secret), "{shown}");
    }
}

#[test]
fn a_second_device_with_the_same_ports_uses_the_next() {
    let [computer, phone] = devices();
    let port = computer.address().port();
    assert_eq!(phone.address().port(), port + 1);
    let settings = settings(&[port]);
    let third = Endpoint::new(Identity::generate().unwrap(), "", [], settings);
    assert!(matches!(third.listen(), Err(Error::PortsTaken)));
    drop(computer);
    let (listener, _events) = third.listen().unwrap();
    assert_eq!(listener.addresses()[0].port(), port);
}
