//! One exchange with a paired device: a stream of bytes each way, one after the other.

use std::{
    fmt,
    io::{self, ErrorKind, Read, Write},
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use crate::{
    Cancel, DeviceKey, Error, Result,
    calls::Lease,
    channel::{Channel, Guard, MAX_DATA},
    endpoint::Inner,
    message::{Hello, Message, is_purpose},
};

/// An authenticated connection to a device.
pub(crate) struct Link {
    pub channel: Channel,
    pub peer: DeviceKey,
    pub address: SocketAddr,
    /// Whether this device connected, which then speaks first.
    pub starts: bool,
}

/// A connection to a paired device, good for one exchange. Only one exists at a time on this device:
/// drop it, or use it, to allow the next.
pub struct Session {
    link: Box<Link>,
    lease: Lease,
}

/// What this device sends, and accepts.
#[derive(Debug, Clone, Copy)]
pub struct Offer<'a> {
    /// What the data is, the same on both devices: at most 32 visible ASCII characters.
    pub purpose: &'a str,
    /// Of the data. The exchange stops before any data if the devices differ.
    pub version: u32,
    /// Bytes that the source gives.
    pub length: u64,
    /// The most bytes to accept.
    pub accept: u64,
    /// The clock of this device, now.
    pub now: SystemTime,
}

/// Bytes so far, and in all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Progress {
    pub sent: u64,
    pub to_send: u64,
    pub received: u64,
    pub to_receive: u64,
}

/// What came from the other device, whole and unaltered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Received {
    pub length: u64,
    /// Seconds the clock of the other device is ahead of this one, negative if behind. Exact to about
    /// the time the slower device took to prepare its data.
    pub clock_ahead: i64,
    /// Where to find the other device next time.
    pub address: SocketAddr,
}

impl Session {
    pub(crate) fn new(link: Link, lease: Lease) -> Self {
        Self {
            link: Box::new(link),
            lease,
        }
    }

    /// The device at the other end, authenticated.
    #[must_use]
    pub const fn peer(&self) -> DeviceKey {
        self.link.peer
    }

    /// Sends `offer.length` bytes of `source` and writes what the other device sends to `sink`.
    ///
    /// Both devices call this. Use what `sink` received only after success: until then it can be cut
    /// short. Success on one device does not promise success on the other, whose connection can still
    /// break on the last message.
    ///
    /// # Errors
    /// If the devices do not offer the same thing in the same version, one of them stops, is too slow
    /// or forgets the other, or the connection breaks.
    pub fn exchange(
        mut self,
        offer: &Offer<'_>,
        source: &mut dyn Read,
        sink: &mut dyn Write,
        cancel: &Cancel,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<Received> {
        let inner = Arc::clone(self.lease.inner());
        let (peer, end) = (self.link.peer, Instant::now() + inner.settings.exchange);
        let checks = || {
            if cancel.is_cancelled() {
                Err(Error::Cancelled)
            } else if !inner.trusts(&peer) {
                Err(Error::Forgotten)
            } else if Instant::now() >= end {
                Err(Error::TimedOut)
            } else {
                Ok(())
            }
        };
        let mut run = Run {
            channel: &mut self.link.channel,
            inner: &inner,
            checks: &checks,
            report: progress,
            progress: Progress {
                to_send: offer.length,
                ..Progress::default()
            },
        };
        let result = run.exchange(
            offer,
            source,
            sink,
            self.link.starts,
            self.link.address.ip(),
        );
        if let Err(
            Error::Cancelled
            | Error::Forgotten
            | Error::Local(_)
            | Error::TooLarge
            | Error::TimedOut
            | Error::Damaged,
        ) = result
        {
            self.link.channel.finish(&Message::Stop);
        }
        result
    }
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Session({:?})", self.link.peer)
    }
}

/// An exchange under way.
struct Run<'a> {
    channel: &'a mut Channel,
    inner: &'a Inner,
    checks: &'a dyn Fn() -> Result<()>,
    report: &'a mut dyn FnMut(Progress),
    progress: Progress,
}

impl<'a> Run<'a> {
    fn exchange(
        &mut self,
        offer: &Offer<'_>,
        source: &mut dyn Read,
        sink: &mut dyn Write,
        starts: bool,
        ip: IpAddr,
    ) -> Result<Received> {
        let mut received = self.greet(offer, ip)?;
        self.progress.to_receive = received.length;
        if starts {
            self.send(source)?;
            self.receive(sink)?;
            self.channel.send(&Message::Done, &self.guard())?;
        } else {
            self.receive(sink)?;
            self.send(source)?;
            self.channel.expect(&Message::Done, &self.turn())?;
        }
        received.length = self.progress.received;
        Ok(received)
    }

    /// Compares what both devices offer.
    fn greet(&mut self, offer: &Offer<'_>, ip: IpAddr) -> Result<Received> {
        if !is_purpose(offer.purpose) {
            return Err(Error::Local(ErrorKind::InvalidInput));
        }
        let began = Instant::now();
        // A device that stopped while this one prepared its data has said so before closing.
        let early = if self.channel.has_input()? {
            let hello = self.receive_hello()?;
            self.channel.check_silence(&self.guard())?;
            Some(hello)
        } else {
            None
        };
        let hello = Hello {
            port: self.inner.port(),
            time: seconds(offer.now),
            version: offer.version,
            length: offer.length,
            purpose: offer.purpose.to_owned(),
        };
        self.channel.send(&Message::Hello(hello), &self.guard())?;
        let theirs = match early {
            Some(hello) => hello,
            None => self.receive_hello()?,
        };
        if theirs.purpose != offer.purpose {
            return Err(Error::OtherPurpose);
        }
        if theirs.version != offer.version {
            return Err(Error::OtherVersion {
                ours: offer.version,
                theirs: theirs.version,
            });
        }
        if theirs.length > offer.accept {
            return Err(Error::TooLarge);
        }
        let now = seconds(offer.now.checked_add(began.elapsed()).unwrap_or(offer.now));
        Ok(Received {
            length: theirs.length,
            clock_ahead: theirs.time.saturating_sub(now),
            address: self.inner.address_of(ip, theirs.port),
        })
    }

    fn receive_hello(&mut self) -> Result<Hello> {
        let guard = self.turn();
        match self.channel.receive(&guard)? {
            Message::Hello(hello) => Ok(hello),
            _ => Err(Error::Damaged),
        }
    }

    fn send(&mut self, source: &mut dyn Read) -> Result<()> {
        let mut buffer = vec![0; MAX_DATA];
        let mut left = self.progress.to_send;
        while left > 0 {
            let size = usize::try_from(left).map_or(MAX_DATA, |left| left.min(MAX_DATA));
            let data = &mut buffer[..size];
            source.read_exact(data).map_err(local)?;
            let guard = self.guard();
            self.channel.check_silence(&guard)?;
            self.channel.send(&Message::Data(data), &guard)?;
            let count = u64::try_from(size).map_err(|_| Error::Crypto)?;
            left -= count;
            self.progress.sent += count;
            (self.report)(self.progress);
        }
        self.channel.send(&Message::End, &self.guard())
    }

    fn receive(&mut self, sink: &mut dyn Write) -> Result<()> {
        let mut guard = self.turn();
        loop {
            match self.channel.receive(&guard)? {
                Message::Data(data) => {
                    let count = u64::try_from(data.len()).map_err(|_| Error::Damaged)?;
                    if count > self.progress.to_receive - self.progress.received {
                        return Err(Error::Damaged);
                    }
                    sink.write_all(data).map_err(local)?;
                    self.progress.received += count;
                    (self.report)(self.progress);
                }
                Message::End if self.progress.received == self.progress.to_receive => {
                    return Ok(());
                }
                _ => return Err(Error::Damaged),
            }
            guard = self.guard();
        }
    }

    /// For the first message after this device has sent something: megabytes can still be on their way to
    /// the other device, which on a slow wifi takes longer than one message.
    fn turn(&self) -> Guard<'a> {
        Guard::new(self.checks, self.inner.settings.prepare)
    }

    fn guard(&self) -> Guard<'a> {
        Guard::new(self.checks, self.inner.settings.message)
    }
}

fn local(error: io::Error) -> Error {
    Error::Local(error.kind())
}

/// Since 1970, negative before.
fn seconds(time: SystemTime) -> i64 {
    let whole = |time: Duration| i64::try_from(time.as_secs()).unwrap_or(i64::MAX);
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => whole(after),
        Err(before) => -whole(before.duration()),
    }
}

#[cfg(test)]
mod tests {
    use std::{
        net::{TcpListener, TcpStream},
        thread,
    };

    use super::*;
    use crate::{
        Endpoint, Identity, Settings,
        channel::Wire,
        noise::{Handshake, Kind, OPENING, Proof},
    };

    fn hello(length: u64) -> Message<'static> {
        Message::Hello(Hello {
            port: 1,
            time: 1_000,
            version: 1,
            length,
            purpose: "test".to_owned(),
        })
    }

    /// What a device gets from a paired one that sends these messages, whatever it receives itself.
    fn exchange_with(messages: &[Message<'_>]) -> (Result<Received>, Vec<u8>) {
        let free = || Ok(());
        let guard = Guard::new(&free, Duration::from_secs(5));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let (one, two) = (Identity::generate().unwrap(), Identity::generate().unwrap());
        let (key, address) = (one.key(), listener.local_addr().unwrap());
        let endpoint = Endpoint::new(one, "", [two.key()], Settings::default());
        thread::scope(|scope| {
            scope.spawn(|| {
                let guard = Guard::new(&free, Duration::from_secs(5));
                let mut wire = Wire::new(TcpStream::connect(address).unwrap()).unwrap();
                let mut start = Handshake::start(Kind::Session, &two, Proof::Key(&key)).unwrap();
                start.open(&mut wire, &guard).unwrap();
                let state = start.close(&mut wire, &guard).unwrap().state;
                let mut channel = Channel::new(wire, state);
                for message in messages {
                    if *message == Message::Done {
                        while !matches!(channel.receive(&guard), Ok(Message::End) | Err(_)) {}
                    }
                    let _ = channel.send(message, &guard);
                    if matches!(message, Message::Hello(_)) {
                        let _ = channel.receive(&guard);
                    }
                }
                while channel.receive(&guard).is_ok() {}
            });
            let mut wire = Wire::new(listener.accept().unwrap().0).unwrap();
            let mut opening = [0; OPENING];
            wire.read(&mut opening, &guard).unwrap();
            let inner = &endpoint.inner;
            let mut answer =
                Handshake::answer(Kind::Session, &inner.identity, Proof::Later).unwrap();
            answer.read_opening(&opening).unwrap();
            let established = answer.accept(&mut wire, &guard).unwrap();
            let link = Link {
                channel: Channel::new(wire, established.state),
                peer: established.peer,
                address,
                starts: false,
            };
            let offer = Offer {
                purpose: "test",
                version: 1,
                length: 2,
                accept: 10,
                now: UNIX_EPOCH + Duration::from_secs(700),
            };
            let mut sink = Vec::new();
            let result = Session::new(link, Lease::new(Arc::clone(inner))).exchange(
                &offer,
                &mut &b"ok"[..],
                &mut sink,
                &Cancel::default(),
                &mut |_| {},
            );
            (result, sink)
        })
    }

    #[test]
    fn a_paired_device_cannot_break_the_protocol() {
        use Message::{Accept, Data, Done, End, Stop};
        let (result, sink) = exchange_with(&[hello(3), Data(b"ab"), Data(b"c"), End, Done]);
        let received = result.unwrap();
        assert_eq!((received.length, sink), (3, b"abc".to_vec()));
        assert_eq!(received.clock_ahead, 300);
        assert_eq!(received.address, "127.0.0.1:1".parse().unwrap());
        for (messages, error) in [
            (&[hello(11)][..], Error::TooLarge),
            (&[hello(3), Data(b"abcd")], Error::Damaged),
            (&[hello(3), Data(b"ab"), End], Error::Damaged),
            (&[hello(3), Data(b"abc"), Data(b"d")], Error::Damaged),
            (&[hello(3), Data(b"abc"), Accept], Error::Damaged),
            (&[hello(3), hello(3)], Error::Damaged),
            (&[hello(3), Data(b"ab"), Stop], Error::StoppedByPeer),
            (&[hello(3), Data(b"abc"), End, Accept], Error::Damaged),
            (&[Data(b"abc")], Error::Damaged),
        ] {
            assert_eq!(exchange_with(messages).0, Err(error), "{messages:?}");
        }
    }

    /// Whatever a paired device says, in whatever order, it gets an error unless it follows the protocol.
    #[test]
    fn random_messages_of_a_paired_device_are_refused_or_make_sense() {
        let run = |mut seed: u32| {
            let mut next = |below: u32| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 8) % below
            };
            for _ in 0..12 {
                let mut messages = vec![hello(u64::from(next(4)))];
                for _ in 0..next(6) {
                    messages.push(match next(9) {
                        0 => Message::Accept,
                        1 => Message::Busy,
                        2 | 3 => Message::End,
                        4 => hello(u64::MAX),
                        5 => Message::Introduction {
                            port: 0,
                            name: String::new(),
                        },
                        _ => Message::Data(b"a"),
                    });
                }
                if messages.last() == Some(&Message::End) {
                    messages.push(Message::Done);
                }
                // Else the device would wait for more.
                messages.push(Message::Stop);
                let (result, sink) = exchange_with(&messages);
                if let Ok(received) = result {
                    let count = sink.len();
                    assert_eq!(messages[0], hello(received.length), "{messages:?}");
                    assert_eq!(u64::try_from(count), Ok(received.length));
                    let data = &messages[1..=count];
                    assert!(data.iter().all(|sent| *sent == Message::Data(b"a")));
                    let end = [Message::End, Message::Done];
                    assert_eq!(messages[count + 1..count + 3], end);
                }
            }
        };
        thread::scope(|scope| {
            for seed in 1..=8 {
                scope.spawn(move || run(seed));
            }
        });
    }
}
