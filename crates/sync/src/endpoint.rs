//! This device: its key, the devices it knows, and its calls to them.

use std::{
    collections::HashSet,
    net::{IpAddr, SocketAddr, TcpStream},
    sync::{
        Arc, PoisonError, RwLock,
        atomic::{AtomicU16, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use crate::{
    Cancel, DeviceKey, Error, Event, Identity, Listener, PairingCode, Result, Session, Settings,
    calls::{Calls, Lease},
    channel::{Channel, Guard, POLL, Wire},
    discovery,
    message::{self, Message},
    noise::{Handshake, Kind, Proof},
    session::Link,
};

/// Addresses tried at once.
const MAX_ADDRESSES: usize = 12;
/// How long a connection stays good while another address is asked first: the other side gives up soon.
const FRESH: Duration = Duration::from_millis(300);

/// What a call does, to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Trying the addresses given.
    Connecting,
    /// Looking for the device on the local network.
    Searching,
}

/// A device just paired. It can connect only after [`Endpoint::trust`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paired {
    pub key: DeviceKey,
    /// What the other device calls itself, safe to show. Can be empty.
    pub name: String,
    /// Where to find it next time.
    pub address: SocketAddr,
}

/// This device on the local network. Clones are the same device.
#[derive(Debug, Clone)]
pub struct Endpoint {
    pub(crate) inner: Arc<Inner>,
}

#[derive(Debug)]
pub(crate) struct Inner {
    pub identity: Identity,
    name: String,
    pub settings: Settings,
    trusted: RwLock<HashSet<DeviceKey>>,
    pub calls: Calls,
    /// Zero while not listening.
    port: AtomicU16,
}

impl Endpoint {
    /// `name` is what the other device sees of this one in a pairing, `trusted` the devices paired
    /// before.
    #[must_use]
    pub fn new(
        identity: Identity,
        name: &str,
        trusted: impl IntoIterator<Item = DeviceKey>,
        settings: Settings,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                identity,
                name: message::name(name),
                settings,
                trusted: RwLock::new(trusted.into_iter().collect()),
                calls: Calls::default(),
                port: AtomicU16::new(0),
            }),
        }
    }

    #[must_use]
    pub fn key(&self) -> DeviceKey {
        self.inner.identity.key()
    }

    /// Allows sessions with a device, once its key is saved.
    pub fn trust(&self, key: DeviceKey) {
        self.inner
            .trusted
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key);
    }

    /// Ends the access of a device at once, a session under way included.
    pub fn forget(&self, key: &DeviceKey) {
        self.inner
            .trusted
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(key);
    }

    /// Listens until the listener is dropped. What happens comes through the receiver.
    ///
    /// # Errors
    /// If the ports are taken or the system gives no thread. Without a network, it waits for one.
    pub fn listen(&self) -> Result<(Listener, mpsc::Receiver<Event>)> {
        Listener::start(&self.inner)
    }

    /// Pairs with the device that shows this code. Blocks; the other device says when it is done with
    /// [`Event::Paired`].
    ///
    /// # Errors
    /// [`Error::NotFound`] if the device cannot be reached, [`Error::Refused`] if it no longer accepts
    /// the code.
    pub fn pair(&self, code: &PairingCode, cancel: &Cancel) -> Result<Paired> {
        let inner = &*self.inner;
        let checks = || check_cancel(cancel);
        inner.dial(&code.addresses(), &checks, |stream, address| {
            let guard = Guard::new(&checks, inner.settings.handshake);
            let mut wire = Wire::new(stream).map_err(|_| Error::NotFound)?;
            let mut handshake =
                Handshake::start(Kind::Pairing, &inner.identity, Proof::Secret(&code.secret))?;
            handshake.open(&mut wire, &guard).map_err(refused)?;
            if handshake.peer()? == inner.identity.key() {
                return Err(Error::SameDevice);
            }
            let established = handshake.close(&mut wire, &guard)?;
            let mut channel = Channel::new(wire, established.state);
            channel.send(&inner.introduction(), &guard)?;
            // Another device can have used the code in the meantime.
            let answer = channel.receive(&guard).map_err(|error| match error {
                Error::Closed => Error::Refused,
                other => other,
            })?;
            let Message::Introduction { port, name } = answer else {
                return Err(Error::Damaged);
            };
            channel.expect(&Message::Done, &guard)?;
            Ok(Paired {
                key: established.peer,
                name,
                address: inner.address_of(address.ip(), port),
            })
        })
    }

    /// Reaches a paired device at one of the addresses known, else searches the local network. If the
    /// other device calls at the same time, both get the same session.
    ///
    /// # Errors
    /// [`Error::NotFound`] if it is not listening, on another network or behind a firewall: starting
    /// from the other device can then work.
    pub fn connect(
        &self,
        peer: &DeviceKey,
        known: &[SocketAddr],
        cancel: &Cancel,
        stage: &dyn Fn(Stage),
    ) -> Result<Session> {
        let inner = &self.inner;
        if !inner.trusts(peer) {
            return Err(Error::Forgotten);
        }
        inner.calls.begin(*peer)?;
        let link = inner.calls.end(inner.call(peer, known, cancel, stage))?;
        Ok(Session::new(link, Lease::new(Arc::clone(inner))))
    }
}

impl Inner {
    pub(crate) fn trusts(&self, key: &DeviceKey) -> bool {
        self.trusted
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(key)
    }

    pub(crate) fn port(&self) -> u16 {
        self.port.load(Ordering::Relaxed)
    }

    pub(crate) fn set_port(&self, port: u16) {
        self.port.store(port, Ordering::Relaxed);
    }

    pub(crate) fn introduction(&self) -> Message<'static> {
        Message::Introduction {
            port: self.port(),
            name: self.name.clone(),
        }
    }

    /// Where a device that said it listens on this port will be. One that does not listen now will
    /// probably use the first port.
    pub(crate) fn address_of(&self, ip: IpAddr, port: u16) -> SocketAddr {
        let usual = self.settings.ports.first().copied().unwrap_or(port);
        (ip, if port == 0 { usual } else { port }).into()
    }

    fn call(
        &self,
        peer: &DeviceKey,
        known: &[SocketAddr],
        cancel: &Cancel,
        stage: &dyn Fn(Stage),
    ) -> Result<Link> {
        let checks = || self.calls.check(cancel);
        let greet = |stream, address| self.greet(peer, stream, address, &checks);
        stage(Stage::Connecting);
        match self.dial(known, &checks, greet) {
            Err(Error::NotFound) => {
                stage(Stage::Searching);
                let found = discovery::find(self, peer, &checks)?;
                self.dial(&[found], &checks, greet)
            }
            other => other,
        }
    }

    /// The handshake of a session. Anything wrong before the other side is authenticated means that the
    /// device is not at this address.
    fn greet(
        &self,
        peer: &DeviceKey,
        stream: TcpStream,
        address: SocketAddr,
        checks: &dyn Fn() -> Result<()>,
    ) -> Result<Link> {
        let guard = Guard::new(checks, self.settings.handshake);
        let mut wire = Wire::new(stream).map_err(|_| Error::NotFound)?;
        let mut handshake = Handshake::start(Kind::Session, &self.identity, Proof::Key(peer))?;
        match handshake.open(&mut wire, &guard) {
            Err(Error::Closed | Error::TimedOut | Error::Damaged) => {
                checks()?;
                return Err(Error::NotFound);
            }
            other => other?,
        }
        let established = handshake.close(&mut wire, &guard)?;
        let mut channel = Channel::new(wire, established.state);
        // The other device can wait for its own call to fail first.
        let guard = Guard::new(checks, self.settings.message);
        match channel.receive(&guard)? {
            Message::Accept => Ok(Link {
                channel,
                peer: *peer,
                address,
                starts: true,
            }),
            Message::Busy => Err(Error::PeerBusy),
            Message::Unknown => Err(Error::Forgotten),
            _ => Err(Error::Damaged),
        }
    }

    /// Connects to all addresses at once and returns what the first that suits gives.
    fn dial<T>(
        &self,
        addresses: &[SocketAddr],
        checks: &dyn Fn() -> Result<()>,
        mut greet: impl FnMut(TcpStream, SocketAddr) -> Result<T>,
    ) -> Result<T> {
        let (sender, answers) = mpsc::channel();
        for &address in addresses
            .iter()
            .filter(|address| self.settings.reach.includes(address.ip()))
            .take(MAX_ADDRESSES)
        {
            let (sender, time) = (sender.clone(), self.settings.connect);
            // Not waited for: it ends by itself after this time.
            let _ = thread::Builder::new().spawn(move || {
                if let Ok(stream) = TcpStream::connect_timeout(&address, time) {
                    let _ = sender.send((stream, address, Instant::now()));
                }
            });
        }
        drop(sender);
        let mut failure = Error::NotFound;
        loop {
            checks()?;
            match answers.recv_timeout(POLL) {
                Ok((stream, address, since)) => {
                    let stream = if since.elapsed() < FRESH {
                        stream
                    } else {
                        let again = TcpStream::connect_timeout(&address, self.settings.connect);
                        let Ok(stream) = again else { continue };
                        stream
                    };
                    match greet(stream, address) {
                        Err(Error::NotFound) => {}
                        Err(Error::Refused) => failure = Error::Refused,
                        other => return other,
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(failure),
            }
        }
    }
}

fn check_cancel(cancel: &Cancel) -> Result<()> {
    if cancel.is_cancelled() {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

/// A device that does not accept a code closes the connection without a word. One that stays silent is
/// something else at the same address.
fn refused(error: Error) -> Error {
    match error {
        Error::Closed | Error::Damaged => Error::Refused,
        Error::TimedOut => Error::NotFound,
        other => other,
    }
}
