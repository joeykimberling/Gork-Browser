//! Third-party cookie exception matching. Policy itself is applied in WebKit.

use gork_core_types::site_origin;

#[derive(Debug, Clone, Default)]
pub struct CookieExceptionStore {
    pub origins: Vec<String>,
}

impl CookieExceptionStore {
    pub fn allows(&self, url: &str) -> bool {
        let Some(origin) = site_origin(url) else {
            return false;
        };
        self.origins.iter().any(|item| {
            site_origin(item)
                .map(|saved| saved.host == origin.host)
                .unwrap_or_else(|| item.eq_ignore_ascii_case(&origin.host))
        })
    }
}

/// When blocking is on, third-party cookies are denied unless the top-level
/// origin is on the exception list.
pub fn cookie_policy_allows_third_party(
    block_third_party_cookies: bool,
    top_level_url: &str,
    exceptions: &CookieExceptionStore,
) -> bool {
    if !block_third_party_cookies {
        return true;
    }
    exceptions.allows(top_level_url)
}
