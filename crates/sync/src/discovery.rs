//! Finding a paired device whose address has changed.
//!
//! Every address of the local network gets the first message of a handshake, which only the device
//! searched can read and answer. It holds nothing the others could recognise from one search to the
//! next. Asking each address rather than all at once needs no permission on Android, and the answer
//! passes the firewall of the device that asks.

use std::{
    io,
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    thread,
    time::{Duration, Instant},
};

use crate::{
    DeviceKey, Error, Result,
    address::Interface,
    endpoint::Inner,
    noise::{ANSWER, Handshake, Kind, Proof},
};

/// Packets can be lost, and a sleeping phone slow to answer the first.
const ROUNDS: u32 = 3;
const ROUND: Duration = Duration::from_secs(1);
/// Addresses asked before looking at the answers, so as not to flood the network.
const BURST: usize = 32;
const PAUSE: Duration = Duration::from_millis(10);
/// Of a device with several networks.
const MAX_INTERFACES: usize = 4;
/// Addresses asked from one socket. A question to an address without a device stays in the buffer of its
/// socket for about 3 seconds, and the usual buffer holds about 250: once it is full, nothing leaves.
const MAX_PER_SOCKET: usize = 128;
/// Packets looked at on one socket at each turn, so that a flood cannot hold up the search.
const MAX_ANSWERS: usize = 32;

pub(crate) fn find(
    inner: &Inner,
    peer: &DeviceKey,
    checks: &dyn Fn() -> Result<()>,
) -> Result<SocketAddr> {
    let mut interfaces = inner.settings.reach.interfaces();
    if interfaces.is_empty() {
        return Err(Error::NoNetwork);
    }
    interfaces.truncate(MAX_INTERFACES);
    let mut handshake = Handshake::start(Kind::Search, &inner.identity, Proof::Key(peer))?;
    let question = handshake.opening()?;
    let parts = parts(&interfaces, &inner.settings.ports);
    // Of all rounds: an answer can be late.
    let mut sockets = Vec::new();
    for _ in 0..ROUNDS {
        let end = Instant::now() + ROUND;
        for (ip, targets) in &parts {
            let Ok(socket) = open(*ip) else { continue };
            for burst in targets.chunks(BURST) {
                checks()?;
                for target in burst {
                    // An address without a device is no error.
                    let _ = socket.send_to(&question, target);
                }
                thread::sleep(PAUSE);
            }
            sockets.push(socket);
            if let Some(found) = answer(&sockets, &mut handshake) {
                return Ok(found);
            }
        }
        while Instant::now() < end {
            checks()?;
            if let Some(found) = answer(&sockets, &mut handshake) {
                return Ok(found);
            }
            thread::sleep(PAUSE);
        }
    }
    Err(Error::NotFound)
}

/// Who to ask in each round, from which address of this device, in parts of one socket each. Port by
/// port: the first is nearly always the right one.
fn parts(interfaces: &[Interface], ports: &[u16]) -> Vec<(Ipv4Addr, Vec<SocketAddr>)> {
    let mut parts = Vec::new();
    for &port in ports {
        for &interface in interfaces {
            let targets: Vec<SocketAddr> = hosts(interface).map(|ip| (ip, port).into()).collect();
            let split = targets.chunks(MAX_PER_SOCKET);
            parts.extend(split.map(|part| (interface.ip, part.to_vec())));
        }
    }
    parts
}

fn open(ip: Ipv4Addr) -> io::Result<UdpSocket> {
    let socket = UdpSocket::bind((ip, 0))?;
    socket.set_nonblocking(true)?;
    Ok(socket)
}

/// Where the device searched is, if it has answered.
fn answer(sockets: &[UdpSocket], handshake: &mut Handshake) -> Option<SocketAddr> {
    let mut answer = [0; ANSWER + 1];
    for socket in sockets {
        for _ in 0..MAX_ANSWERS {
            let Ok((length, from)) = socket.recv_from(&mut answer) else {
                break;
            };
            if let (ANSWER, Some(answer)) = (length, answer.first_chunk())
                && handshake.is_answer(answer)
            {
                return Some(from);
            }
        }
    }
    None
}

/// The addresses of the network, at most the 254 around the one of this device.
fn hosts(interface: Interface) -> impl Iterator<Item = Ipv4Addr> {
    let prefix = u32::from(interface.prefix.clamp(24, 32));
    let size = 1u32 << (32 - prefix);
    let first = u32::from(interface.ip) & !(size - 1);
    (first + 1..first + size.saturating_sub(1)).map(Ipv4Addr::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_stays_around_this_device() {
        let hosts = |ip: [u8; 4], prefix| -> Vec<Ipv4Addr> {
            hosts(Interface {
                ip: ip.into(),
                prefix,
            })
            .collect()
        };
        let wide = hosts([10, 1, 2, 3], 8);
        assert_eq!(wide.len(), 254);
        assert_eq!(wide[0], Ipv4Addr::new(10, 1, 2, 1));
        assert_eq!(wide[253], Ipv4Addr::new(10, 1, 2, 254));
        let small = hosts([192, 168, 1, 130], 30);
        assert_eq!(
            small,
            [[192, 168, 1, 129], [192, 168, 1, 130]].map(Ipv4Addr::from)
        );
        assert!(hosts([192, 168, 1, 1], 32).is_empty());
        assert_eq!(hosts([255, 255, 255, 255], 24).len(), 254);
    }

    /// More questions from one socket would stay on this device: its buffer is full of those to
    /// addresses without a device.
    #[test]
    fn a_search_asks_every_port_without_filling_the_buffer_of_a_socket() {
        let interface = |ip: [u8; 4]| Interface {
            ip: ip.into(),
            prefix: 24,
        };
        let interfaces = [interface([192, 168, 1, 7]), interface([10, 0, 0, 7])];
        let parts = parts(&interfaces, &[1, 2, 3]);
        assert!(parts.iter().all(|(_, targets)| targets.len() <= 128));
        let asked: Vec<SocketAddr> = parts.into_iter().flat_map(|(_, targets)| targets).collect();
        assert_eq!(asked.len(), 254 * 2 * 3);
        assert!(asked[..508].iter().all(|target| target.port() == 1));
        assert_eq!(asked[1523], "10.0.0.254:3".parse().unwrap());
    }
}
