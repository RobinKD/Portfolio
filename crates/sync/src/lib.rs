//! Pairing of two devices and encrypted exchange between them over the local network.
//!
//! The design and its threat model are in `docs/sync.md`. This crate knows nothing of what it carries.
//! Its calls block and can be cancelled from another thread with [`Cancel`].
//!
//! An [`Endpoint`] is this device. [`Endpoint::listen`] accepts the other one, [`Endpoint::pair`] reads
//! the code it shows, [`Endpoint::connect`] reaches it once paired, and [`Session::exchange`] sends one
//! stream of bytes each way.

mod address;
mod calls;
mod channel;
mod code;
mod discovery;
mod endpoint;
mod key;
mod listener;
mod message;
mod noise;
mod session;

use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

pub use address::{DEFAULT_PORTS, Reach, parse_address};
pub use code::{CodeError, PairingCode, QrImage};
pub use endpoint::{Endpoint, Paired, Stage};
pub use key::{DeviceKey, Identity, KEY_LENGTH};
pub use listener::{Event, Listener, PairingEnd};
pub use session::{Offer, Progress, Received, Session};

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Why a pairing or an exchange did not succeed. The texts hold no address, key or code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// Without a private IPv4 address on a wifi or wired network. One with only IPv6 does not count.
    #[error("this device is not on a local network")]
    NoNetwork,
    #[error("the ports of the synchronisation are taken")]
    PortsTaken,
    #[error("a cryptographic operation failed")]
    Crypto,
    #[error("cancelled")]
    Cancelled,
    #[error("the other device stopped")]
    StoppedByPeer,
    /// Not listening, on another network, behind a firewall, or with another version of the protocol,
    /// which only the other device can tell: [`Event::OtherVersion`].
    #[error("the other device was not found")]
    NotFound,
    /// The code is wrong, expired or used, or the versions of the protocol differ.
    #[error("the other device refused the code")]
    Refused,
    #[error("one of the devices no longer knows the other")]
    Forgotten,
    #[error("a synchronisation is already under way on this device")]
    Busy,
    #[error("a synchronisation is already under way on the other device")]
    PeerBusy,
    #[error("the code comes from this device")]
    SameDevice,
    #[error("the versions of the data differ: {ours} here, {theirs} on the other device")]
    OtherVersion { ours: u32, theirs: u32 },
    #[error("the other device offers something else")]
    OtherPurpose,
    #[error("the other device sends more than allowed")]
    TooLarge,
    #[error("the other device is too slow")]
    TimedOut,
    #[error("the connection was interrupted")]
    Closed,
    #[error("a message was altered or does not follow the protocol")]
    Damaged,
    #[error("the data could not be read or written on this device: {0}")]
    Local(io::ErrorKind),
}

/// Stops what it was given to, from any thread.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// How an [`Endpoint`] uses the network. The defaults suit the application.
#[derive(Debug, Clone)]
pub struct Settings {
    pub reach: Reach,
    /// To listen on, the first one free, and to search.
    pub ports: Vec<u16>,
    /// To reach an address.
    pub connect: Duration,
    /// For the whole handshake, before which the other side is unknown.
    pub handshake: Duration,
    /// For the other device to have its data ready, and to receive all of it before it answers.
    pub prepare: Duration,
    /// For each message of at most 64 KiB.
    pub message: Duration,
    /// For a whole exchange.
    pub exchange: Duration,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            reach: Reach::default(),
            ports: DEFAULT_PORTS.to_vec(),
            connect: Duration::from_secs(3),
            handshake: Duration::from_secs(5),
            prepare: Duration::from_secs(60),
            message: Duration::from_secs(20),
            exchange: Duration::from_secs(15 * 60),
        }
    }
}
