//! Strict HTTPS origin parsing and comparison.
//!
//! Hosts are lowercased, default port 443 is applied, and matching is exact.
//! `evil-example.com` never matches `example.com`.

/// Canonical HTTPS origin used for credential matching.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpsOrigin {
    pub host: String,
    pub port: u16,
}

/// Parse a URL into an HTTPS origin. Non-HTTPS schemes return `None`.
pub fn https_origin(url: &str) -> Option<HttpsOrigin> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("file:")
        || lower.starts_with("about:")
        || lower.starts_with("javascript:")
        || lower.starts_with("data:")
        || lower.starts_with("blob:")
    {
        return None;
    }

    let rest = if let Some(rest) = strip_https_scheme(trimmed) {
        rest
    } else if trimmed.contains("://") {
        return None;
    } else {
        // Bare hosts from CSV rows are treated as HTTPS.
        trimmed
    };

    parse_authority(rest)
}

/// True when both URLs are HTTPS and share host + port after normalization.
pub fn origins_match(page_url: &str, credential_url: &str) -> bool {
    match (https_origin(page_url), https_origin(credential_url)) {
        (Some(page), Some(saved)) => page == saved,
        _ => false,
    }
}

fn strip_https_scheme(url: &str) -> Option<&str> {
    let bytes = url.as_bytes();
    if bytes.len() >= 8 && url[..8].eq_ignore_ascii_case("https://") {
        Some(&url[8..])
    } else {
        None
    }
}

fn parse_authority(rest: &str) -> Option<HttpsOrigin> {
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let mut authority = &rest[..authority_end];
    if authority.is_empty() {
        return None;
    }
    if let Some(at) = authority.rfind('@') {
        authority = &authority[at + 1..];
    }
    if authority.is_empty() {
        return None;
    }

    let (host_raw, port) = split_host_port(authority)?;
    let host = normalize_host(host_raw)?;
    Some(HttpsOrigin { host, port })
}

fn split_host_port(authority: &str) -> Option<(&str, u16)> {
    if let Some(stripped) = authority.strip_prefix('[') {
        let close = stripped.find(']')?;
        let host = &authority[..=close + 1];
        let after = &stripped[close + 1..];
        if after.is_empty() {
            return Some((host, 443));
        }
        let port = after.strip_prefix(':')?;
        return Some((host, parse_port(port)?));
    }

    if let Some(colon) = authority.rfind(':') {
        let host = &authority[..colon];
        let port = &authority[colon + 1..];
        if host.is_empty() || port.is_empty() || host.contains(':') {
            return None;
        }
        if port.chars().all(|c| c.is_ascii_digit()) {
            return Some((host, parse_port(port)?));
        }
    }
    Some((authority, 443))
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
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() || host.contains('/') || host.contains(' ') {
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
    // Reject empty labels and obvious junk.
    if host.starts_with('.') || host.contains("..") {
        return None;
    }
    Some(host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_default_port_and_explicit_443_match() {
        assert!(origins_match(
            "https://example.com/login",
            "https://example.com:443/signin"
        ));
        assert_eq!(
            https_origin("https://Example.COM/path").unwrap(),
            HttpsOrigin {
                host: "example.com".into(),
                port: 443
            }
        );
    }

    #[test]
    fn rejects_non_https_schemes() {
        for url in [
            "http://example.com",
            "file:///tmp/x",
            "about:blank",
            "javascript:alert(1)",
            "data:text/html,hi",
        ] {
            assert!(https_origin(url).is_none(), "{url}");
            assert!(!origins_match(url, "https://example.com"));
        }
    }

    #[test]
    fn never_substring_matches_hosts() {
        assert!(!origins_match(
            "https://evil-example.com",
            "https://example.com"
        ));
        assert!(!origins_match(
            "https://example.com.evil.test",
            "https://example.com"
        ));
        assert!(!origins_match(
            "https://notexample.com",
            "https://example.com"
        ));
    }

    #[test]
    fn port_and_scheme_mismatches_are_rejected() {
        assert!(!origins_match(
            "https://example.com:8443",
            "https://example.com"
        ));
        assert!(!origins_match("http://example.com", "https://example.com"));
        assert!(!origins_match(
            "https://login.example.com",
            "https://example.com"
        ));
    }
}
