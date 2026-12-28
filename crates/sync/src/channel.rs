//! Reading and writing on a connection with a time limit, and the encrypted messages on top.

use std::{
    io::{ErrorKind, Read, Write},
    net::{Shutdown, TcpStream},
    time::{Duration, Instant},
};

use snow::TransportState;

use crate::{Error, Result, message::Message};

/// How soon a blocked read or write notices that it has to stop.
pub(crate) const POLL: Duration = Duration::from_millis(50);
/// To tell the other side why, before closing.
const FAREWELL: Duration = Duration::from_millis(500);

const HEADER: usize = 2;
const TAG: usize = 16;
/// The largest message of Noise.
const MAX_CIPHER: usize = 65_535;
/// Data that fits in one message, after its type.
pub(crate) const MAX_DATA: usize = MAX_CIPHER - TAG - 1;

/// When to give up on a read or a write.
pub(crate) struct Guard<'a> {
    checks: &'a dyn Fn() -> Result<()>,
    deadline: Instant,
}

impl<'a> Guard<'a> {
    pub(crate) fn new(checks: &'a dyn Fn() -> Result<()>, time: Duration) -> Self {
        Self {
            checks,
            deadline: Instant::now() + time,
        }
    }

    pub(crate) fn check(&self) -> Result<()> {
        (self.checks)()?;
        if Instant::now() >= self.deadline {
            return Err(Error::TimedOut);
        }
        Ok(())
    }
}

/// A connection, not yet encrypted.
pub(crate) struct Wire(TcpStream);

impl Wire {
    pub(crate) fn new(stream: TcpStream) -> Result<Self> {
        stream
            .set_nonblocking(false)
            .and_then(|()| stream.set_nodelay(true))
            .and_then(|()| stream.set_read_timeout(Some(POLL)))
            .and_then(|()| stream.set_write_timeout(Some(POLL)))
            .map_err(|_| Error::Closed)?;
        Ok(Self(stream))
    }

    pub(crate) fn read(&mut self, buffer: &mut [u8], guard: &Guard<'_>) -> Result<()> {
        let mut done = 0;
        while done < buffer.len() {
            guard.check()?;
            done += moved(self.0.read(&mut buffer[done..]))?;
        }
        Ok(())
    }

    pub(crate) fn write(&mut self, bytes: &[u8], guard: &Guard<'_>) -> Result<()> {
        let mut done = 0;
        self.write_from(bytes, &mut done, guard)
    }

    /// Writes from position `done`, and moves it as bytes leave.
    fn write_from(&mut self, bytes: &[u8], done: &mut usize, guard: &Guard<'_>) -> Result<()> {
        while *done < bytes.len() {
            guard.check()?;
            *done += moved(self.0.write(&bytes[*done..]))?;
        }
        Ok(())
    }

    /// Whether something is there to read, without waiting.
    fn has_input(&self) -> Result<bool> {
        let peeked = self.0.set_nonblocking(true).map(|()| self.0.peek(&mut [0]));
        self.0.set_nonblocking(false).map_err(|_| Error::Closed)?;
        Ok(moved(peeked.map_err(|_| Error::Closed)?)? > 0)
    }
}

/// Bytes moved by a read or a write: none if it only ran out of time.
fn moved(result: std::io::Result<usize>) -> Result<usize> {
    match result {
        Ok(0) => Err(Error::Closed),
        Ok(count) => Ok(count),
        Err(error) => match error.kind() {
            ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted => Ok(0),
            _ => Err(Error::Closed),
        },
    }
}

/// An encrypted connection: messages arrive whole, in order and once, or not at all.
pub(crate) struct Channel {
    wire: Wire,
    state: TransportState,
    plain: Vec<u8>,
    outgoing: Vec<u8>,
    /// How much of `outgoing` has left. The rest must leave before another message.
    sent: usize,
    incoming: Vec<u8>,
}

impl Channel {
    pub(crate) fn new(wire: Wire, state: TransportState) -> Self {
        Self {
            wire,
            state,
            plain: Vec::new(),
            outgoing: Vec::new(),
            sent: 0,
            incoming: Vec::new(),
        }
    }

    pub(crate) fn send(&mut self, message: &Message<'_>, guard: &Guard<'_>) -> Result<()> {
        self.plain.clear();
        message.write(&mut self.plain);
        self.outgoing.clear();
        self.outgoing.resize(HEADER + self.plain.len() + TAG, 0);
        self.sent = 0;
        let length = self
            .state
            .write_message(&self.plain, &mut self.outgoing[HEADER..])
            .map_err(|_| Error::Crypto)?;
        let header = u16::try_from(length).map_err(|_| Error::Crypto)?;
        self.outgoing[..HEADER].copy_from_slice(&header.to_be_bytes());
        self.flush(guard)
    }

    fn flush(&mut self, guard: &Guard<'_>) -> Result<()> {
        self.wire.write_from(&self.outgoing, &mut self.sent, guard)
    }

    pub(crate) fn receive(&mut self, guard: &Guard<'_>) -> Result<Message<'_>> {
        let mut header = [0; HEADER];
        self.wire.read(&mut header, guard)?;
        let length = usize::from(u16::from_be_bytes(header));
        if length <= TAG {
            return Err(Error::Damaged);
        }
        self.incoming.resize(length, 0);
        self.wire.read(&mut self.incoming, guard)?;
        self.plain.resize(length, 0);
        let length = self
            .state
            .read_message(&self.incoming, &mut self.plain)
            .map_err(|_| Error::Damaged)?;
        match Message::parse(&self.plain[..length])? {
            Message::Stop => Err(Error::StoppedByPeer),
            message => Ok(message),
        }
    }

    pub(crate) fn expect(&mut self, expected: &Message<'_>, guard: &Guard<'_>) -> Result<()> {
        if self.receive(guard)? == *expected {
            Ok(())
        } else {
            Err(Error::Damaged)
        }
    }

    /// Whether a message has begun to arrive, without waiting.
    pub(crate) fn has_input(&self) -> Result<bool> {
        self.wire.has_input()
    }

    /// Fails if the other side has sent something while it should only listen: that it stops.
    pub(crate) fn check_silence(&mut self, guard: &Guard<'_>) -> Result<()> {
        if self.has_input()? {
            self.receive(guard)?;
            return Err(Error::Damaged);
        }
        Ok(())
    }

    /// Tells the other side something last, as far as it still listens, then closes.
    pub(crate) fn finish(&mut self, message: &Message<'_>) {
        let guard = Guard::new(&|| Ok(()), FAREWELL);
        let told = self
            .flush(&guard)
            .and_then(|()| self.send(message, &guard))
            .is_ok();
        if told && self.wire.0.shutdown(Shutdown::Write).is_ok() {
            // Closing with unread data would discard the message on its way.
            let mut rest = [0; 4096];
            while guard.check().is_ok() && moved(self.wire.0.read(&mut rest)).is_ok() {}
        }
    }
}
