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
        if is_internal_document(current) {
            return NavigationDecision::HandleGorkUi;
        }
        return NavigationDecision::BlockInternal;
    }
    if is_file_url(target) && is_web_document(current) {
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

pub fn is_internal_document(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.is_empty()
        || lower.starts_with("about:")
        || lower.starts_with("file:")
        || lower.starts_with("gork-ui:")
        || lower.starts_with("data:")
}
