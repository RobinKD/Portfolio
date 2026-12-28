//! The handshakes, all from the Noise protocol framework as implemented by `snow`:
//!
//! - pairing, `XXpsk0`: both must know the secret of the code from the first message on, then exchange
//!   their public keys;
//! - session and search, `XK`: the side that connects already knows the public key of the other, whose
//!   answer depends on it, and shows its own key only at the end.
//!
//! Every message has a fixed size, so there is nothing to parse before the other side is authenticated.

use snow::{Builder, HandshakeState, TransportState};

use crate::{
    DeviceKey, Error, Identity, Result,
    channel::{Guard, Wire},
    code::Secret,
};

const PAIRING: &str = "Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s";
const SESSION: &str = "Noise_XK_25519_ChaChaPoly_BLAKE2s";

const NAME: &[u8; 6] = b"PFSYNC";
/// Of the protocol. A change of anything in this crate that another version cannot read raises it.
const VERSION: u8 = 1;

const PREAMBLE: usize = NAME.len() + 2;
/// The preamble and the first message.
pub(crate) const OPENING: usize = PREAMBLE + 48;
/// The second message of a search, and of a session.
pub(crate) const ANSWER: usize = 48;
/// The second message of a pairing, with the public key of the sender.
const PAIRING_ANSWER: usize = ANSWER + 48;
const CLOSING: usize = 64;

/// Completes the 10 random bytes of a code to the 32 of a Noise pre-shared key.
const SECRET_LABEL: &[u8; 22] = b"portfolio sync pairing";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Pairing = 1,
    Session = 2,
    Search = 3,
}

/// What the first bytes of a connection announce.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Announced {
    This(Kind),
    OtherVersion,
    Other,
}

impl Kind {
    /// Sent in clear, and bound into the handshake: changing it makes the handshake fail.
    const fn preamble(self) -> [u8; PREAMBLE] {
        let [a, b, c, d, e, f] = *NAME;
        [a, b, c, d, e, f, VERSION, self as u8]
    }

    pub(crate) fn announced(opening: &[u8; OPENING]) -> Announced {
        let known = [Self::Pairing, Self::Session, Self::Search];
        if let Some(kind) = known
            .into_iter()
            .find(|kind| opening.starts_with(&kind.preamble()))
        {
            Announced::This(kind)
        } else if opening.starts_with(NAME) {
            Announced::OtherVersion
        } else {
            Announced::Other
        }
    }
}

/// What authenticates the other side before its key is known, or instead.
#[derive(Clone, Copy)]
pub(crate) enum Proof<'a> {
    Secret(&'a Secret),
    /// The key the other device must have.
    Key(&'a DeviceKey),
    /// Of the side that answers: the key comes in the last message.
    Later,
}

/// One side of a handshake.
pub(crate) struct Handshake {
    state: HandshakeState,
    kind: Kind,
}

impl Handshake {
    pub(crate) fn start(kind: Kind, identity: &Identity, proof: Proof<'_>) -> Result<Self> {
        Self::build(kind, identity, proof, true)
    }

    pub(crate) fn answer(kind: Kind, identity: &Identity, proof: Proof<'_>) -> Result<Self> {
        Self::build(kind, identity, proof, false)
    }

    fn build(kind: Kind, identity: &Identity, proof: Proof<'_>, starts: bool) -> Result<Self> {
        let pattern = match kind {
            Kind::Pairing => PAIRING,
            Kind::Session | Kind::Search => SESSION,
        };
        let mut key = [0; 32];
        let preamble = kind.preamble();
        let mut builder = Builder::new(pattern.parse().map_err(crypto)?)
            .prologue(&preamble)
            .and_then(|builder| builder.local_private_key(identity.private_bytes()))
            .map_err(crypto)?;
        match proof {
            Proof::Secret(secret) => {
                key[..SECRET_LABEL.len()].copy_from_slice(SECRET_LABEL);
                key[SECRET_LABEL.len()..].copy_from_slice(&secret.0);
                builder = builder.psk(0, &key).map_err(crypto)?;
            }
            Proof::Key(peer) => {
                builder = builder.remote_public_key(peer.as_bytes()).map_err(crypto)?;
            }
            Proof::Later => {}
        }
        let state = if starts {
            builder.build_initiator()
        } else {
            builder.build_responder()
        }
        .map_err(crypto)?;
        Ok(Self { state, kind })
    }

    /// The first bytes to send.
    pub(crate) fn opening(&mut self) -> Result<[u8; OPENING]> {
        let mut opening = [0; OPENING];
        opening[..PREAMBLE].copy_from_slice(&self.kind.preamble());
        self.fill(&mut opening[PREAMBLE..])?;
        Ok(opening)
    }

    /// Fails unless the sender knows the secret, or the public key of this device.
    pub(crate) fn read_opening(&mut self, opening: &[u8; OPENING]) -> Result<()> {
        self.read(&opening[PREAMBLE..])
    }

    pub(crate) fn search_answer(&mut self) -> Result<[u8; ANSWER]> {
        let mut answer = [0; ANSWER];
        self.fill(&mut answer)?;
        Ok(answer)
    }

    /// Whether this is the answer of the device searched. After a wrong one, the right one is still
    /// recognised.
    pub(crate) fn is_answer(&mut self, answer: &[u8; ANSWER]) -> bool {
        self.read(answer).is_ok()
    }

    /// Sends the first two messages of the side that connects. On success, the other side has proved
    /// what it had to.
    pub(crate) fn open(&mut self, wire: &mut Wire, guard: &Guard<'_>) -> Result<()> {
        let opening = self.opening()?;
        wire.write(&opening, guard)?;
        self.receive(wire, guard)
    }

    /// The last message of the side that connects.
    pub(crate) fn close(mut self, wire: &mut Wire, guard: &Guard<'_>) -> Result<Established> {
        let mut closing = [0; CLOSING];
        self.fill(&mut closing)?;
        wire.write(&closing, guard)?;
        self.established()
    }

    /// The rest of the handshake for the side that listens, after [`Self::read_opening`].
    pub(crate) fn accept(mut self, wire: &mut Wire, guard: &Guard<'_>) -> Result<Established> {
        let mut answer = [0; PAIRING_ANSWER];
        let answer = &mut answer[..self.answer_length()];
        self.fill(answer)?;
        wire.write(answer, guard)?;
        let mut closing = [0; CLOSING];
        wire.read(&mut closing, guard)?;
        self.read(&closing)?;
        self.established()
    }

    /// The key the other side has shown.
    pub(crate) fn peer(&self) -> Result<DeviceKey> {
        self.state
            .get_remote_static()
            .and_then(|key| key.try_into().ok())
            .map(DeviceKey::from_bytes)
            .ok_or(Error::Crypto)
    }

    fn receive(&mut self, wire: &mut Wire, guard: &Guard<'_>) -> Result<()> {
        let mut answer = [0; PAIRING_ANSWER];
        let answer = &mut answer[..self.answer_length()];
        wire.read(answer, guard)?;
        self.read(answer)
    }

    fn answer_length(&self) -> usize {
        if self.kind == Kind::Pairing {
            PAIRING_ANSWER
        } else {
            ANSWER
        }
    }

    /// Writes the next message, which must fill the buffer.
    fn fill(&mut self, buffer: &mut [u8]) -> Result<()> {
        let written = self.state.write_message(&[], buffer).map_err(crypto)?;
        if written == buffer.len() {
            Ok(())
        } else {
            Err(Error::Crypto)
        }
    }

    fn read(&mut self, message: &[u8]) -> Result<()> {
        self.state
            .read_message(message, &mut [0; CLOSING])
            .map(|_| ())
            .map_err(|_| Error::Damaged)
    }

    fn established(self) -> Result<Established> {
        Ok(Established {
            peer: self.peer()?,
            state: self.state.into_transport_mode().map_err(crypto)?,
        })
    }
}

/// The result of a handshake: who the other side is, and the keys of this session.
pub(crate) struct Established {
    pub peer: DeviceKey,
    pub state: TransportState,
}

fn crypto(_: snow::Error) -> Error {
    Error::Crypto
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A session whose first message was sent as a search, or the other way round, fails; so does
    /// another version, although its first message is otherwise right.
    #[test]
    fn the_kind_and_the_version_are_part_of_the_handshake() {
        let (one, two) = (Identity::generate().unwrap(), Identity::generate().unwrap());
        let key = two.key();
        let mut opening = Handshake::start(Kind::Search, &one, Proof::Key(&key))
            .and_then(|mut h| h.opening())
            .unwrap();
        let answer = |kind| Handshake::answer(kind, &two, Proof::Later).unwrap();
        assert_eq!(answer(Kind::Search).read_opening(&opening), Ok(()));
        assert_eq!(
            answer(Kind::Session).read_opening(&opening),
            Err(Error::Damaged)
        );
        assert_eq!(Kind::announced(&opening), Announced::This(Kind::Search));
        opening[6] = VERSION + 1;
        assert_eq!(Kind::announced(&opening), Announced::OtherVersion);
        assert_eq!(Kind::announced(&[7; OPENING]), Announced::Other);
    }

    #[test]
    fn only_the_device_searched_understands_and_answers() {
        let [one, two, other] = [(); 3].map(|()| Identity::generate().unwrap());
        let mut search = Handshake::start(Kind::Search, &one, Proof::Key(&two.key())).unwrap();
        let opening = search.opening().unwrap();
        let mut stranger = Handshake::answer(Kind::Search, &other, Proof::Later).unwrap();
        assert!(stranger.read_opening(&opening).is_err());
        let mut found = Handshake::answer(Kind::Search, &two, Proof::Later).unwrap();
        found.read_opening(&opening).unwrap();
        assert!(!search.is_answer(&[9; ANSWER]));
        assert!(search.is_answer(&found.search_answer().unwrap()));
    }
}
