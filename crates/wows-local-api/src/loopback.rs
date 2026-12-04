//! Which requests a server on loopback serves: the `Host` and `Origin` values a client on this
//! machine sends. Shared by the local API and the MCP server, so the two cannot drift apart.

use std::net::SocketAddr;

/// Host names a client on this machine may send. DNS rebinding makes a browser send an
/// attacker's host name to a loopback address, so only these and the bound address are accepted.
pub const LOOPBACK_HOSTS: [&str; 3] = ["localhost", "127.0.0.1", "::1"];

/// Browser origins served from this machine, as `scheme://host:*` patterns. Any other origin is a
/// web page attempting a cross-site request. The opaque origin `null` is not among them: sandboxed
/// frames on any site send it.
pub const LOOPBACK_ORIGINS: [&str; 6] = [
    "http://localhost:*",
    "http://127.0.0.1:*",
    "http://[::1]:*",
    "https://localhost:*",
    "https://127.0.0.1:*",
    "https://[::1]:*",
];

/// Whether a `Host` header value names this machine: a loopback name or the bound address, with
/// or without a port.
pub fn is_allowed_host(host: &str, bound: SocketAddr) -> bool {
    let Some(name) = host_name(host) else {
        return false;
    };

    LOOPBACK_HOSTS.contains(&name) || name == bound.ip().to_string()
}

/// Whether an `Origin` header value is a page served from this machine, as [`LOOPBACK_ORIGINS`]
/// lists them.
pub fn is_allowed_origin(origin: &str) -> bool {
    LOOPBACK_ORIGINS.iter().any(|pattern| {
        let prefix = pattern.strip_suffix(":*").expect("every pattern ends in a port wildcard");
        let Some(rest) = origin.strip_prefix(prefix) else {
            return false;
        };
        rest.is_empty() || rest.strip_prefix(':').is_some_and(|port| port.parse::<u16>().is_ok())
    })
}

/// The `Host` values a server bound to `bound` accepts, as a list for a server that takes one.
pub fn allowed_hosts(bound: SocketAddr) -> Vec<String> {
    let mut hosts: Vec<String> = LOOPBACK_HOSTS.iter().map(|host| (*host).to_owned()).collect();
    hosts.push(bound.to_string());

    hosts
}

/// The host of `authority` without its port or the brackets of an IPv6 address. `None` for an
/// unclosed bracket.
fn host_name(authority: &str) -> Option<&str> {
    match authority.strip_prefix('[') {
        Some(rest) => rest.split_once(']').map(|(inside, _)| inside),
        None => Some(authority.rsplit_once(':').map_or(authority, |(name, _)| name)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_hosts_naming_this_machine_are_allowed() {
        let bound: SocketAddr = "127.0.0.1:4000".parse().unwrap();

        for host in ["localhost:4000", "127.0.0.1:4000", "[::1]:4000", "localhost"] {
            assert!(is_allowed_host(host, bound), "{host}");
        }
        for host in ["evil.example:4000", "127.0.0.1.evil.example", "[::2]:4000", "[::1"] {
            assert!(!is_allowed_host(host, bound), "{host}");
        }
    }

    #[test]
    fn only_pages_from_this_machine_are_allowed() {
        for origin in ["http://localhost:5173", "https://127.0.0.1", "http://[::1]:8080", "https://localhost"] {
            assert!(is_allowed_origin(origin), "{origin}");
        }
        for origin in [
            "https://example.com",
            "http://localhost.example.com",
            "http://localhost:80.example.com",
            "file://",
            "null",
            "http://[::1",
        ] {
            assert!(!is_allowed_origin(origin), "{origin}");
        }
    }
}
