use crate::matcher::normalize_host;

/// Parse a hosts file, EasyList domain lines, or a plain domain list.
pub fn parse_rules(text: &str) -> Vec<String> {
    let mut rules = Vec::new();
    for raw in text.lines() {
        if let Some(domain) = parse_line(raw) {
            if !rules.iter().any(|existing| existing == &domain) {
                rules.push(domain);
            }
        }
    }
    rules
}

fn parse_line(raw: &str) -> Option<String> {
    let line = raw.trim();
    if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
        return None;
    }

    if let Some(rest) = line.strip_prefix("||") {
        let domain = rest.split(['^', '$', '/', '|']).next().unwrap_or("").trim();
        return accept_domain(domain);
    }

    let mut parts = line.split_whitespace();
    let first = parts.next()?;
    if is_hosts_ip(first) {
        let domain = parts.next()?;
        return accept_domain(domain);
    }
    if parts.next().is_some() {
        return None;
    }
    accept_domain(first)
}

fn accept_domain(value: &str) -> Option<String> {
    let host = normalize_host(value)?;
    if is_ignored_host(&host) {
        return None;
    }
    Some(host)
}

fn is_hosts_ip(value: &str) -> bool {
    matches!(value, "0.0.0.0" | "127.0.0.1" | "::1" | "::")
}

fn is_ignored_host(host: &str) -> bool {
    matches!(
        host,
        "localhost"
            | "localhost.localdomain"
            | "local"
            | "broadcasthost"
            | "ip6-localhost"
            | "ip6-loopback"
            | "ip6-localnet"
            | "ip6-mcastprefix"
            | "ip6-allnodes"
            | "ip6-allrouters"
            | "ip6-allhosts"
    ) || !host.contains('.')
}
