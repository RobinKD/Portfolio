use std::{
    io::{Read, Write},
    net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU16, Ordering},
        mpsc::Receiver,
    },
    thread,
    time::Duration,
};

use portfolio_sync::{Endpoint, Event, Identity, Listener, Reach, Settings};

/// Ports no other test uses, below those the system gives to outgoing connections.
pub fn ports() -> Vec<u16> {
    static NEXT: AtomicU16 = AtomicU16::new(21_000);
    std::iter::repeat_with(|| NEXT.fetch_add(1, Ordering::Relaxed))
        .filter(|&port| TcpListener::bind(("127.0.0.1", port)).is_ok())
        .take(3)
        .collect()
}

pub fn settings(ports: &[u16]) -> Settings {
    Settings {
        reach: Reach::Loopback,
        ports: ports.to_vec(),
        connect: Duration::from_secs(1),
        handshake: Duration::from_secs(1),
        prepare: Duration::from_secs(5),
        message: Duration::from_secs(5),
        exchange: Duration::from_secs(60),
    }
}

/// A device that listens.
pub struct Device {
    pub endpoint: Endpoint,
    pub listener: Listener,
    events: Mutex<Receiver<Event>>,
}

impl Device {
    pub fn new(name: &str, settings: Settings) -> Self {
        let endpoint = Endpoint::new(Identity::generate().unwrap(), name, [], settings);
        let (listener, events) = endpoint.listen().unwrap();
        Self {
            endpoint,
            listener,
            events: Mutex::new(events),
        }
    }

    pub fn address(&self) -> SocketAddr {
        self.listener.addresses()[0]
    }

    pub fn event_within(&self, time: u64) -> Option<Event> {
        let events = self.events.lock().unwrap();
        events.recv_timeout(Duration::from_millis(time)).ok()
    }

    pub fn event(&self) -> Event {
        self.event_within(8000).unwrap()
    }

    pub fn is_quiet(&self) -> bool {
        self.event_within(300).is_none()
    }
}

/// What the attacker does with the bytes of one direction.
#[derive(Clone, Copy, Debug)]
pub enum Attack {
    Watch,
    /// Changes the byte at this position.
    Alter(usize),
    /// Cuts the connection after so many bytes.
    Cut(usize),
}

/// At another address of the loopback.
fn bind_beside(port: u16) -> TcpListener {
    (2..255)
        .find_map(|last| TcpListener::bind((Ipv4Addr::new(127, 0, 1, last), port)).ok())
        .unwrap()
}

/// A device in the middle: `from` applies to what the side that connects sends, `to` to the answers.
/// Returns its address and what it has seen of the first direction.
pub fn middle(target: SocketAddr, from: Attack, to: Attack) -> (SocketAddr, Arc<Mutex<Vec<u8>>>) {
    // On the port of the target, which is the one in the codes.
    let listener = bind_beside(target.port());
    let address = listener.local_addr().unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    thread::spawn(move || {
        while let Ok((inside, _)) = listener.accept() {
            let outside = TcpStream::connect(target).unwrap();
            let (inside2, outside2) = (inside.try_clone().unwrap(), outside.try_clone().unwrap());
            let log = Arc::clone(&log);
            thread::spawn(move || relay(inside, outside, from, &log));
            thread::spawn(move || relay(outside2, inside2, to, &Mutex::default()));
        }
    });
    (address, seen)
}

fn relay(mut from: TcpStream, mut to: TcpStream, attack: Attack, log: &Mutex<Vec<u8>>) {
    let mut buffer = [0; 32_768];
    let mut position = 0;
    while let Ok(count @ 1..) = from.read(&mut buffer) {
        let mut bytes = buffer[..count].to_vec();
        let mut is_cut = false;
        match attack {
            Attack::Alter(at) if (position..position + count).contains(&at) => {
                bytes[at - position] ^= 1;
            }
            Attack::Cut(at) if position + count > at => {
                bytes.truncate(at - position);
                is_cut = true;
            }
            _ => {}
        }
        position += count;
        log.lock().unwrap().extend_from_slice(&bytes);
        if to.write_all(&bytes).is_err() {
            break;
        }
        if is_cut {
            let _ = from.shutdown(Shutdown::Both);
            break;
        }
    }
    let _ = to.shutdown(Shutdown::Write);
}

/// What a stranger gets for these bytes, until the connection closes.
pub fn say(to: SocketAddr, bytes: &[u8]) -> Vec<u8> {
    let mut stream = TcpStream::connect(to).unwrap();
    let _ = stream.write_all(bytes);
    let _ = stream.shutdown(Shutdown::Write);
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    answer
}

/// Always the same sequence.
pub fn random(length: usize) -> Vec<u8> {
    let mut seed: u64 = 0x9E37_79B9_7F4A_7C15 ^ length as u64;
    let mut bytes = Vec::with_capacity(length + 8);
    while bytes.len() < length {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        bytes.extend_from_slice(&seed.to_le_bytes());
    }
    bytes.truncate(length);
    bytes
}
