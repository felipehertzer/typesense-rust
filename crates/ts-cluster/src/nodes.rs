//! The nodes configuration (v31 `Config::fetch_nodes_config`, `ReplicationState::to_nodes_config`,
//! `resolve_node_hosts`, `hostname2ipstr`) and the peering address (`get_internal_endpoint`).

use crate::types::Peer;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs};

/// v31 `Config::fetch_nodes_config`: the file's text, unchanged (empty without a file).
pub fn fetch_nodes_config(path: &str) -> Result<String, String> {
    if path.is_empty() {
        return Ok(String::new());
    }
    let prefix = "Error reading file containing nodes configuration: ";
    match std::fs::read_to_string(path) {
        Err(_) => Err(format!("{prefix}File does not exist at: {path}")),
        Ok(s) if s.is_empty() => Err(format!("{prefix}Empty file at: {path}")),
        Ok(s) => Ok(s),
    }
}

/// v31 `hostname2ipstr`: the first address the host resolves to (an IPv6 one in `[]`), "" when it does not
/// resolve or is longer than 64 characters; an address already in `[]` as it is.
pub fn hostname2ipstr(hostname: &str) -> String {
    if hostname.len() > 64 {
        eprintln!("Host name is too long (must be < 64 characters): {hostname}");
        return String::new();
    }
    if hostname.starts_with('[') {
        return hostname.to_string();
    }
    match (hostname, 0u16).to_socket_addrs().map(|mut a| a.next()) {
        Ok(Some(a)) => match a.ip() {
            IpAddr::V4(ip) => ip.to_string(),
            IpAddr::V6(ip) => format!("[{ip}]"),
        },
        _ => {
            eprintln!("Unable to resolve host: {hostname}");
            String::new()
        }
    }
}

/// v31 `StringUtils::split` on `,`: the parts trimmed, the empty ones dropped.
fn parts(config: &str) -> impl Iterator<Item = &str> {
    config.split(',').map(str::trim).filter(|p| !p.is_empty())
}

/// v31 `resolve_node_hosts`: every `host:peering_port:api_port` with its host resolved; "" when one does not
/// resolve (a partial list would remove live peers). An entry in `[]` or not of three parts stays as it is.
pub fn resolve_node_hosts(config: &str) -> String {
    let mut out = Vec::new();
    for node in parts(config) {
        if node.starts_with('[') {
            out.push(node.to_string());
            continue;
        }
        let p: Vec<&str> = node.split(':').map(str::trim).filter(|p| !p.is_empty()).collect();
        if p.len() != 3 {
            out.push(node.to_string());
            continue;
        }
        let ip = hostname2ipstr(p[0]);
        if ip.is_empty() {
            eprintln!("Unable to resolve host: {}", p[0]);
            return String::new();
        }
        out.push(format!("{ip}:{}:{}", p[1], p[2]));
    }
    out.join(",")
}

/// v31 `to_nodes_config`: this node alone without a configuration, else the configuration resolved ("" when a
/// host does not resolve).
pub fn to_nodes_config(peering_ip: &str, peering_port: u16, api_port: u16, config: &str) -> String {
    if config.is_empty() { format!("{peering_ip}:{peering_port}:{api_port}") } else { resolve_node_hosts(config) }
}

/// braft `Configuration::parse_from`, strictly: every entry a peer, else None (v31 skips a configuration
/// braft cannot parse; a malformed entry must not shrink the cluster).
pub fn parse_nodes(config: &str) -> Option<Vec<Peer>> {
    let mut peers: Vec<Peer> = parts(config).map(Peer::parse).collect::<Option<_>>()?;
    peers.sort();
    peers.dedup();
    (!peers.is_empty()).then_some(peers)
}

/// v31 `--peering-address` (an IPv6 address put in `[]`), else `get_internal_endpoint`: the first private
/// address of the machine (in `--peering-subnet` when given), IPv4 first; loopback when there is none.
pub fn peering_ip(address: &str, subnet: &str) -> Result<String, String> {
    if !address.is_empty() {
        let bare = address.trim_start_matches('[').trim_end_matches(']');
        return match bare.parse::<IpAddr>() {
            Ok(IpAddr::V4(ip)) => Ok(ip.to_string()),
            Ok(IpAddr::V6(ip)) => Ok(format!("[{ip}]")),
            Err(_) => Err(format!("Failed to parse peering address `{address}`")),
        };
    }
    Ok(internal_ip(subnet))
}

fn is_private_ipv4(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    a == 10 || (a == 172 && (16..=31).contains(&b)) || (a == 192 && b == 168)
}

fn is_private_ipv6(ip: Ipv6Addr) -> bool {
    ip.octets()[0] & 0xfe == 0xfc
}

fn prefix_match(a: &[u8], b: &[u8], bits: u32) -> bool {
    let whole = (bits / 8) as usize;
    if a.iter().zip(b).take(whole).any(|(x, y)| x != y) {
        return false;
    }
    let rest = bits % 8;
    rest == 0 || whole >= a.len() || {
        let mask = 0xffu8 << (8 - rest);
        a[whole] & mask == b[whole] & mask
    }
}

fn interface_addresses() -> Vec<IpAddr> {
    let mut out = Vec::new();
    // SAFETY: getifaddrs fills a list we walk read-only and free once.
    unsafe {
        let mut ifap: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&raw mut ifap) != 0 {
            return out;
        }
        let mut cur = ifap;
        while !cur.is_null() {
            let addr = (*cur).ifa_addr;
            if !addr.is_null() {
                match i32::from((*addr).sa_family) {
                    libc::AF_INET => {
                        let sa = &*(addr as *const libc::sockaddr_in);
                        out.push(IpAddr::V4(Ipv4Addr::from(u32::from_be(sa.sin_addr.s_addr))));
                    }
                    libc::AF_INET6 => {
                        let sa = &*(addr as *const libc::sockaddr_in6);
                        out.push(IpAddr::V6(Ipv6Addr::from(sa.sin6_addr.s6_addr)));
                    }
                    _ => {}
                }
            }
            cur = (*cur).ifa_next;
        }
        libc::freeifaddrs(ifap);
    }
    out
}

/// v31 `get_internal_endpoint` (typesense_server_utils.cpp:256), the address part.
pub fn internal_ip(subnet: &str) -> String {
    let parsed = subnet.split_once('/').and_then(|(a, bits)| {
        let ip = a.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>().ok()?;
        let bits = bits.parse::<u32>().ok().filter(|b| *b > 0)?;
        Some((ip, bits))
    });
    let (mut v4, mut v6) = (None, None);
    for ip in interface_addresses() {
        match (ip, parsed) {
            (IpAddr::V4(a), None) if is_private_ipv4(a) => {
                v4.get_or_insert(a);
            }
            (IpAddr::V6(a), None) if is_private_ipv6(a) => {
                v6.get_or_insert(a);
            }
            (IpAddr::V4(a), Some((IpAddr::V4(s), bits))) if is_private_ipv4(a) => {
                let mask = if bits >= 32 { u32::MAX } else { u32::MAX << (32 - bits) };
                if u32::from(a) & mask == u32::from(s) & mask {
                    return a.to_string();
                }
            }
            (IpAddr::V6(a), Some((IpAddr::V6(s), bits)))
                if is_private_ipv6(a) && prefix_match(&s.octets(), &a.octets(), bits) =>
            {
                return format!("[{a}]");
            }
            _ => {}
        }
    }
    if let Some(a) = v4 {
        return a.to_string();
    }
    if let Some(a) = v6 {
        return format!("[{a}]");
    }
    eprintln!("Found no matching interfaces, using loopback address.");
    if matches!(parsed, Some((IpAddr::V6(_), _))) { "[::1]".into() } else { "127.0.0.1".into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_parse_refuses_any_malformed_entry() {
        assert!(parse_nodes("127.0.0.1:19107:19108,bad:peer:entry:here").is_none());
        assert!(parse_nodes("").is_none());
        let p = parse_nodes(" 127.0.0.1:8107:8108 ,[::1]:7107:7108\n").unwrap();
        assert_eq!(p.len(), 2);
    }

    #[test]
    fn nodes_files() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("nodes");
        assert!(
            fetch_nodes_config(f.to_str().unwrap())
                .unwrap_err()
                .ends_with(&format!("File does not exist at: {}", f.display()))
        );
        std::fs::write(&f, "").unwrap();
        assert!(fetch_nodes_config(f.to_str().unwrap()).unwrap_err().contains("Empty file at"));
        std::fs::write(&f, "a:1:2\n").unwrap();
        assert_eq!(fetch_nodes_config(f.to_str().unwrap()).unwrap(), "a:1:2\n");
        assert_eq!(fetch_nodes_config("").unwrap(), "");
    }

    #[test]
    fn peering_addresses() {
        assert_eq!(peering_ip("::1", "").unwrap(), "[::1]");
        assert_eq!(peering_ip("10.0.0.5", "").unwrap(), "10.0.0.5");
        assert!(peering_ip("not-an-ip", "").is_err());
        assert!(!internal_ip("").is_empty());
        assert!(prefix_match(&[0xfd, 0x12], &[0xfd, 0x13], 15));
        assert!(!prefix_match(&[0xfd, 0x12], &[0xfd, 0x13], 16));
    }
}
