//! Only servers on the internet are allowed, never the computers at home.

use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};

use crate::error::DownloadError;

pub(crate) fn resolve_public_addresses(host: &str) -> Result<Vec<SocketAddr>, DownloadError> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        if !is_public_ip(ip) {
            return Err(DownloadError::LocalDestination);
        }
        return Ok(vec![SocketAddr::new(ip, 443)]);
    }
    let addresses = (host, 443)
        .to_socket_addrs()
        .map_err(|error| DownloadError::Dns(error.to_string()))?
        .collect::<BTreeSet<_>>();
    if addresses.is_empty() {
        return Err(DownloadError::NoPublicAddress);
    }
    if addresses.iter().any(|address| !is_public_ip(address.ip())) {
        return Err(DownloadError::LocalDestination);
    }
    Ok(addresses.into_iter().collect())
}

/// IPv6 addresses have brackets in a URL.
pub(crate) fn unbracket_host(host: &str) -> &str {
    host.strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
        .unwrap_or(host)
}

/// False for the computer itself, the ones at home and the addresses for special uses.
#[must_use]
pub fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_ipv4(ip),
        IpAddr::V6(ip) => is_public_ipv6(ip),
    }
}

fn is_public_ipv4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_unspecified()
        || ip == Ipv4Addr::BROADCAST
        || a == 0
        || (a == 100 && (64..=127).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 192 && b == 0 && c == 2)
        || (a == 198 && (b == 18 || b == 19))
        || (a == 198 && b == 51 && c == 100)
        || (a == 203 && b == 0 && c == 113)
        || a >= 240)
}

fn is_public_ipv6(ip: Ipv6Addr) -> bool {
    let segments = ip.segments();
    !(ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_unique_local()
        || ip.is_unicast_link_local()
        || ip.is_multicast()
        || (segments[0] == 0x2001 && segments[1] == 0x0db8)
        || ip
            .to_ipv4_mapped()
            .is_some_and(|mapped| !is_public_ipv4(mapped)))
}
