//! Corporate egress policy.
//!
//! The hardened client talks to configured OpenCode servers only. Every outbound connection (the
//! ureq connectors built here, the raw TCP dialers that ask [`connect_allowed`]) passes through
//! [`is_allowed`], which checks the destination against the origins registered with [`allow_url`].
//! The list is seeded by `opencode_kit::client::Server::new` / `Server::anonymous` - i.e. by the
//! servers the app itself is configured to talk to - and is fail-closed: an empty list allows
//! nothing.
//!
//! Only `http`/`https` (and their WebSocket aliases `ws`/`wss`, normalized to `http`/`https`) are
//! ever allowed; host names are compared case-insensitively and literally (no wildcards).

use std::collections::HashSet;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::{OnceLock, RwLock};
use std::time::Duration;

static ALLOWED: OnceLock<RwLock<HashSet<String>>> = OnceLock::new();

fn allowed_set() -> &'static RwLock<HashSet<String>> {
    ALLOWED.get_or_init(|| RwLock::new(HashSet::new()))
}

fn normalize_scheme(scheme: &str) -> Option<&'static str> {
    match scheme.to_ascii_lowercase().as_str() {
        "http" | "ws" => Some("http"),
        "https" | "wss" => Some("https"),
        _ => None,
    }
}

fn default_port(scheme: &str) -> u16 {
    if scheme == "https" { 443 } else { 80 }
}

fn host_key(host: &str) -> String {
    let host = host.trim();
    let host = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')).unwrap_or(host);
    host.to_ascii_lowercase().trim_end_matches('.').to_owned()
}

fn entry(scheme: &str, host: &str, port: u16) -> String {
    format!("{scheme}://{}:{port}", host_key(host))
}

/// Splits `scheme://host[:port]` (a full URL is fine: path/query/fragment are dropped).
pub fn parse_origin(url: &str) -> Option<(&'static str, String, u16)> {
    let url = url.trim();
    let (scheme, rest) = url.split_once("://")?;
    let scheme = normalize_scheme(scheme)?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let authority = authority.rsplit_once('@').map(|(_, h)| h).unwrap_or(authority);
    let (host, port) = if let Some(after_bracket) = authority.strip_prefix('[') {
        let (host, tail) = after_bracket.split_once(']')?;
        let port = match tail.strip_prefix(':') {
            Some(p) if !p.is_empty() => p.parse().ok()?,
            _ => default_port(scheme),
        };
        (host.to_owned(), port)
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => (h.to_owned(), p.parse().ok()?),
            _ => (authority.to_owned(), default_port(scheme)),
        }
    };
    if host.is_empty() {
        return None;
    }
    Some((scheme, host, port))
}

/// Registers a configured server origin (full URL or `scheme://host[:port]`) as allowed.
pub fn allow_url(url: &str) {
    if let Some((scheme, host, port)) = parse_origin(url) {
        if let Ok(mut set) = allowed_set().write() {
            set.insert(entry(scheme, &host, port));
        }
    }
}

/// Whether a destination is one of the configured servers.
pub fn is_allowed(scheme: &str, host: &str, port: u16) -> bool {
    let Some(scheme) = normalize_scheme(scheme) else { return false };
    let key = entry(scheme, host, port);
    allowed_set().read().map(|s| s.contains(&key)).unwrap_or(false)
}

/// The denial message, or `Ok(())` when the destination is allowed.
pub fn check(scheme: &str, host: &str, port: u16) -> Result<(), String> {
    if is_allowed(scheme, host, port) {
        return Ok(());
    }
    let msg = format!(
        "blocked by corporate egress policy: {scheme}://{}:{port} is not a configured OpenCode server",
        host_key(host)
    );
    eprintln!("[corp-egress] {msg}");
    Err(msg)
}

/// Checks a full URL's origin against the policy.
pub fn check_url(url: &str) -> Result<(), String> {
    let Some((scheme, host, port)) = parse_origin(url) else {
        return Err(format!("blocked by corporate egress policy: invalid origin in {url}"));
    };
    check(scheme, &host, port)
}

fn deny(msg: String) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::PermissionDenied, msg)
}

/// `ureq::Error` for a destination the policy refuses.
pub fn blocked_io(msg: String) -> ureq::Error {
    ureq::Error::Io(deny(msg))
}

/// Checks a `ureq` URI (scheme, host, port) before any DNS lookup or connect happens.
pub fn check_uri(uri: &ureq::http::Uri) -> Result<(), ureq::Error> {
    let scheme = uri.scheme_str().unwrap_or("http");
    let Some(host) = uri.host() else {
        return Err(blocked_io("blocked by corporate egress policy: request without a host".to_owned()));
    };
    let port = uri.port_u16().unwrap_or_else(|| default_port(scheme));
    check(scheme, host, port).map_err(blocked_io)
}

/// Resolves `host:port` after the policy allowed it. DNS for a non-configured host never happens.
pub fn resolve_allowed(scheme: &str, host: &str, port: u16) -> std::io::Result<Vec<SocketAddr>> {
    check(scheme, host, port).map_err(deny)?;
    let bare = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')).unwrap_or(host);
    (bare, port).to_socket_addrs().map(|it| it.collect())
}

/// Connects a TCP socket to a configured server (policy checked before DNS) with a timeout.
pub fn connect_allowed(scheme: &str, host: &str, port: u16, timeout: Duration) -> std::io::Result<TcpStream> {
    let addrs = resolve_allowed(scheme, host, port)?;
    let mut last = std::io::Error::new(std::io::ErrorKind::NotFound, "no addresses resolved");
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, timeout) {
            Ok(stream) => return Ok(stream),
            Err(err) => last = err,
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The allowed list is process-wide, so the policy is one test in a fixed order.
    #[test]
    fn fail_closed_and_exact_origins_only() {
        // Nothing configured: nothing leaves.
        assert!(check("http", "127.0.0.1", 4899).is_err(), "an empty list allows nothing");
        allow_url("ftp://127.0.0.1:4899/");
        assert!(check("ftp", "127.0.0.1", 4899).is_err(), "only http(s) and their WebSocket aliases register");

        allow_url("http://user:pw@127.0.0.1:4899/api?x=1#y");
        allow_url("HTTPS://Example.COM/");
        assert!(check("http", "127.0.0.1", 4899).is_ok(), "the path, query and credentials of the URL are not the origin");
        assert!(check("ws", "127.0.0.1", 4899).is_ok(), "ws is the http origin");
        assert!(check("wss", "example.com", 443).is_ok(), "hosts fold case, https defaults to 443");
        assert!(check("https", "EXAMPLE.com.", 443).is_ok(), "a trailing dot is the same host");

        for (scheme, host, port) in [
            ("http", "127.0.0.1", 4900),
            ("https", "127.0.0.1", 4899),
            ("http", "127.0.0.2", 4899),
            ("https", "example.com", 8443),
            ("http", "example.com", 80),
            ("http", "sub.example.com", 443),
            ("file", "127.0.0.1", 4899),
        ] {
            assert!(check(scheme, host, port).is_err(), "{scheme}://{host}:{port} is not a configured server");
        }
    }
}
