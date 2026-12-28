//! Long-term keys: what a device proves about itself in every session, once paired.

use std::fmt;

use snow::{
    params::DHChoice,
    resolvers::{CryptoResolver, DefaultResolver},
};
use zeroize::Zeroizing;

use crate::{Error, Result};

/// Bytes of a private or public key.
pub const KEY_LENGTH: usize = 32;

/// Public key of a device, which is how it is recognised after pairing. Not a secret, but it never
/// changes: do not show it to others.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeviceKey([u8; KEY_LENGTH]);

impl DeviceKey {
    #[must_use]
    pub const fn from_bytes(bytes: [u8; KEY_LENGTH]) -> Self {
        Self(bytes)
    }

    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; KEY_LENGTH] {
        &self.0
    }
}

/// Only the start: enough to tell two devices apart in a test, not to recognise one from a log.
impl fmt::Debug for DeviceKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DeviceKey({:02x}{:02x}..)", self.0[0], self.0[1])
    }
}

/// The key pair of this device. Whoever has its bytes can pass for this device.
pub struct Identity {
    private: Zeroizing<[u8; KEY_LENGTH]>,
    public: DeviceKey,
}

impl Identity {
    /// # Errors
    /// If the system gives no random numbers.
    pub fn generate() -> Result<Self> {
        let mut private = Zeroizing::new([0; KEY_LENGTH]);
        getrandom::fill(private.as_mut_slice()).map_err(|_| Error::Crypto)?;
        Self::from_bytes(&private)
    }

    /// The key pair whose private key was saved.
    ///
    /// # Errors
    /// If the public key cannot be computed, which does not happen in practice.
    pub fn from_bytes(private: &[u8; KEY_LENGTH]) -> Result<Self> {
        let mut pair = DefaultResolver
            .resolve_dh(&DHChoice::Curve25519)
            .ok_or(Error::Crypto)?;
        pair.set(private);
        let public = pair.pubkey().try_into().map_err(|_| Error::Crypto)?;
        Ok(Self {
            private: Zeroizing::new(*private),
            public: DeviceKey(public),
        })
    }

    /// The private key, to save where only this application reads it.
    #[must_use]
    pub fn private_bytes(&self) -> &[u8; KEY_LENGTH] {
        &self.private
    }

    #[must_use]
    pub const fn key(&self) -> DeviceKey {
        self.public
    }
}

impl fmt::Debug for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Identity({:?})", self.public)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bob's key pair of RFC 7748, section 6.1.
    #[test]
    fn the_public_key_is_the_one_of_the_standard() {
        let bytes = |hex: &str| -> [u8; KEY_LENGTH] {
            std::array::from_fn(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
        };
        let private = bytes("5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb");
        let public = bytes("de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f");
        let identity = Identity::from_bytes(&private).unwrap();
        assert_eq!(identity.key(), DeviceKey::from_bytes(public));
        assert_eq!(identity.private_bytes(), &private);
        assert_ne!(
            Identity::generate().unwrap().key(),
            Identity::generate().unwrap().key()
        );
        assert_eq!(format!("{identity:?}"), "Identity(DeviceKey(de9e..))");
    }
}
