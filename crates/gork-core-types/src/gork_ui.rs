//! Sender-view gating for `gork-ui://` modal actions.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GorkUiModal {
    Settings,
    Ask,
    Feedback,
    Library,
    Other,
}

/// Only the modal that owns a `gork-ui://` host may dispatch that host's actions.
pub fn gork_ui_sender_allowed(host: &str, sender: GorkUiModal) -> bool {
    matches!(
        (host, sender),
        ("settings", GorkUiModal::Settings)
            | ("ask", GorkUiModal::Ask)
            | ("feedback", GorkUiModal::Feedback)
            | ("library", GorkUiModal::Library)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gork_ui_actions_require_the_matching_modal_view() {
        assert!(gork_ui_sender_allowed("settings", GorkUiModal::Settings));
        assert!(gork_ui_sender_allowed("ask", GorkUiModal::Ask));
        assert!(!gork_ui_sender_allowed("settings", GorkUiModal::Ask));
        assert!(!gork_ui_sender_allowed("ask", GorkUiModal::Settings));
        assert!(!gork_ui_sender_allowed("settings", GorkUiModal::Other));
        assert!(!gork_ui_sender_allowed("ask", GorkUiModal::Other));
        assert!(!gork_ui_sender_allowed("totp", GorkUiModal::Settings));
        assert!(gork_ui_sender_allowed("library", GorkUiModal::Library));
        assert!(!gork_ui_sender_allowed("library", GorkUiModal::Other));
        assert!(!gork_ui_sender_allowed("library", GorkUiModal::Settings));
    }
}
