//! Navigation lock: web content cannot reach `gork-ui://` or `file://`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationDecision {
    Allow,
    BlockInternal,
    HandleGorkUi,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationRequest<'a> {
    pub current_url: &'a str,
    pub target_url: &'a str,
    pub is_main_frame: bool,
    pub is_popup: bool,
}

pub fn navigation_decision(request: &NavigationRequest<'_>) -> NavigationDecision {
    let target = request.target_url.trim();
    let current = request.current_url.trim();
    if is_gork_ui(target) {
        if is_trusted_internal_caller(current) {
            return NavigationDecision::HandleGorkUi;
        }
        return NavigationDecision::BlockInternal;
    }
    if is_file_url(target) && blocks_untrusted_file_navigation(current) {
        return NavigationDecision::BlockInternal;
    }
    let _ = (request.is_main_frame, request.is_popup);
    NavigationDecision::Allow
}

pub fn is_gork_ui(url: &str) -> bool {
    url.trim().to_ascii_lowercase().starts_with("gork-ui:")
}

pub fn is_file_url(url: &str) -> bool {
    url.trim().to_ascii_lowercase().starts_with("file:")
}

pub fn is_web_document(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// Bundled Settings / Library / Ask Gork pages are the only `file://` callers
/// allowed to emit `gork-ui://` actions.
pub fn is_bundled_ui_file(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase().replace('\\', "/");
    if !lower.starts_with("file:") {
        return false;
    }
    lower.contains("/ui/settings.html")
        || lower.contains("/ui/settings-live.html")
        || lower.contains("/ui/library.html")
        || lower.contains("/ui/ask-gork.html")
}

/// Only `gork-ui://` documents and bundled UI `file://` pages may invoke internal IPC.
pub fn is_trusted_internal_caller(url: &str) -> bool {
    is_gork_ui(url) || is_bundled_ui_file(url)
}

pub fn is_internal_document(url: &str) -> bool {
    is_trusted_internal_caller(url)
}

fn blocks_untrusted_file_navigation(current: &str) -> bool {
    let lower = current.trim().to_ascii_lowercase();
    if lower.is_empty() || lower == "about:blank" {
        return false;
    }
    if is_trusted_internal_caller(current) {
        return false;
    }
    true
}
