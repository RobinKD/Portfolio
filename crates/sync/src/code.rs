//! The code that pairs two devices: a one-time secret and where to find the device that shows it.
//!
//! Written, it is 24 or 25 characters on a home network, in groups of 4:
//!
//! | Bits | Content |
//! |---|---|
//! | 2 | range of the address: 192.168/16, 172.16/12, 10/8, or any other |
//! | 2 | index in [`DEFAULT_PORTS`], or 3 if the port follows |
//! | 1 | zero |
//! | 16, 20, 24 or 32 | the rest of the address |
//! | 0 or 16 | the port |
//! | 80 | the secret |
//! | 16 | checksum: finds every error within 3 characters in a row, and 2 characters swapped |
//!
//! The QR code holds the same, then the other addresses of the device.

use std::{
    fmt::{self, Write as _},
    net::{Ipv4Addr, SocketAddr},
};

use qrcode::{Color, EcLevel, QrCode};

use crate::{Error, Reach, Result, address::DEFAULT_PORTS};

pub(crate) const SECRET_LENGTH: usize = 10;
/// Crockford's alphabet: no I, L, O or U.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const GROUP: usize = 4;
const QR_PREFIX: &str = "PORTFOLIO1:";
/// More than any device has, and few enough to try them all at once.
const MAX_ADDRESSES: usize = 4;
/// Longer than any code, with room for spaces.
const MAX_TEXT: usize = 200;
/// Fixed bits of an address and how many follow, by the first 2 bits of the code.
const RANGES: [(u32, u32); 4] = [
    (0xC0A8_0000, 16),
    (0xAC10_0000, 20),
    (0x0A00_0000, 24),
    (0, 32),
];
const EXPLICIT_PORT: u32 = 3;

/// Why a typed or scanned code cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum CodeError {
    #[error("the code is not complete")]
    Incomplete,
    #[error("the code has a mistake")]
    Mistyped,
    #[error("the code is not one of this application")]
    NotACode,
    #[error("the code comes from another version of the application")]
    OtherVersion,
}

/// Proves that its holder saw the code.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Secret(pub [u8; SECRET_LENGTH]);

/// What the device that shows a code gives to the one that reads it.
#[derive(Clone, PartialEq, Eq)]
pub struct PairingCode {
    pub(crate) secret: Secret,
    /// Never empty.
    addresses: Vec<Ipv4Addr>,
    port: u16,
}

impl PairingCode {
    /// A new code for a device that listens at these addresses, the best one first.
    pub(crate) fn new(addresses: &[Ipv4Addr], port: u16) -> Result<Self> {
        if addresses.is_empty() {
            return Err(Error::NoNetwork);
        }
        let mut secret = [0; SECRET_LENGTH];
        getrandom::fill(&mut secret).map_err(|_| Error::Crypto)?;
        Ok(Self {
            secret: Secret(secret),
            addresses: addresses.iter().copied().take(MAX_ADDRESSES).collect(),
            port,
        })
    }

    /// Where the device that shows the code can be, the most likely address first.
    #[must_use]
    pub fn addresses(&self) -> Vec<SocketAddr> {
        self.addresses
            .iter()
            .map(|&ip| (ip, self.port).into())
            .collect()
    }

    /// The same code with this address first: the only one that the written code holds. For a user whose
    /// other device is not on the network of the first address.
    #[must_use]
    pub fn with_first(&self, address: Ipv4Addr) -> Self {
        let others = self.addresses.iter().copied().filter(|&ip| ip != address);
        Self {
            addresses: std::iter::once(address)
                .chain(others)
                .take(MAX_ADDRESSES)
                .collect(),
            ..self.clone()
        }
    }

    /// The code to type on the other device.
    #[must_use]
    pub fn written(&self) -> String {
        let symbols = self.symbols();
        let groups: Vec<String> = symbols
            .chunks(GROUP)
            .map(|group| group.iter().map(|&c| char::from(c)).collect())
            .collect();
        groups.join("-")
    }

    fn symbols(&self) -> Vec<u8> {
        let address = self.addresses.first().map_or(0, |&ip| ip.into());
        let range = RANGES
            .iter()
            .position(|&(start, bits)| bits == 32 || address >> bits == start >> bits)
            .unwrap_or(RANGES.len() - 1);
        let port = DEFAULT_PORTS.iter().position(|&port| port == self.port);
        let mut bits = Bits::default();
        bits.push(number(range), 2);
        bits.push(port.map_or(EXPLICIT_PORT, number), 2);
        bits.push(0, 1);
        bits.push(address, RANGES[range].1);
        if port.is_none() {
            bits.push(self.port.into(), 16);
        }
        for byte in self.secret.0 {
            bits.push(byte.into(), 8);
        }
        bits.push(checksum(&bits.0).into(), 16);
        bits.0.chunks(5).map(symbol).collect()
    }

    /// The content of the QR code.
    fn scanned(&self) -> String {
        let mut text = QR_PREFIX.to_owned();
        text.extend(self.symbols().into_iter().map(char::from));
        for address in self.addresses.iter().skip(1) {
            text.push(':');
            text.push_str(&address.to_string());
        }
        text
    }

    /// The QR code, with the margin scanners need.
    ///
    /// # Errors
    /// If the code does not fit, which does not happen with the few addresses it holds.
    pub fn image(&self) -> Result<QrImage> {
        const MARGIN: usize = 4;
        let code = QrCode::with_error_correction_level(self.scanned(), EcLevel::M)
            .map_err(|_| Error::Crypto)?;
        let width = code.width();
        let mut path = String::new();
        for (index, _) in code
            .to_colors()
            .iter()
            .enumerate()
            .filter(|(_, color)| **color == Color::Dark)
        {
            let (x, y) = (index % width + MARGIN, index / width + MARGIN);
            // Writing to a string cannot fail.
            let _ = write!(path, "M{x} {y}h1v1h-1z");
        }
        Ok(QrImage {
            size: width + 2 * MARGIN,
            path,
        })
    }

    /// Reads a typed code, whatever its case, spaces and dashes, or the content of a QR code.
    ///
    /// # Errors
    /// If it is not a code, or has a mistake.
    pub fn parse(text: &str) -> Result<Self, CodeError> {
        let text = text.trim();
        if text.len() > MAX_TEXT {
            return Err(CodeError::NotACode);
        }
        let Some(content) = text.strip_prefix(QR_PREFIX) else {
            return if text.starts_with("PORTFOLIO") {
                Err(CodeError::OtherVersion)
            } else {
                Self::parse_symbols(text)
            };
        };
        let mut parts = content.split(':');
        let mut code = Self::parse_symbols(parts.next().unwrap_or_default())?;
        for part in parts {
            let address: Ipv4Addr = part.parse().map_err(|_| CodeError::NotACode)?;
            if !is_usable(address) || code.addresses.len() == MAX_ADDRESSES {
                return Err(CodeError::NotACode);
            }
            code.addresses.push(address);
        }
        Ok(code)
    }

    fn parse_symbols(text: &str) -> Result<Self, CodeError> {
        let mut bits = Bits::default();
        for c in text
            .chars()
            .filter(|c| !c.is_whitespace() && !matches!(c, '-' | '\u{2013}' | '\u{2014}'))
        {
            bits.push(value(c).ok_or(CodeError::Mistyped)?, 5);
        }
        let mut rest = bits.0.as_slice();
        let range = index(take(&mut rest, 2)?);
        let port = index(take(&mut rest, 2)?);
        if take(&mut rest, 1)? != 0 {
            return Err(CodeError::Mistyped);
        }
        let (start, length) = RANGES[range];
        let address = Ipv4Addr::from(start | take(&mut rest, length)?);
        let port = match DEFAULT_PORTS.get(port) {
            Some(&port) => port,
            None => u16::try_from(take(&mut rest, 16)?).map_err(|_| CodeError::Mistyped)?,
        };
        let mut secret = [0; SECRET_LENGTH];
        for byte in &mut secret {
            *byte = u8::try_from(take(&mut rest, 8)?).map_err(|_| CodeError::Mistyped)?;
        }
        let content = bits.0.len() - rest.len();
        let sum = take(&mut rest, 16)?;
        let is_sound = sum == u32::from(checksum(&bits.0[..content]))
            && rest.len() < 5
            && !rest.contains(&true);
        if !is_sound || !is_usable(address) || port == 0 {
            return Err(CodeError::Mistyped);
        }
        Ok(Self {
            secret: Secret(secret),
            addresses: vec![address],
            port,
        })
    }
}

/// A QR code to draw as SVG, black on white whatever the theme. It holds the secret, like the code.
#[derive(Clone, PartialEq, Eq)]
pub struct QrImage {
    /// Width and height of the whole square, margin included.
    pub size: usize,
    /// The dark modules, as the `d` of a `path`.
    pub path: String,
}

impl fmt::Debug for QrImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QrImage")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

/// The code gives access until it is used: only what is not secret is shown.
impl fmt::Debug for PairingCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PairingCode")
            .field("addresses", &self.addresses)
            .field("port", &self.port)
            .finish_non_exhaustive()
    }
}

/// A code can only lead to the local network, or to this device in tests.
fn is_usable(address: Ipv4Addr) -> bool {
    Reach::LocalNetwork.includes(address.into()) || Reach::Loopback.includes(address.into())
}

#[derive(Default)]
struct Bits(Vec<bool>);

impl Bits {
    /// Adds the lowest `count` bits, the highest of them first.
    fn push(&mut self, value: u32, count: u32) {
        self.0
            .extend((0..count).rev().map(|bit| value >> bit & 1 == 1));
    }
}

/// The next `count` bits, at most 32, as a number.
fn take(bits: &mut &[bool], count: u32) -> Result<u32, CodeError> {
    let (taken, rest) = bits
        .split_at_checked(index(count))
        .ok_or(CodeError::Incomplete)?;
    *bits = rest;
    Ok(join(taken))
}

fn join(bits: &[bool]) -> u32 {
    bits.iter().fold(0, |sum, &bit| sum << 1 | u32::from(bit))
}

/// Up to 5 bits as a character, completed with zeros.
fn symbol(bits: &[bool]) -> u8 {
    ALPHABET[index(join(bits) << (5 - bits.len()))]
}

fn value(c: char) -> Option<u32> {
    let c = match c.to_ascii_uppercase() {
        'I' | 'L' => '1',
        'O' => '0',
        other => other,
    };
    ALPHABET
        .iter()
        .position(|&s| char::from(s) == c)
        .map(number)
}

/// CRC-16/CCITT, bit by bit: the content is not a whole number of bytes.
fn checksum(bits: &[bool]) -> u16 {
    bits.iter().fold(0xFFFF, |sum: u16, &bit| {
        let is_set = (sum >> 15 == 1) != bit;
        (sum << 1) ^ if is_set { 0x1021 } else { 0 }
    })
}

/// Of a value below 32.
fn index(small: u32) -> usize {
    usize::try_from(small).unwrap_or(usize::MAX)
}

/// Of an index in a list of this file.
fn number(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(addresses: &[[u8; 4]], port: u16) -> PairingCode {
        PairingCode {
            secret: Secret([0, 1, 2, 3, 0x7f, 0x80, 0xfe, 0xff, 9, 10]),
            addresses: addresses.iter().map(|&a| a.into()).collect(),
            port,
        }
    }

    #[test]
    fn a_code_is_read_back_from_what_is_written_and_scanned() {
        for (address, port, length) in [
            ([192, 168, 1, 20], 27483, 24),
            ([172, 16, 0, 1], 27484, 25),
            ([172, 31, 255, 255], 27485, 25),
            ([10, 200, 3, 4], 27485, 25),
            ([10, 0, 0, 1], 40000, 29),
            ([169, 254, 9, 9], 1, 30),
        ] {
            let code = code(&[address], port);
            let written = code.written();
            assert_eq!(written.replace('-', "").len(), length, "{written}");
            assert_eq!(PairingCode::parse(&written).unwrap(), code);
            let typed = written
                .to_lowercase()
                .replace('-', " ")
                .replace('0', "o")
                .replace('1', "l");
            assert_eq!(PairingCode::parse(&format!(" {typed}\n")).unwrap(), code);
        }
        let several = code(&[[192, 168, 1, 20], [10, 0, 0, 3]], 27483);
        assert_eq!(PairingCode::parse(&several.scanned()).unwrap(), several);
        let other = several.with_first([10, 0, 0, 3].into());
        assert_eq!(other, code(&[[10, 0, 0, 3], [192, 168, 1, 20]], 27483));
        assert!(!format!("{several:?}").contains("127"), "{several:?}");
    }

    /// Computed by hand from the table above. A change here breaks pairing between two versions.
    #[test]
    fn the_format_of_a_code_does_not_change() {
        let code = PairingCode {
            secret: Secret([0; SECRET_LENGTH]),
            addresses: vec![Ipv4Addr::new(192, 168, 1, 20)],
            port: 27483,
        };
        // 00 00 0, 00000001 00010100, zeros: in groups of 5, 0, 0, 4, 10 and zeros.
        assert!(code.written().starts_with("004A-0000-0000-0000-0000"));
        assert!(code.scanned().starts_with("PORTFOLIO1:004A000000"));
        // Check value of CRC-16/CCITT-FALSE.
        let mut bits = Bits::default();
        for byte in b"123456789" {
            bits.push((*byte).into(), 8);
        }
        assert_eq!(checksum(&bits.0), 0x29B1);
    }

    #[test]
    fn every_wrong_or_swapped_character_is_found() {
        let written = code(&[[192, 168, 1, 20]], 27483).written().replace('-', "");
        for at in 0..written.len() {
            for &other in ALPHABET {
                let mut typed = written.clone().into_bytes();
                if typed[at] != other {
                    typed[at] = other;
                    let typed = String::from_utf8(typed).unwrap();
                    assert!(PairingCode::parse(&typed).is_err(), "{typed}");
                }
            }
            let mut typed = written.clone().into_bytes();
            if at > 0 && typed[at] != typed[at - 1] {
                typed.swap(at, at - 1);
                let typed = String::from_utf8(typed).unwrap();
                assert!(PairingCode::parse(&typed).is_err(), "{typed}");
            }
            let cut = PairingCode::parse(&written[..at]).unwrap_err();
            assert_eq!(cut, CodeError::Incomplete);
        }
        assert!(PairingCode::parse(&format!("{written}0")).is_err());
    }

    #[test]
    fn other_texts_are_refused() {
        let good = code(&[[192, 168, 1, 20]], 27483).scanned();
        for (text, error) in [
            ("https://example.com", CodeError::Mistyped),
            ("PORTFOLIO2:0052", CodeError::OtherVersion),
            (&format!("{good}:8.8.8.8"), CodeError::NotACode),
            (
                &format!("{good}{}", ":10.0.0.1".repeat(4)),
                CodeError::NotACode,
            ),
            (&format!("{good}:"), CodeError::NotACode),
            (&"0".repeat(5000), CodeError::NotACode),
        ] {
            assert_eq!(PairingCode::parse(text).unwrap_err(), error, "{text}");
        }
        // A sound code that leads out of the local network.
        let away = code(&[[8, 8, 8, 8]], 27483);
        assert_eq!(
            PairingCode::parse(&away.written()).unwrap_err(),
            CodeError::Mistyped
        );
    }

    /// A scanner can read any QR code: whatever its text, the answer is an error, not a crash.
    #[test]
    fn random_texts_are_refused() {
        let mut seed: u32 = 1;
        let mut next = |below: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) % below
        };
        for round in 0..50_000 {
            let mut text = String::from(if round % 2 == 0 { QR_PREFIX } else { "" });
            for _ in 0..next(40) {
                text.push(if next(20) == 0 {
                    char::from_u32(next(0x3000)).unwrap_or(':')
                } else {
                    char::from(ALPHABET[index(next(32))])
                });
            }
            assert!(PairingCode::parse(&text).is_err(), "{text}");
            assert_eq!(crate::parse_address(&text), None, "{text}");
        }
    }

    #[test]
    fn the_image_holds_every_dark_module_and_a_margin() {
        let code = code(&[[192, 168, 1, 20], [10, 0, 0, 3]], 27483);
        let image = code.image().unwrap();
        let modules = QrCode::with_error_correction_level(code.scanned(), EcLevel::M).unwrap();
        let dark = modules
            .to_colors()
            .iter()
            .filter(|&&color| color == Color::Dark)
            .count();
        assert_eq!(image.path.matches("h1v1h-1z").count(), dark);
        assert!(image.path.starts_with("M4 4h1v1h-1z"));
        assert_eq!(image.size, modules.width() + 8);
        assert!(!format!("{image:?}").contains("M4"), "{image:?}");
        // The interface reads this very image back in `ui/tests/scan.test.ts`.
        let shown = include_str!("../tests/fixtures/qr.txt");
        let expected = format!("{}\n{}\n{}\n", code.scanned(), image.size, image.path);
        assert_eq!(shown, expected);
    }
}
