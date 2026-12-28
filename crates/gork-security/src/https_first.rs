//! HTTPS-First upgrades and local/LAN exemptions.

use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use gork_core_types::site_origin;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpsFirstDecision {
    Navigate(String),
    Upgrade { from: String, to: String },
}

#[derive(Debug, Default, Clone)]
pub struct HttpsFirstSession {
    bypass_origins: HashSet<String>,
}

impl HttpsFirstSession {
    pub fn allow_http_this_session(&mut self, origin: &str) {
        if let Some(normalized) = session_origin_key(origin) {
            self.bypass_origins.insert(normalized);
        }
    }

    pub fn is_bypassed(&self, url: &str) -> bool {
        session_origin_key(url)
            .map(|key| self.bypass_origins.contains(&key))
            .unwrap_or(false)
    }

    pub fn clear(&mut self) {
        self.bypass_origins.clear();
    }

    pub fn bypass_hosts(&self) -> impl Iterator<Item = &str> {
        self.bypass_origins.iter().map(String::as_str)
    }
}

/// Localhost, loopback, RFC1918, and IPv4 link-local hosts stay on HTTP.
pub fn https_first_exempt_host(host: &str) -> bool {
    let host = host.trim().trim_matches(|c| c == '[' || c == ']');
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        return ip_is_local(ip);
    }
    if let Some(mapped) = host.strip_prefix("::ffff:") {
        if let Ok(ip) = mapped.parse::<Ipv4Addr>() {
            return ip_is_local(IpAddr::V4(ip));
        }
    }
    false
}

pub fn upgrade_http_url(
    url: &str,
    https_first_enabled: bool,
    session: &HttpsFirstSession,
    hsts_requires_https: bool,
) -> HttpsFirstDecision {
    let Some(origin) = site_origin(url) else {
        return HttpsFirstDecision::Navigate(url.to_string());
    };
    if origin.scheme != "http" {
        return HttpsFirstDecision::Navigate(url.to_string());
    }
    // HSTS always wins over a session HTTP bypass, HTTPS-First off, or LAN exemptions.
    if hsts_requires_https {
        let upgraded = rewrite_http_to_https(url);
        return HttpsFirstDecision::Upgrade {
            from: url.trim().to_string(),
            to: upgraded,
        };
    }
    if session.is_bypassed(url) {
        return HttpsFirstDecision::Navigate(url.trim().to_string());
    }
    if https_first_exempt_host(&origin.host) {
        return HttpsFirstDecision::Navigate(url.trim().to_string());
    }
    if !https_first_enabled {
        return HttpsFirstDecision::Navigate(url.trim().to_string());
    }
    let upgraded = rewrite_http_to_https(url);
    HttpsFirstDecision::Upgrade {
        from: url.trim().to_string(),
        to: upgraded,
    }
}

/// "Continue to HTTP" is only valid after an HTTPS-First upgrade of `http://`.
pub fn https_http_fallback_allowed(
    hsts_requires_https: bool,
    upgraded_from_http: bool,
    tls_certificate_error: bool,
) -> bool {
    upgraded_from_http && !hsts_requires_https && !tls_certificate_error
}

pub fn rewrite_http_to_https(url: &str) -> String {
    let url = url.trim();
    if let Some(rest) = url.get(7..) {
        if url
            .get(..7)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("http://"))
        {
            return format!("https://{rest}");
        }
    }
    url.to_string()
}

fn session_origin_key(url: &str) -> Option<String> {
    site_origin(url).map(|origin| origin.host)
}

fn ip_is_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => ipv4_is_local(v4),
        IpAddr::V6(v6) => ipv6_is_local(v6),
    }
}

fn ipv4_is_local(ip: Ipv4Addr) -> bool {
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.octets()[0] == 10
        || (ip.octets()[0] == 172 && (16..=31).contains(&ip.octets()[1]))
        || (ip.octets()[0] == 192 && ip.octets()[1] == 168)
        || (ip.octets()[0] == 169 && ip.octets()[1] == 254)
}

fn ipv6_is_local(ip: Ipv6Addr) -> bool {
    if ip.is_loopback() {
        return true;
    }
    if let Some(v4) = ip.to_ipv4_mapped() {
        return ipv4_is_local(v4);
    }
    let segments = ip.segments();
    // Unique local fc00::/7 and link-local fe80::/10.
    (segments[0] & 0xfe00) == 0xfc00 || (segments[0] & 0xffc0) == 0xfe80
}
