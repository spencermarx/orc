//! Localhost-only bind + origin/token handshake (§4.7).
//!
//! The server binds `127.0.0.1` only and requires a token handshake before serving commands or
//! subscriptions. A connection from a non-loopback address, with no/wrong token, or from a
//! non-localhost web origin is rejected. Remote/network exposure is out of scope for this phase
//! (D4) — there is no RCE-by-design surface.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

/// The only address the daemon binds — loopback, never a routable interface.
pub const BIND_ADDR: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

/// Build the bind socket address for a port.
pub const fn bind_addr(port: u16) -> SocketAddr {
    SocketAddr::new(BIND_ADDR, port)
}

/// The handshake configuration (a per-session token minted at daemon start).
#[derive(Debug, Clone)]
pub struct AuthConfig {
    token: String,
}

/// Why a handshake was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthError {
    /// The peer is not on the loopback interface.
    NonLoopbackPeer,
    /// No token was presented.
    MissingToken,
    /// The presented token does not match.
    BadToken,
    /// The web `Origin` is not localhost.
    NonLocalhostOrigin,
}

impl AuthConfig {
    pub fn new(token: impl Into<String>) -> Self {
        Self {
            token: token.into(),
        }
    }

    /// Authorize a connection by peer address, presented token, and (optional) web origin.
    ///
    /// A native client may omit `Origin`; a browser must present a localhost origin.
    pub fn authorize(
        &self,
        peer: IpAddr,
        token: Option<&str>,
        origin: Option<&str>,
    ) -> Result<(), AuthError> {
        if !peer.is_loopback() {
            return Err(AuthError::NonLoopbackPeer);
        }
        let token = token.ok_or(AuthError::MissingToken)?;
        // Constant-ish comparison is sufficient for a localhost-only secret.
        if token != self.token {
            return Err(AuthError::BadToken);
        }
        if let Some(origin) = origin {
            if !is_localhost_origin(origin) {
                return Err(AuthError::NonLocalhostOrigin);
            }
        }
        Ok(())
    }
}

/// Whether a browser `Origin` header points at the local machine (or the Tauri shell).
pub fn is_localhost_origin(origin: &str) -> bool {
    const ALLOWED: [&str; 4] = [
        "http://127.0.0.1",
        "http://localhost",
        "https://127.0.0.1",
        "https://localhost",
    ];
    ALLOWED
        .iter()
        .any(|p| origin == *p || origin.starts_with(&format!("{p}:")))
        || origin.starts_with("tauri://")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv6Addr;

    fn cfg() -> AuthConfig {
        AuthConfig::new("s3cret")
    }

    #[test]
    fn binds_loopback_only() {
        assert!(BIND_ADDR.is_loopback());
        assert_eq!(bind_addr(8787).ip(), IpAddr::V4(Ipv4Addr::LOCALHOST));
    }

    #[test]
    fn accepts_loopback_with_valid_token_and_localhost_origin() {
        let loop4 = IpAddr::V4(Ipv4Addr::LOCALHOST);
        assert!(cfg()
            .authorize(loop4, Some("s3cret"), Some("http://127.0.0.1:5173"))
            .is_ok());
        // IPv6 loopback and a native client (no Origin) are fine too.
        let loop6 = IpAddr::V6(Ipv6Addr::LOCALHOST);
        assert!(cfg().authorize(loop6, Some("s3cret"), None).is_ok());
    }

    #[test]
    fn rejects_non_loopback_peer() {
        let remote = IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7));
        assert_eq!(
            cfg().authorize(remote, Some("s3cret"), None),
            Err(AuthError::NonLoopbackPeer)
        );
    }

    #[test]
    fn rejects_bad_or_missing_token() {
        let loop4 = IpAddr::V4(Ipv4Addr::LOCALHOST);
        assert_eq!(
            cfg().authorize(loop4, Some("wrong"), None),
            Err(AuthError::BadToken)
        );
        assert_eq!(
            cfg().authorize(loop4, None, None),
            Err(AuthError::MissingToken)
        );
    }

    #[test]
    fn rejects_non_localhost_origin() {
        let loop4 = IpAddr::V4(Ipv4Addr::LOCALHOST);
        assert_eq!(
            cfg().authorize(loop4, Some("s3cret"), Some("https://evil.example.com")),
            Err(AuthError::NonLocalhostOrigin)
        );
    }
}
