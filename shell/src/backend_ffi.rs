use gork_backend::{Backend, ViewHandle};
use gork_core_types::ask_gork::ASK_GORK_MAX_PAGE_CHARS;

/// On-demand page text extraction. Call only after an explicit This Page Ask Gork action.
pub fn extract_page_context(backend: &Backend, view: ViewHandle) -> String {
    backend
        .extract_page_context(view, ASK_GORK_MAX_PAGE_CHARS as u32)
        .unwrap_or_default()
}

/// Autofill after the user explicitly selects an account. Never call on page load.
pub fn autofill_credentials(
    backend: &Backend,
    view: ViewHandle,
    username: &str,
    password: &str,
    expected_origin: &str,
) -> bool {
    backend
        .autofill_credentials(view, username, password, expected_origin)
        .is_ok()
}
