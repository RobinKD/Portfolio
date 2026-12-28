//! Pairing of two devices and encrypted exchange between them over the local network.
//!
//! This crate knows nothing of what it carries.

mod address;
mod code;
mod key;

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
    #[error("a cryptographic operation failed")]
    Crypto,
}
