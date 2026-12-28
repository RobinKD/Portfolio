//! Pairing of two devices and encrypted exchange between them over the local network.
//!
//! The design and its threat model are in `docs/sync.md`. This crate knows nothing of what it carries.

mod address;
#[allow(dead_code, reason = "the next increment uses it")]
mod channel;
mod code;
mod key;
#[allow(dead_code, reason = "the next increment uses it")]
mod message;
#[allow(dead_code, reason = "the next increment uses it")]
mod noise;

use std::io;

pub use address::{DEFAULT_PORTS, Reach, parse_address};
pub use code::{CodeError, PairingCode};
pub use key::{DeviceKey, Identity, KEY_LENGTH};

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Why a pairing or an exchange did not succeed. The texts hold no address, key or code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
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
    /// Not listening, on another network, or behind a firewall.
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
