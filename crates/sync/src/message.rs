//! What two devices say to each other once the handshake is done.

use crate::{Error, Result};

/// Longer than any purpose of the application.
const MAX_PURPOSE: usize = 32;
/// Of a device, in characters.
const MAX_NAME: usize = 40;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Message<'a> {
    /// The session can start.
    Accept,
    /// Another session is under way.
    Busy,
    /// This device does not know the other one, or no longer.
    Unknown,
    /// The user cancelled, or the device cannot go on.
    Stop,
    /// All of the data was received, or the pairing is complete.
    Done,
    /// The data is complete.
    End,
    Data(&'a [u8]),
    Hello(Hello),
    /// In a pairing.
    Introduction {
        port: u16,
        name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Hello {
    pub port: u16,
    /// Seconds since 1970 on the clock of the sender.
    pub time: i64,
    pub version: u32,
    /// Bytes of data that follow.
    pub length: u64,
    pub purpose: String,
}

impl<'a> Message<'a> {
    /// Appends the type, then the content.
    pub(crate) fn write(&self, to: &mut Vec<u8>) {
        to.push(match self {
            Self::Accept => 1,
            Self::Busy => 2,
            Self::Unknown => 3,
            Self::Stop => 4,
            Self::Done => 5,
            Self::End => 6,
            Self::Data(_) => 7,
            Self::Hello(_) => 8,
            Self::Introduction { .. } => 9,
        });
        match self {
            Self::Data(data) => to.extend_from_slice(data),
            Self::Hello(hello) => {
                to.extend_from_slice(&hello.port.to_be_bytes());
                to.extend_from_slice(&hello.time.to_be_bytes());
                to.extend_from_slice(&hello.version.to_be_bytes());
                to.extend_from_slice(&hello.length.to_be_bytes());
                to.extend_from_slice(hello.purpose.as_bytes());
            }
            Self::Introduction { port, name } => {
                to.extend_from_slice(&port.to_be_bytes());
                to.extend_from_slice(name.as_bytes());
            }
            _ => {}
        }
    }

    pub(crate) fn parse(bytes: &'a [u8]) -> Result<Self> {
        let (&kind, mut rest) = bytes.split_first().ok_or(Error::Damaged)?;
        let message = match (kind, rest) {
            (1, []) => Self::Accept,
            (2, []) => Self::Busy,
            (3, []) => Self::Unknown,
            (4, []) => Self::Stop,
            (5, []) => Self::Done,
            (6, []) => Self::End,
            // Empty data would let the other side go on for ever without progress.
            (7, [_, ..]) => Self::Data(rest),
            (8, _) => Self::Hello(Hello {
                port: u16::from_be_bytes(take(&mut rest)?),
                time: i64::from_be_bytes(take(&mut rest)?),
                version: u32::from_be_bytes(take(&mut rest)?),
                length: u64::from_be_bytes(take(&mut rest)?),
                purpose: purpose(rest)?,
            }),
            (9, _) => Self::Introduction {
                port: u16::from_be_bytes(take(&mut rest)?),
                name: name(std::str::from_utf8(rest).map_err(|_| Error::Damaged)?),
            },
            _ => return Err(Error::Damaged),
        };
        Ok(message)
    }
}

fn take<const N: usize>(bytes: &mut &[u8]) -> Result<[u8; N]> {
    let (taken, rest) = bytes.split_first_chunk().ok_or(Error::Damaged)?;
    *bytes = rest;
    Ok(*taken)
}

fn purpose(bytes: &[u8]) -> Result<String> {
    std::str::from_utf8(bytes)
        .ok()
        .filter(|text| is_purpose(text))
        .map(str::to_owned)
        .ok_or(Error::Damaged)
}

pub(crate) fn is_purpose(text: &str) -> bool {
    text.len() <= MAX_PURPOSE && text.bytes().all(|b| b.is_ascii_graphic())
}

/// The name of a device, safe to show: one short line, without characters that hide or rearrange
/// others. Can be empty.
pub(crate) fn name(text: &str) -> String {
    let shown: String = text
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|&c| !is_hidden(c))
        .take(MAX_NAME)
        .collect();
    shown.trim().to_owned()
}

fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{ad}'
                | '\u{61c}'
                | '\u{180e}'
                | '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{feff}'
                | '\u{fff9}'..='\u{fffb}'
                | '\u{e0000}'..='\u{e007f}'
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hello(purpose: &str) -> Message<'static> {
        Message::Hello(Hello {
            port: 27483,
            time: -5,
            version: 6,
            length: u64::MAX,
            purpose: purpose.to_owned(),
        })
    }

    #[test]
    fn messages_are_read_back_and_nothing_else_is() {
        let introduction = Message::Introduction {
            port: 1,
            name: "Phone".into(),
        };
        let messages = [
            Message::Accept,
            Message::Busy,
            Message::Unknown,
            Message::Stop,
            Message::Done,
            Message::End,
            Message::Data(b"x"),
            hello("portfolio"),
            introduction,
        ];
        for message in &messages {
            let mut bytes = Vec::new();
            message.write(&mut bytes);
            assert_eq!(&Message::parse(&bytes).unwrap(), message);
        }
        for bad in [
            &[][..],
            &[0],
            &[10],
            &[1, 0],
            &[7],
            &[8, 1],
            &[9, 1],
            &[9, 0, 1, 0xFF],
        ] {
            assert_eq!(Message::parse(bad), Err(Error::Damaged), "{bad:?}");
        }
        for purpose in ["a\nb", "caf\u{e9}", &"x".repeat(33)] {
            let mut bytes = Vec::new();
            hello(purpose).write(&mut bytes);
            assert_eq!(Message::parse(&bytes), Err(Error::Damaged), "{purpose:?}");
        }
    }

    /// Whatever arrives, a message is refused or means what it says: written again, it is the same.
    #[test]
    fn random_bytes_are_refused_or_understood() {
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed.to_le_bytes()[0]
        };
        for round in 0..200_000 {
            let length = usize::from(next() % 60);
            let mut bytes: Vec<u8> = (0..length).map(|_| next()).collect();
            if let Some(kind) = bytes.first_mut().filter(|_| round % 2 == 0) {
                *kind %= 11;
            }
            if let Ok(message) = Message::parse(&bytes) {
                let mut again = Vec::new();
                message.write(&mut again);
                match message {
                    Message::Introduction { .. } => assert!(again.len() <= bytes.len()),
                    _ => assert_eq!(again, bytes),
                }
            }
        }
    }

    #[test]
    fn a_name_cannot_hide_or_rearrange_what_is_around_it() {
        assert_eq!(name(" My\n\u{202e}phone\u{200b}\0 "), "My phone");
        assert_eq!(name(&"\u{e9}".repeat(500)).chars().count(), MAX_NAME);
        assert_eq!(name("\u{200f}"), "");
    }
}
