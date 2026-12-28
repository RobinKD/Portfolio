//! Which addresses count as the local network. Only IPv4: every home network has it, and an address
//! has to fit in a written code.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};

use if_addrs::{IfAddr, IfOperStatus};

/// Tried in this order, for TCP and UDP. Below the range Linux and Android take ports from for outgoing
/// connections.
pub const DEFAULT_PORTS: [u16; 3] = [27483, 27484, 27485];

/// Networks no other device of the owner is on: the mobile network, and those of containers and
/// virtual machines. Most VPNs are point-to-point links, left out below; the last two are not.
const OTHER_NETWORKS: [&str; 21] = [
    "rmnet", "ccmni", "pdp", "wwan", "wwp", "v4-", "clat", "docker", "br-", "veth", "virbr",
    "podman", "cni", "lxc", "lxd", "incus", "waydroid", "vboxnet", "vmnet", "tap", "zt",
];

/// Where to listen and search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reach {
    /// The private addresses of the wifi and wired networks.
    #[default]
    LocalNetwork,
    /// Only this device, for tests.
    Loopback,
}

/// An address of this device and the size of its network.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Interface {
    pub ip: Ipv4Addr,
    pub prefix: u8,
}

impl Reach {
    /// Whether a device at this address may be talked to.
    #[must_use]
    pub fn includes(self, ip: IpAddr) -> bool {
        let IpAddr::V4(ip) = ip else { return false };
        match self {
            Self::LocalNetwork => ip.is_private() || ip.is_link_local(),
            Self::Loopback => ip.is_loopback(),
        }
    }

    /// The addresses of this device, the one most likely shared with the other device first.
    #[must_use]
    pub fn addresses(self) -> Vec<Ipv4Addr> {
        self.interfaces().iter().map(|found| found.ip).collect()
    }

    pub(crate) fn interfaces(self) -> Vec<Interface> {
        if self == Self::Loopback {
            return vec![Interface {
                ip: Ipv4Addr::LOCALHOST,
                prefix: 24,
            }];
        }
        let mut found: Vec<Interface> = if_addrs::get_if_addrs()
            .unwrap_or_default()
            .into_iter()
            // A point-to-point link is a VPN, or the mobile network.
            .filter(|i| i.oper_status != IfOperStatus::Down && !i.is_p2p())
            .filter(|i| !is_other_network(&i.name))
            .filter_map(|i| match i.addr {
                IfAddr::V4(v4) if self.includes(v4.ip.into()) => Some(Interface {
                    ip: v4.ip,
                    prefix: v4.prefixlen,
                }),
                _ => None,
            })
            .collect();
        let main = main_address();
        found.sort_by_key(|i| (Some(i.ip) != main, i.ip.is_link_local(), i.ip));
        found.dedup();
        found
    }
}

fn is_other_network(name: &str) -> bool {
    OTHER_NETWORKS.iter().any(|start| name.starts_with(start))
}

/// The address this device reaches the internet from. Connecting a UDP socket sends nothing; the
/// destination is one reserved for documentation.
fn main_address() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match socket.local_addr().ok()? {
        SocketAddr::V4(address) => Some(*address.ip()),
        SocketAddr::V6(_) => None,
    }
}

/// An address the user typed, such as `192.168.1.20` or `192.168.1.20:27484`. Without a port, all of
/// [`DEFAULT_PORTS`]. `None` if it is not an address of a local network.
#[must_use]
pub fn parse_address(text: &str) -> Option<Vec<SocketAddr>> {
    let text = text.trim();
    let found: Vec<SocketAddr> = if let Ok(ip) = text.parse::<Ipv4Addr>() {
        DEFAULT_PORTS
            .iter()
            .map(|&port| (ip, port).into())
            .collect()
    } else {
        vec![text.parse::<SocketAddrV4>().ok()?.into()]
    };
    found
        .iter()
        .all(|address| Reach::LocalNetwork.includes(address.ip()) && address.port() != 0)
        .then_some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_private_addresses_are_local() {
        for local in ["10.0.0.1", "172.31.0.9", "192.168.1.20", "169.254.3.4"] {
            assert!(
                Reach::LocalNetwork.includes(local.parse().unwrap()),
                "{local}"
            );
        }
        for other in [
            "8.8.8.8",
            "172.32.0.1",
            "100.64.0.1",
            "127.0.0.1",
            "::1",
            "0.0.0.0",
        ] {
            assert!(
                !Reach::LocalNetwork.includes(other.parse().unwrap()),
                "{other}"
            );
        }
        assert!(Reach::Loopback.includes("127.0.0.2".parse().unwrap()));
        let own = Reach::LocalNetwork.addresses();
        assert!(
            own.iter()
                .all(|&ip| Reach::LocalNetwork.includes(ip.into()))
        );
    }

    #[test]
    fn an_address_can_be_typed() {
        assert_eq!(parse_address(" 192.168.1.20 ").unwrap().len(), 3);
        assert_eq!(
            parse_address("10.0.0.2:4000").unwrap(),
            vec!["10.0.0.2:4000".parse().unwrap()]
        );
        for bad in [
            "",
            "8.8.8.8",
            "192.168.1",
            "192.168.1.2:0",
            "localhost",
            "[::1]:80",
        ] {
            assert_eq!(parse_address(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_mobile_network_and_containers_are_left_out() {
        for name in [
            "rmnet_data0",
            "docker0",
            "br-12ab",
            "v4-rmnet0",
            "vboxnet0",
            "zt7nnig26",
        ] {
            assert!(is_other_network(name), "{name}");
        }
        for name in ["wlan0", "wlp2s0", "eth0", "enp3s0", "br0"] {
            assert!(!is_other_network(name), "{name}");
        }
    }
}
