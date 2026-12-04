//! The local API settings: whether it serves, and the loopback port it listens on.

use std::net::Ipv4Addr;
use std::net::SocketAddr;
use std::num::NonZeroU16;

use serde::Deserialize;
use serde::Serialize;

use crate::mcp::McpPort;

/// The page that documents the API, on the main branch so it describes the current release.
pub const DOCS_URL: &str = "https://github.com/landaire/wows-toolkit/blob/main/docs/local-api.md";

/// The local API settings, stored as one row under [`crate::settings::keys::LOCAL_API`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalApiSettings {
    /// Whether the server runs. It starts with the program while this is set.
    #[serde(default)]
    pub enabled: bool,

    #[serde(default = "default_port")]
    pub port: McpPort,
}

impl LocalApiSettings {
    /// A fixed port, so the documented examples work without configuration. Below the ephemeral
    /// ranges of Linux (32768 up) and Windows (49152 up), where an outgoing connection could hold
    /// it.
    pub const DEFAULT_PORT: McpPort = McpPort::new(NonZeroU16::new(27_810).expect("the default port is not 0"));

    pub const fn new() -> Self {
        Self { enabled: false, port: Self::DEFAULT_PORT }
    }

    /// The address to listen on. The API has no authentication, so it listens on loopback only.
    pub fn socket_address(&self) -> SocketAddr {
        SocketAddr::new(Ipv4Addr::LOCALHOST.into(), self.port.get())
    }
}

impl Default for LocalApiSettings {
    /// A server that is off, on the default port.
    fn default() -> Self {
        Self::new()
    }
}

const fn default_port() -> McpPort {
    LocalApiSettings::DEFAULT_PORT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_without_a_port_reads_the_default() {
        let read: LocalApiSettings = serde_json::from_str(r#"{"enabled":true}"#).unwrap();

        assert_eq!(read, LocalApiSettings { enabled: true, ..LocalApiSettings::new() });
        assert_eq!(read.socket_address().to_string(), "127.0.0.1:27810");
    }
}
