//! The HTTP client every provider uses, and the address rules.

use std::net::IpAddr;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use rustls::crypto::CryptoProvider;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::error::{AgentError, ErrorKind};

/// A client that trusts the operating system's certificates and proxy settings (so it works
/// on company networks), returns HTTP error statuses as responses, never follows redirects
/// (a key must not travel to another host), gives up connecting after 15 s and waits at most
/// 120 s for the response headers. The body of a streamed reply has no time limit.
pub fn http_agent() -> ureq::Agent {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .root_certs(RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(crypto_provider())
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .proxy(ureq::Proxy::try_from_env())
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(120)))
        .user_agent(concat!("OrbitEngine/", env!("CARGO_PKG_VERSION")))
        .build()
        .new_agent()
}

/// The `ring` provider (no cmake or nasm needed to build on Windows), created once and also
/// installed as the process default.
pub(crate) fn crypto_provider() -> Arc<CryptoProvider> {
    static PROVIDER: OnceLock<Arc<CryptoProvider>> = OnceLock::new();
    PROVIDER
        .get_or_init(|| {
            // rustls marks `ring` deprecated because it lacks post-quantum key exchange; the
            // alternative (aws-lc) needs cmake/nasm to build on Windows customer CI.
            #[allow(deprecated)]
            let provider = rustls::crypto::ring::default_provider();
            // Fails only when another provider is already the default; ours is passed
            // explicitly anyway.
            let _ = provider.clone().install_default();
            Arc::new(provider)
        })
        .clone()
}

/// Turns a failure below HTTP (no connection, timeout, TLS) into an [`AgentError`].
pub fn transport_error(err: ureq::Error, provider: &str, local: bool) -> AgentError {
    let kind = match err {
        ureq::Error::Io(_)
        | ureq::Error::Timeout(_)
        | ureq::Error::HostNotFound
        | ureq::Error::ConnectionFailed
        | ureq::Error::ConnectProxyFailed(_)
        | ureq::Error::Protocol(_)
        | ureq::Error::BodyStalled => ErrorKind::Network,
        _ => ErrorKind::Other,
    };
    AgentError::new(kind, provider, err.to_string()).with_local(local)
}

/// Lower-cased scheme and host of `url`, if it has both.
fn scheme_and_host(url: &str) -> Option<(String, String)> {
    let (scheme, rest) = url.trim().split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = match host_port.strip_prefix('[') {
        Some(v6) => v6.split_once(']')?.0,
        None => host_port.split(':').next().unwrap_or(""),
    };
    if scheme.is_empty() || host.is_empty() {
        return None;
    }
    Some((scheme.to_ascii_lowercase(), host.to_ascii_lowercase()))
}

fn is_local_host(host: &str) -> bool {
    if host == "localhost" {
        return true;
    }
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private(),
        Ok(IpAddr::V6(ip)) => {
            ip.is_loopback()
                || ip
                    .to_ipv4_mapped()
                    .is_some_and(|v4| v4.is_loopback() || v4.is_private())
        }
        Err(_) => false,
    }
}

/// The address points at this computer or a private network (localhost, 127.0.0.0/8, ::1,
/// 10/8, 172.16/12, 192.168/16).
pub fn is_local_url(url: &str) -> bool {
    scheme_and_host(url).is_some_and(|(_, host)| is_local_host(&host))
}

/// Keys only travel encrypted: `https` is required, except for local addresses.
pub fn check_url(url: &str, provider: &str) -> Result<(), AgentError> {
    let Some((scheme, host)) = scheme_and_host(url) else {
        return Err(AgentError::new(
            ErrorKind::Other,
            provider,
            format!("not a valid address: {url:?}"),
        ));
    };
    match scheme.as_str() {
        "https" => Ok(()),
        "http" if is_local_host(&host) => Ok(()),
        _ => Err(AgentError::new(
            ErrorKind::Other,
            provider,
            format!(
                "the address must use https (http is only allowed for local addresses): {url:?}"
            ),
        )),
    }
}
