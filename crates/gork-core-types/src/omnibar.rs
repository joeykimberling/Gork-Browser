use percent_encoding::{utf8_percent_encode, AsciiSet, CONTROLS};

/// Default Kagi search template. `%s` is replaced with the encoded query.
pub const KAGI_SEARCH_TEMPLATE: &str = "https://kagi.com/search?q=%s";

const QUERY_ENCODE: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'&')
    .add(b'+')
    .add(b'<')
    .add(b'>')
    .add(b'?')
    .add(b'`')
    .add(b'{')
    .add(b'}');

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OmnibarResolution {
    Empty,
    Url {
        url: String,
    },
    Search {
        query: String,
        url: String,
    },
    Bang {
        bang: String,
        query: String,
        url: String,
    },
}

impl OmnibarResolution {
    pub fn target_url(&self) -> Option<&str> {
        match self {
            Self::Empty => None,
            Self::Url { url } | Self::Search { url, .. } | Self::Bang { url, .. } => Some(url),
        }
    }

    pub fn is_search(&self) -> bool {
        matches!(self, Self::Search { .. } | Self::Bang { .. })
    }
}

/// Resolve omnibar text to a navigation URL or a Kagi search.
///
/// Non-URL input always routes to Kagi. Keystrokes are never sent to
/// third-party search engines from this resolver.
pub fn resolve_omnibar(input: &str) -> OmnibarResolution {
    resolve_omnibar_with_template(input, KAGI_SEARCH_TEMPLATE)
}

pub fn resolve_omnibar_with_template(input: &str, template: &str) -> OmnibarResolution {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return OmnibarResolution::Empty;
    }

    if let Some(bang) = parse_bang(trimmed) {
        return OmnibarResolution::Bang {
            bang: bang.0,
            query: bang.1.clone(),
            url: search_url(template, trimmed),
        };
    }

    if is_probably_url(trimmed) {
        return OmnibarResolution::Url {
            url: normalize_url(trimmed),
        };
    }

    OmnibarResolution::Search {
        query: trimmed.to_string(),
        url: search_url(template, trimmed),
    }
}

pub fn search_url(template: &str, query: &str) -> String {
    let encoded = utf8_percent_encode(query, QUERY_ENCODE).to_string();
    if template.contains("%s") {
        template.replace("%s", &encoded)
    } else {
        format!("{template}{encoded}")
    }
}

fn parse_bang(input: &str) -> Option<(String, String)> {
    let rest = input.strip_prefix('!')?;
    let mut parts = rest.splitn(2, char::is_whitespace);
    let bang = parts.next()?.trim();
    if bang.is_empty()
        || !bang
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return None;
    }
    let query = parts.next().unwrap_or("").trim().to_string();
    Some((bang.to_string(), query))
}

fn normalize_url(input: &str) -> String {
    if has_scheme(input) || input.starts_with("about:") {
        input.to_string()
    } else {
        format!("https://{input}")
    }
}

fn is_probably_url(input: &str) -> bool {
    if input.contains(char::is_whitespace) {
        return false;
    }
    if input.starts_with("about:") || has_scheme(input) {
        return true;
    }
    if is_ipv4(input) || looks_like_ipv6(input) || is_localhost(input) {
        return true;
    }
    looks_like_hostname(input)
}

fn has_scheme(input: &str) -> bool {
    input.contains("://")
}

fn is_localhost(input: &str) -> bool {
    let host = input.split(['/', '?', '#']).next().unwrap_or(input);
    let host = host.split(':').next().unwrap_or(host);
    host.eq_ignore_ascii_case("localhost")
}

fn is_ipv4(input: &str) -> bool {
    let hostport = input.split(['/', '?', '#']).next().unwrap_or(input);
    let host = hostport.split(':').next().unwrap_or(hostport);
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() == 4
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.parse::<u8>().is_ok())
}

fn looks_like_ipv6(input: &str) -> bool {
    let host = input
        .strip_prefix('[')
        .and_then(|s| s.split(']').next())
        .unwrap_or(input);
    host.contains(':') && host.chars().all(|c| c.is_ascii_hexdigit() || c == ':')
}

fn looks_like_hostname(input: &str) -> bool {
    let hostport = input.split(['/', '?', '#']).next().unwrap_or(input);
    let host = hostport.split(':').next().unwrap_or(hostport);
    if !host.contains('.') {
        return false;
    }
    let labels: Vec<&str> = host.split('.').collect();
    if labels.iter().any(|l| l.is_empty()) {
        return false;
    }
    let tld = labels.last().copied().unwrap_or("");
    tld.len() >= 2
        && tld.chars().all(|c| c.is_ascii_alphabetic())
        && labels
            .iter()
            .all(|label| label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
}

/// Split a URL into a primary domain and a muted remainder for unfocused display.
pub fn domain_emphasis(url: &str) -> (String, String) {
    let without_scheme = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    match without_scheme.find('/') {
        Some(idx) => (
            without_scheme[..idx].to_string(),
            without_scheme[idx..].to_string(),
        ),
        None => (without_scheme.to_string(), String::new()),
    }
}
