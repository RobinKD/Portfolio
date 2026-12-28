//! Accepting the other device.

use std::{
    collections::HashMap,
    fmt,
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use crate::{
    Error, Paired, PairingCode, Result, Session,
    calls::admit,
    channel::{Channel, Guard, POLL, Wire},
    code::Secret,
    endpoint::Inner,
    message::Message,
    noise::{Announced, Handshake, Kind, OPENING, Proof},
    session::Link,
};

/// Connections not yet authenticated, in all and from one address.
const MAX_GUESTS: usize = 8;
const MAX_GUESTS_PER_ADDRESS: usize = 3;
/// Wrong codes before the pairing is closed.
const MAX_ATTEMPTS: u8 = 5;
/// Searches answered at each turn, so that a flood costs little.
const MAX_SEARCHES: usize = 8;
/// How soon a new network is noticed.
const REFRESH: Duration = Duration::from_secs(3);
/// Events not yet taken by the application. More are dropped.
const MAX_EVENTS: usize = 16;

/// What happens while listening.
#[derive(Debug)]
#[non_exhaustive]
pub enum Event {
    /// A paired device has connected and expects an exchange now. Until it is exchanged or dropped, also
    /// while it waits in the receiver, this device is busy for every other session.
    Session(Session),
    /// The code was used. The device must still be trusted.
    Paired(Paired),
    /// The code is no longer accepted, and no device was paired.
    PairingEnded(PairingEnd),
    /// Something announced another version of the protocol: probably a device to update, but anyone on
    /// the network can say so. Told once.
    OtherVersion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingEnd {
    Expired,
    TooManyAttempts,
    /// The connection broke after the code was used.
    Interrupted,
}

/// Listens until dropped. Sessions already given to the application go on.
pub struct Listener {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

struct Shared {
    inner: Arc<Inner>,
    is_stopped: AtomicBool,
    addresses: Mutex<Vec<Ipv4Addr>>,
    pairing: Mutex<Option<Pairing>>,
    guests: Mutex<HashMap<IpAddr, usize>>,
    events: mpsc::SyncSender<Event>,
    told_version: AtomicBool,
}

struct Pairing {
    secret: Secret,
    end: Instant,
    attempts_left: u8,
}

/// Both sockets of one address, on the same port.
struct Bound {
    ip: Ipv4Addr,
    connections: TcpListener,
    searches: UdpSocket,
}

impl Listener {
    pub(crate) fn start(inner: &Arc<Inner>) -> Result<(Self, mpsc::Receiver<Event>)> {
        let (events, receiver) = mpsc::sync_channel(MAX_EVENTS);
        let shared = Arc::new(Shared {
            inner: Arc::clone(inner),
            is_stopped: AtomicBool::new(false),
            addresses: Mutex::default(),
            pairing: Mutex::default(),
            guests: Mutex::default(),
            events,
            told_version: AtomicBool::new(false),
        });
        let mut bound = Vec::new();
        shared.refresh(&mut bound)?;
        let running = Arc::clone(&shared);
        let thread = thread::Builder::new()
            .spawn(move || running.run(bound))
            .map_err(|error| Error::Local(error.kind()))?;
        let listener = Self {
            shared,
            thread: Some(thread),
        };
        Ok((listener, receiver))
    }

    /// Where this device can be reached now, the best address first.
    #[must_use]
    pub fn addresses(&self) -> Vec<SocketAddr> {
        let port = self.shared.inner.port();
        lock(&self.shared.addresses)
            .iter()
            .map(|&ip| (ip, port).into())
            .collect()
    }

    /// Accepts one new device during this time, if it knows the code. Replaces an earlier code. The code
    /// holds the addresses of now: open another if [`Self::addresses`] changes. The time stands still
    /// while the device sleeps.
    ///
    /// # Errors
    /// [`Error::NoNetwork`] if this device has no address on a local network.
    pub fn open_pairing(&self, time: Duration) -> Result<PairingCode> {
        let addresses = lock(&self.shared.addresses).clone();
        let code = PairingCode::new(&addresses, self.shared.inner.port())?;
        *lock(&self.shared.pairing) = Some(Pairing {
            secret: code.secret.clone(),
            end: Instant::now() + time,
            attempts_left: MAX_ATTEMPTS,
        });
        Ok(code)
    }

    /// Refuses the code from now on. A device that has just used it is still told with
    /// [`Event::Paired`].
    pub fn close_pairing(&self) {
        *lock(&self.shared.pairing) = None;
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.shared.is_stopped.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl fmt::Debug for Listener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Listener({:?})", self.addresses())
    }
}

impl Shared {
    fn run(self: &Arc<Self>, mut bound: Vec<Bound>) {
        let mut refreshed = Instant::now();
        while self.check().is_ok() {
            for sockets in &bound {
                for _ in 0..MAX_GUESTS {
                    let Ok((stream, address)) = sockets.connections.accept() else {
                        break;
                    };
                    self.welcome(stream, address);
                }
                self.answer_searches(&sockets.searches);
            }
            self.expire_pairing();
            if refreshed.elapsed() > REFRESH {
                // If it fails, the next turn tries again.
                let _ = self.refresh(&mut bound);
                refreshed = Instant::now();
            }
            thread::sleep(POLL);
        }
        self.inner.set_port(0);
    }

    fn check(&self) -> Result<()> {
        if self.is_stopped.load(Ordering::Relaxed) {
            Err(Error::Cancelled)
        } else {
            Ok(())
        }
    }

    /// Follows the addresses of this device, always on the same port.
    fn refresh(&self, bound: &mut Vec<Bound>) -> Result<()> {
        let ips = self.inner.settings.reach.addresses();
        bound.retain(|sockets| ips.contains(&sockets.ip));
        let new: Vec<Ipv4Addr> = ips
            .iter()
            .copied()
            .filter(|&ip| bound.iter().all(|sockets| sockets.ip != ip))
            .collect();
        let mut result = Ok(());
        if !new.is_empty() {
            let current = self.inner.port();
            let ports = if current == 0 {
                self.inner.settings.ports.clone()
            } else {
                vec![current]
            };
            let found = ports.into_iter().find_map(|port| {
                let sockets: Vec<Bound> = new.iter().filter_map(|&ip| bind(ip, port)).collect();
                (!sockets.is_empty()).then_some((port, sockets))
            });
            match found {
                Some((port, sockets)) => {
                    self.inner.set_port(port);
                    bound.extend(sockets);
                }
                None => result = Err(Error::PortsTaken),
            }
        }
        *lock(&self.addresses) = ips
            .into_iter()
            .filter(|ip| bound.iter().any(|sockets| sockets.ip == *ip))
            .collect();
        result
    }

    /// Talks to a new connection in a thread of its own, unless there are already too many.
    fn welcome(self: &Arc<Self>, stream: TcpStream, address: SocketAddr) {
        if !self.inner.settings.reach.includes(address.ip()) {
            return;
        }
        let Some(place) = Place::take(self, address.ip()) else {
            return;
        };
        let _ = thread::Builder::new().spawn(move || {
            // Errors stay here: a stranger can cause them at will.
            let _ = place.0.serve(stream, address);
        });
    }

    /// Says nothing to a side that has not proved it knows the code or the key of this device, and does
    /// not show whether a code is accepted now.
    fn serve(&self, stream: TcpStream, address: SocketAddr) -> Result<()> {
        let since = Instant::now();
        let checks = || self.check();
        let guard = Guard::new(&checks, self.inner.settings.handshake);
        let mut wire = Wire::new(stream)?;
        let mut opening = [0; OPENING];
        wire.read(&mut opening, &guard)?;
        match Kind::announced(&opening) {
            Announced::This(Kind::Pairing) => self.pair(wire, address, &opening, &guard),
            Announced::This(Kind::Session) => {
                self.receive_call(wire, address, &opening, since, &guard)
            }
            Announced::OtherVersion => {
                if !self.told_version.swap(true, Ordering::Relaxed) {
                    self.tell(Event::OtherVersion);
                }
                Ok(())
            }
            Announced::This(Kind::Search) | Announced::Other => Ok(()),
        }
    }

    fn pair(
        &self,
        mut wire: Wire,
        address: SocketAddr,
        opening: &[u8; OPENING],
        guard: &Guard<'_>,
    ) -> Result<()> {
        let inner = &*self.inner;
        let secret = lock(&self.pairing)
            .as_ref()
            .filter(|pairing| Instant::now() < pairing.end)
            .map(|pairing| pairing.secret.clone())
            .ok_or(Error::Refused)?;
        let mut handshake =
            Handshake::answer(Kind::Pairing, &inner.identity, Proof::Secret(&secret))?;
        if handshake.read_opening(opening).is_err() {
            self.count_attempt(&secret);
            return Err(Error::Refused);
        }
        let established = handshake.accept(&mut wire, guard)?;
        if established.peer == inner.identity.key() {
            return Err(Error::SameDevice);
        }
        if !self.use_code(&secret) {
            return Err(Error::Refused);
        }
        let mut channel = Channel::new(wire, established.state);
        let introduced = channel
            .send(&inner.introduction(), guard)
            .and_then(|()| match channel.receive(guard)? {
                Message::Introduction { port, name } => Ok((port, name)),
                _ => Err(Error::Damaged),
            })
            .and_then(|introduction| {
                channel.send(&Message::Done, guard)?;
                Ok(introduction)
            });
        self.tell(match introduced {
            Ok((port, name)) => Event::Paired(Paired {
                key: established.peer,
                name,
                address: inner.address_of(address.ip(), port),
            }),
            Err(_) => Event::PairingEnded(PairingEnd::Interrupted),
        });
        Ok(())
    }

    /// Whether this code was still good. It no longer is.
    fn use_code(&self, secret: &Secret) -> bool {
        let mut pairing = lock(&self.pairing);
        let is_good = pairing
            .as_ref()
            .is_some_and(|pairing| pairing.secret == *secret && Instant::now() < pairing.end);
        if is_good {
            *pairing = None;
        }
        is_good
    }

    fn count_attempt(&self, secret: &Secret) {
        let mut pairing = lock(&self.pairing);
        if let Some(open) = pairing.as_mut().filter(|open| open.secret == *secret) {
            open.attempts_left = open.attempts_left.saturating_sub(1);
            if open.attempts_left == 0 {
                *pairing = None;
                self.tell(Event::PairingEnded(PairingEnd::TooManyAttempts));
            }
        }
    }

    fn expire_pairing(&self) {
        let mut pairing = lock(&self.pairing);
        if pairing
            .as_ref()
            .is_some_and(|open| Instant::now() >= open.end)
        {
            *pairing = None;
            self.tell(Event::PairingEnded(PairingEnd::Expired));
        }
    }

    fn receive_call(
        &self,
        mut wire: Wire,
        address: SocketAddr,
        opening: &[u8; OPENING],
        since: Instant,
        guard: &Guard<'_>,
    ) -> Result<()> {
        let mut handshake = Handshake::answer(Kind::Session, &self.inner.identity, Proof::Later)?;
        handshake.read_opening(opening)?;
        let established = handshake.accept(&mut wire, guard)?;
        let mut channel = Channel::new(wire, established.state);
        if !self.inner.trusts(&established.peer) {
            channel.finish(&Message::Unknown);
            return Err(Error::Forgotten);
        }
        let link = Link {
            channel,
            peer: established.peer,
            address,
            starts: false,
        };
        if let Some(session) = admit(&self.inner, link, since, &|| self.check()) {
            self.tell(Event::Session(session));
        }
        Ok(())
    }

    /// Answers the devices that know the key of this one. The answer is shorter than the question.
    fn answer_searches(&self, socket: &UdpSocket) {
        let mut question = [0; OPENING + 1];
        for _ in 0..MAX_SEARCHES {
            let Ok((length, from)) = socket.recv_from(&mut question) else {
                return;
            };
            let Some(opening) = question.first_chunk().filter(|_| length == OPENING) else {
                continue;
            };
            if !self.inner.settings.reach.includes(from.ip())
                || Kind::announced(opening) != Announced::This(Kind::Search)
            {
                continue;
            }
            let answer = Handshake::answer(Kind::Search, &self.inner.identity, Proof::Later)
                .and_then(|mut handshake| {
                    handshake.read_opening(opening)?;
                    handshake.search_answer()
                });
            if let Ok(answer) = answer {
                let _ = socket.send_to(&answer, from);
            }
        }
    }

    /// An application that no longer takes events loses them: a session is then closed.
    fn tell(&self, event: Event) {
        let _ = self.events.try_send(event);
    }
}

/// One of the few connections served at a time, given back when dropped.
struct Place(Arc<Shared>, IpAddr);

impl Place {
    fn take(shared: &Arc<Shared>, ip: IpAddr) -> Option<Self> {
        let mut guests = lock(&shared.guests);
        let count = guests.get(&ip).copied().unwrap_or(0);
        if count >= MAX_GUESTS_PER_ADDRESS || guests.values().sum::<usize>() >= MAX_GUESTS {
            return None;
        }
        guests.insert(ip, count + 1);
        Some(Self(Arc::clone(shared), ip))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut guests = lock(&self.0.guests);
        if let Some(count) = guests.get_mut(&self.1) {
            *count -= 1;
            if *count == 0 {
                guests.remove(&self.1);
            }
        }
    }
}

fn bind(ip: Ipv4Addr, port: u16) -> Option<Bound> {
    let connections = TcpListener::bind((ip, port)).ok()?;
    let searches = UdpSocket::bind((ip, port)).ok()?;
    connections.set_nonblocking(true).ok()?;
    searches.set_nonblocking(true).ok()?;
    Some(Bound {
        ip,
        connections,
        searches,
    })
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
