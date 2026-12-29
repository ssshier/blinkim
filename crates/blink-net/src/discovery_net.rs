//! Network interface classification, directed subnet broadcast math, and UDP beacon codec.

use bincode::Options;
use blink_core::{DeviceId, PlatformOs};
use if_addrs::IfAddr;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};

pub(crate) const UDP_DISCOVERY_PORT: u16 = 47899;
const MAX_UDP_BEACON_BYTES: u64 = 2048;

/// Substrings (lowercased) that unambiguously identify TUN, VPN, container, or virtual adapters.
const VIRTUAL_IFACE_SUBSTRINGS: &[&str] = &[
    "wintun", "clash", "mihomo", "sing-box", "singbox", "sing_box", "utun", "tunnel",
    "tailscale", "zerotier", "vethernet", "veth", "wsl", "hyper-v", "hyperv", "docker",
    "vbox", "virtualbox", "vmware", "vmnet", "vmenet", "wireguard", "openvpn", "nordlynx",
    "mullvad", "hamachi", "radmin", "flclash", "v2ray", "xray", "nekobox", "nekoray",
    "hiddify", "npcap", "loopback", "teredo", "isatap", "awdl", "llw", "feth", "anpi",
    "virbr", "podman", "flannel",
];

/// Whole-token or `<prefix><digits>` names (lowercased) for TUN/virtual adapters.
/// Matched on token boundaries so real names like "Ethernet" are never false-positived.
const VIRTUAL_IFACE_TOKENS: &[&str] = &[
    "tun", "tap", "wg", "meta", "sing", "vpn", "bridge", "ppp", "gif", "stf", "lo", "cni",
    "ham", "nan",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct UdpBeacon {
    pub(crate) did: DeviceId,
    pub(crate) name: String,
    pub(crate) ed25519_pub: [u8; 32],
    pub(crate) x25519_pub: [u8; 32],
    pub(crate) os: PlatformOs,
    pub(crate) quic_port: u16,
    pub(crate) v: u16,
    /// True for broadcast announcements that expect an immediate unicast reply (`false`).
    pub(crate) announce: bool,
    /// Sender's UDP discovery listen port (typically 47899).
    pub(crate) udp_port: u16,
}

impl UdpBeacon {
    pub(crate) fn reply_port(&self) -> u16 {
        if self.udp_port == 0 {
            UDP_DISCOVERY_PORT
        } else {
            self.udp_port
        }
    }

    pub(crate) fn as_reply(&self) -> Self {
        let mut reply = self.clone();
        reply.announce = false;
        reply
    }
}

/// Wire-compatible subset for older BlinkIM peers that omit `announce` and `udp_port`.
#[derive(Deserialize)]
struct LegacyUdpBeacon {
    did: DeviceId,
    name: String,
    ed25519_pub: [u8; 32],
    x25519_pub: [u8; 32],
    os: PlatformOs,
    quic_port: u16,
    v: u16,
}

pub(crate) fn decode_udp_beacon(bytes: &[u8]) -> Option<UdpBeacon> {
    if bytes.len() > MAX_UDP_BEACON_BYTES as usize {
        return None;
    }
    let opts = bincode::DefaultOptions::new()
        .with_fixint_encoding()
        .allow_trailing_bytes()
        .with_limit(MAX_UDP_BEACON_BYTES);
    if let Ok(mut beacon) = opts.deserialize::<UdpBeacon>(bytes) {
        if beacon.udp_port == 0 {
            beacon.udp_port = UDP_DISCOVERY_PORT;
        }
        return Some(beacon);
    }
    opts.deserialize::<LegacyUdpBeacon>(bytes)
        .ok()
        .map(|old| UdpBeacon {
            did: old.did,
            name: old.name,
            ed25519_pub: old.ed25519_pub,
            x25519_pub: old.x25519_pub,
            os: old.os,
            quic_port: old.quic_port,
            v: old.v,
            announce: true,
            udp_port: UDP_DISCOVERY_PORT,
        })
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PhysicalNic {
    pub(crate) name: String,
    pub(crate) ip: Ipv4Addr,
    pub(crate) netmask: Option<Ipv4Addr>,
    pub(crate) broadcast: Option<Ipv4Addr>,
}

impl PhysicalNic {
    pub(crate) fn same_subnet(&self, candidate: Ipv4Addr) -> bool {
        let Some(mask) = self.netmask else {
            return false;
        };
        let m = u32::from(mask);
        if m == 0 || m == u32::MAX || (!m).wrapping_add(1).count_ones() != 1 {
            return false;
        }
        (u32::from(self.ip) & m) == (u32::from(candidate) & m)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ExcludedIface {
    pub(crate) name: String,
    pub(crate) ip: IpAddr,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct NetworkSnapshot {
    pub(crate) physical: Vec<PhysicalNic>,
    pub(crate) excluded: Vec<ExcludedIface>,
}

impl NetworkSnapshot {
    pub(crate) fn capture() -> Self {
        let raw = if_addrs::get_if_addrs().unwrap_or_default();
        let entries = raw.into_iter().filter_map(|iface| {
            if iface.is_loopback() {
                return None;
            }
            match iface.addr {
                IfAddr::V4(v4) => Some((iface.name, IpAddr::V4(v4.ip), Some(v4.netmask))),
                IfAddr::V6(v6) => Some((iface.name, IpAddr::V6(v6.ip), None)),
            }
        });
        Self::from_entries(entries)
    }

    pub(crate) fn from_entries(
        entries: impl IntoIterator<Item = (String, IpAddr, Option<Ipv4Addr>)>,
    ) -> Self {
        let mut physical_by_ip: BTreeMap<Ipv4Addr, PhysicalNic> = BTreeMap::new();
        let mut excluded: Vec<ExcludedIface> = Vec::new();

        for (name, ip, netmask) in entries {
            match ip {
                IpAddr::V4(v4) => {
                    if is_virtual_or_tun_interface(&name, v4) {
                        excluded.push(ExcludedIface { name, ip });
                    } else {
                        let broadcast = netmask.and_then(|mask| directed_broadcast_ipv4(v4, mask));
                        physical_by_ip.entry(v4).or_insert(PhysicalNic {
                            name,
                            ip: v4,
                            netmask,
                            broadcast,
                        });
                    }
                }
                IpAddr::V6(_) => {
                    excluded.push(ExcludedIface { name, ip });
                }
            }
        }

        let mut physical: Vec<PhysicalNic> = physical_by_ip.into_values().collect();
        physical.sort_by_key(|nic| (ipv4_priority(nic.ip), nic.name.clone()));
        excluded.sort();
        excluded.dedup();
        Self { physical, excluded }
    }

    pub(crate) fn physical_ips(&self) -> Vec<IpAddr> {
        self.physical.iter().map(|n| IpAddr::V4(n.ip)).collect()
    }
}

/// Returns true if the IPv4 address belongs to a non-LAN, proxy TUN (`198.18.0.0/15`),
/// or CGNAT/overlay VPN (`100.64.0.0/10`) range.
pub(crate) fn is_excluded_ipv4(ip: Ipv4Addr) -> bool {
    ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast()
        || matches!(ip.octets(), [198, 18 | 19, _, _] | [100, 64..=127, _, _])
}

/// Returns true if an adapter name looks like a TUN, VPN, or virtual switch interface.
pub(crate) fn is_virtual_or_tun_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if VIRTUAL_IFACE_SUBSTRINGS
        .iter()
        .any(|needle| lower.contains(needle))
    {
        return true;
    }
    if lower.starts_with("br-") || (lower.starts_with("zt") && lower.len() >= 3) {
        return true;
    }
    for token in lower.split(|c: char| !c.is_ascii_alphanumeric()) {
        if token.is_empty() {
            continue;
        }
        if VIRTUAL_IFACE_TOKENS.contains(&token) {
            return true;
        }
        for prefix in [
            "tun", "tap", "wg", "ppp", "gif", "stf", "bridge", "lo", "cni", "ham", "nan",
        ] {
            if let Some(rest) = token.strip_prefix(prefix) {
                if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
                    return true;
                }
            }
        }
    }
    false
}

pub(crate) fn is_virtual_or_tun_interface(name: &str, ip: Ipv4Addr) -> bool {
    is_excluded_ipv4(ip) || is_virtual_or_tun_name(name)
}

/// Compute directed subnet broadcast `(ip & netmask) | !netmask`.
/// Returns `None` for degenerate masks (`0.0.0.0`, `/32`, or non-contiguous masks).
pub(crate) fn directed_broadcast_ipv4(ip: Ipv4Addr, netmask: Ipv4Addr) -> Option<Ipv4Addr> {
    let mask = u32::from(netmask);
    if mask == 0 || mask == u32::MAX || (!mask).wrapping_add(1).count_ones() != 1 {
        return None;
    }
    let bcast = (u32::from(ip) & mask) | !mask;
    let addr = Ipv4Addr::from(bcast);
    if addr == ip || addr.is_unspecified() {
        return None;
    }
    Some(addr)
}

// QUIC binds to IPv4. A multihomed peer (especially Windows with WSL2/Hyper-V/Docker
// or VPN adapters) may advertise virtual private interfaces alongside its real LAN IP.
pub(crate) fn ipv4_priority(ip: Ipv4Addr) -> (u8, Ipv4Addr) {
    let octets = ip.octets();
    let tier = match octets {
        [192, 168, _, _] => 0,
        [10, _, _, _] => 1,
        [172, 16..=31, _, _] => 2,
        _ if ip.is_link_local() => 4,
        _ => 3,
    };
    (tier, ip)
}

pub(crate) fn lan_ipv4_for_nics(
    addresses: impl IntoIterator<Item = IpAddr>,
    local_nics: &[PhysicalNic],
) -> Option<IpAddr> {
    addresses
        .into_iter()
        .filter_map(|ip| match ip {
            IpAddr::V4(v4)
                if !v4.is_unspecified()
                    && !v4.is_loopback()
                    && !v4.is_multicast()
                    && !v4.is_broadcast()
                    && !matches!(v4.octets(), [198, 18 | 19, _, _] | [100, 64..=127, _, _]) =>
            {
                Some(v4)
            }
            _ => None,
        })
        .min_by_key(|ip| {
            let subnet_rank = u8::from(!local_nics.iter().any(|nic| nic.same_subnet(*ip)));
            (subnet_rank, ipv4_priority(*ip))
        })
        .map(IpAddr::V4)
}

#[cfg(test)]
pub(crate) fn lan_ipv4(addresses: impl IntoIterator<Item = IpAddr>) -> Option<IpAddr> {
    lan_ipv4_for_nics(addresses, &[])
}
