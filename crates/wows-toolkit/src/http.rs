//! How the app reaches the services it calls: the TLS provider, and the name it goes by.

use wows_toolkit_services::http::UserAgent;

/// Identifies the desktop app to the services it calls, apart from their other clients.
pub const USER_AGENT: UserAgent = UserAgent::new(concat!("wows-toolkit/", env!("CARGO_PKG_VERSION")));

/// Chooses what every TLS connection of the process is encrypted with. The dependencies enable more
/// than one provider, so `rustls` cannot pick one itself and panics when none is chosen.
#[expect(deprecated, reason = "the providers with post-quantum algorithms need a newer processor or a C build")]
pub fn install_tls_provider() {
    // Refused only when one is installed already.
    let _ = rustls::crypto::ring::default_provider().install_default();
}
