/// Hosts and SDK markers that must never appear as runtime dependencies
/// or automatic upload destinations.
pub const FORBIDDEN_MARKERS: &[&str] = &[
    "orionfeedback.org",
    "orionbrowser.com",
    "browser.kagi.com",
    "help.kagi.com",
    "google-analytics.com",
    "googletagmanager.com",
    "sentry.io",
    "crashlytics",
    "mixpanel.com",
    "segment.io",
    "kagi-orion-windows-artifacts",
    "storage.googleapis.com",
];

pub const FORBIDDEN_HTTP_CRATES: &[&str] = &[
    "reqwest",
    "ureq",
    "hyper",
    "surf",
    "isahc",
    "sentry",
    "crash-handler",
];

pub fn find_forbidden_markers(text: &str) -> Vec<&'static str> {
    FORBIDDEN_MARKERS
        .iter()
        .copied()
        .filter(|marker| text.contains(marker))
        .collect()
}

pub fn find_forbidden_http_crates(cargo_toml: &str) -> Vec<&'static str> {
    FORBIDDEN_HTTP_CRATES
        .iter()
        .copied()
        .filter(|name| {
            cargo_toml.lines().any(|line| {
                let trimmed = line.trim();
                trimmed.starts_with(name)
                    && trimmed[name.len()..]
                        .chars()
                        .next()
                        .is_some_and(|c| c == ' ' || c == '=' || c == '.')
            })
        })
        .collect()
}
