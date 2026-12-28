//! Finding a paired device whose address has changed.
//!
//! Every address of the local network gets the first message of a handshake, which only the device
//! searched can read and answer. It holds nothing the others could recognise from one search to the
//! next. Asking each address rather than all at once needs no permission on Android, and the answer
//! passes the firewall of the device that asks.

use std::{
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

pub(crate) fn find(
    inner: &Inner,
    peer: &DeviceKey,
    checks: &dyn Fn() -> Result<()>,
) -> Result<SocketAddr> {
    let interfaces = inner.settings.reach.interfaces();
    if interfaces.is_empty() {
        return Err(Error::NoNetwork);
    }
    let mut handshake = Handshake::start(Kind::Search, &inner.identity, Proof::Key(peer))?;
    let question = handshake.opening()?;
    let sockets: Vec<(UdpSocket, Vec<SocketAddr>)> = interfaces
        .into_iter()
        .take(MAX_INTERFACES)
        .filter_map(|interface| {
            let socket = UdpSocket::bind((interface.ip, 0)).ok()?;
            socket.set_nonblocking(true).ok()?;
            let ports = &inner.settings.ports;
            // Port by port: the first is nearly always the right one.
            let targets = ports
                .iter()
                .flat_map(|&port| hosts(interface).map(move |ip| (ip, port).into()))
                .collect();
            Some((socket, targets))
        })
        .collect();
    for _ in 0..ROUNDS {
        let end = Instant::now() + ROUND;
        let mut asked = 0;
        while Instant::now() < end {
            checks()?;
            for (socket, targets) in &sockets {
                for target in targets.iter().skip(asked).take(BURST) {
                    // An address without a device is no error.
                    let _ = socket.send_to(&question, target);
                }
                let mut answer = [0; ANSWER + 1];
                while let Ok((length, from)) = socket.recv_from(&mut answer) {
                    if let (ANSWER, Some(answer)) = (length, answer.first_chunk())
                        && handshake.is_answer(answer)
                    {
                        return Ok(from);
                    }
                }
            }
            asked += BURST;
            thread::sleep(PAUSE);
        }
    }
    Err(Error::NotFound)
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
}
