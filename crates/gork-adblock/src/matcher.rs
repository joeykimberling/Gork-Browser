use std::collections::HashSet;

/// Exact-domain plus parent-domain matcher. `doubleclick.net` matches
/// `ads.doubleclick.net` and never `notdoubleclick.net`.
#[derive(Debug, Clone)]
pub struct DomainMatcher {
    domains: HashSet<String>,
    enabled: bool,
}

impl DomainMatcher {
    pub fn from_rules(rules: &[String]) -> Self {
        Self {
            domains: rules.iter().cloned().collect(),
            enabled: true,
        }
    }

    pub fn bundled() -> Self {
        Self::from_rules(&crate::parse_rules(crate::bundled_list()))
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn is_blocked_host(&self, host: &str) -> bool {
        let Some(host) = normalize_host(host) else {
            return false;
        };
        suffix_blocked(&self.domains, &host)
    }

    pub fn is_blocked_url(&self, url: &str) -> bool {
        if !self.enabled {
            return false;
        }
        extract_host(url)
            .map(|host| suffix_blocked(&self.domains, &host))
            .unwrap_or(false)
    }

    pub fn to_newline_list(&self) -> String {
        let mut domains: Vec<_> = self.domains.iter().cloned().collect();
        domains.sort();
        domains.join("\n")
    }

    pub fn len(&self) -> usize {
        self.domains.len()
    }

    pub fn is_empty(&self) -> bool {
        self.domains.is_empty()
    }
}

fn suffix_blocked(domains: &HashSet<String>, host: &str) -> bool {
    let mut current = host;
    loop {
        if domains.contains(current) {
            return true;
        }
        match current.find('.') {
            Some(index) => current = &current[index + 1..],
            None => return false,
        }
    }
}

/// Lowercase a host, strip a trailing dot and `:port`, and reject empties.
pub fn normalize_host(value: &str) -> Option<String> {
    let mut host = value.trim().trim_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return None;
    }
    if let Some(stripped) = host.strip_prefix('[') {
        let end = stripped.find(']')?;
        host = stripped[..end].to_string();
    } else if let Some((name, port)) = host.rsplit_once(':') {
        if !name.is_empty() && port.chars().all(|c| c.is_ascii_digit()) {
            host = name.trim_end_matches('.').to_string();
        }
    }
    if host.is_empty() || host.contains('/') || host.contains(' ') {
        return None;
    }
    Some(host)
}

/// Extract a normalized host from a URL or bare host. Non-HTTP schemes yield `None`.
pub fn extract_host(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let rest = if let Some(idx) = trimmed.find("://") {
        let scheme = trimmed[..idx].to_ascii_lowercase();
        if scheme != "http" && scheme != "https" {
            return None;
        }
        &trimmed[idx + 3..]
    } else if trimmed.contains('/') || trimmed.contains('?') {
        return None;
    } else {
        trimmed
    };

    let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let hostport = authority
        .rsplit_once('@')
        .map(|(_, h)| h)
        .unwrap_or(authority);
    normalize_host(hostport)
}
