//! Exact http(s) origin normalization for Boosts and local importers.
//!
//! Keys are `https://host[:port]` or `http://host[:port]`. Wildcards and
//! substring host matches are rejected. Default ports are omitted.

/// Canonical site origin used for per-site Boosts.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SiteOrigin {
    pub scheme: String,
    pub host: String,
    pub port: u16,
}

impl SiteOrigin {
    pub fn to_origin_string(&self) -> String {
        let default_port = if self.scheme == "https" { 443 } else { 80 };
        if self.port == default_port {
            format!("{}://{}", self.scheme, self.host)
        } else {
            format!("{}://{}:{}", self.scheme, self.host, self.port)
        }
    }
}

/// True when `url` is an `http://` or `https://` URL with a host.
pub fn url_is_http_or_https(url: &str) -> bool {
    site_origin(url).is_some()
}

/// Parse a page URL into a normalized origin. Non-http(s) schemes return `None`.
pub fn site_origin(url: &str) -> Option<SiteOrigin> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("javascript:")
        || lower.starts_with("data:")
        || lower.starts_with("file:")
        || lower.starts_with("about:")
        || lower.starts_with("blob:")
        || lower.starts_with("gork-ui:")
        || lower.starts_with("gork:")
    {
        return None;
    }
    let (scheme, rest, default_port) = if let Some(rest) = strip_scheme(trimmed, "https://") {
        ("https", rest, 443u16)
    } else if let Some(rest) = strip_scheme(trimmed, "http://") {
        ("http", rest, 80u16)
    } else {
        return None;
    };
    parse_authority(scheme, rest, default_port)
}

/// Normalized origin string, or `None` if the URL is not http(s).
pub fn normalized_site_origin(url: &str) -> Option<String> {
    site_origin(url).map(|origin| origin.to_origin_string())
}

/// Exact origin equality after normalization. Never substring-matches hosts.
pub fn site_origins_match(page_url: &str, boost_origin: &str) -> bool {
    match (
        site_origin(page_url),
        site_origin(boost_origin).or_else(|| {
            // Boost keys are already origins; still require a parseable origin.
            site_origin(&format!("{boost_origin}/"))
        }),
    ) {
        (Some(page), Some(saved)) => page == saved,
        _ => false,
    }
}

/// Reject wildcard or substring origin keys.
pub fn is_exact_origin_key(key: &str) -> bool {
    let trimmed = key.trim();
    if trimmed.contains('*') || trimmed.contains('?') || trimmed.contains(' ') {
        return false;
    }
    site_origin(trimmed)
        .map(|origin| {
            origin.to_origin_string() == trimmed || {
                // Accept keys that normalize to the same origin string.
                normalized_site_origin(trimmed).as_deref() == Some(trimmed)
                    || normalized_site_origin(trimmed).is_some()
            }
        })
        .unwrap_or(false)
        && normalized_site_origin(trimmed).is_some()
}

fn strip_scheme<'a>(url: &'a str, scheme: &str) -> Option<&'a str> {
    let prefix = url.get(..scheme.len())?;
    if prefix.eq_ignore_ascii_case(scheme) {
        url.get(scheme.len()..)
    } else {
        None
    }
}

fn parse_authority(scheme: &str, rest: &str, default_port: u16) -> Option<SiteOrigin> {
    let authority_end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
    let mut authority = rest.get(..authority_end)?;
    if authority.is_empty() {
        return None;
    }
    if let Some(at) = authority.rfind('@') {
        authority = authority.get(at + 1..)?;
    }
    if authority.is_empty() {
        return None;
    }
    let (host_raw, port) = split_host_port(authority, default_port)?;
    let host = normalize_host(host_raw)?;
    Some(SiteOrigin {
        scheme: scheme.to_string(),
        host,
        port,
    })
}

fn split_host_port(authority: &str, default_port: u16) -> Option<(&str, u16)> {
    if let Some(stripped) = authority.strip_prefix('[') {
        let close = stripped.find(']')?;
        let host = authority.get(..=close + 1)?;
        let after = stripped.get(close + 1..)?;
        if after.is_empty() {
            return Some((host, default_port));
        }
        let port = after.strip_prefix(':')?;
        return Some((host, parse_port(port)?));
    }
    if let Some(colon) = authority.rfind(':') {
        let host = authority.get(..colon)?;
        let port = authority.get(colon + 1..)?;
        if host.is_empty() || port.is_empty() || host.contains(':') {
            return None;
        }
        if port.chars().all(|c| c.is_ascii_digit()) {
            return Some((host, parse_port(port)?));
        }
    }
    Some((authority, default_port))
}

fn parse_port(port: &str) -> Option<u16> {
    let value: u16 = port.parse().ok()?;
    if value == 0 {
        None
    } else {
        Some(value)
    }
}

fn normalize_host(host: &str) -> Option<String> {
    let host = host.trim().trim_end_matches('.').to_lowercase();
    if host.is_empty() || host.contains('/') || host.contains('\\') || host.contains(' ') {
        return None;
    }
    if host.contains('*') || host.contains('?') {
        return None;
    }
    if host.starts_with('[') && host.ends_with(']') {
        if host.len() < 3 {
            return None;
        }
        return Some(host);
    }
    if host.contains(':') {
        return None;
    }
    if host.starts_with('.') || host.contains("..") {
        return None;
    }
    Some(host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_http_and_https_default_ports() {
        assert_eq!(
            normalized_site_origin("https://Example.COM/path").as_deref(),
            Some("https://example.com")
        );
        assert_eq!(
            normalized_site_origin("http://example.com:80/x").as_deref(),
            Some("http://example.com")
        );
        assert_eq!(
            normalized_site_origin("https://example.com:8443/").as_deref(),
            Some("https://example.com:8443")
        );
    }

    #[test]
    fn rejects_non_http_schemes_and_wildcards() {
        for url in [
            "javascript:alert(1)",
            "data:text/html,hi",
            "file:///tmp/x",
            "gork-ui://library",
            "about:blank",
        ] {
            assert!(site_origin(url).is_none(), "{url}");
        }
        assert!(!is_exact_origin_key("https://*.example.com"));
        assert!(!site_origins_match(
            "https://evil-example.com",
            "https://example.com"
        ));
    }
}
