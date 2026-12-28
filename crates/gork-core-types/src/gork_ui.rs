//! Sender-view gating for `gork-ui://` modal actions.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GorkUiModal {
    Settings,
    Ask,
    Feedback,
    Library,
    Shield,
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
            | ("shield", GorkUiModal::Shield)
            | ("interstitial", GorkUiModal::Other)
            | ("permission", GorkUiModal::Other)
            | ("certs", GorkUiModal::Other)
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
        assert!(gork_ui_sender_allowed("interstitial", GorkUiModal::Other));
        assert!(gork_ui_sender_allowed("permission", GorkUiModal::Other));
        assert!(gork_ui_sender_allowed("certs", GorkUiModal::Other));
        assert!(!gork_ui_sender_allowed(
            "interstitial",
            GorkUiModal::Settings
        ));
        assert!(!gork_ui_sender_allowed("certs", GorkUiModal::Library));
        assert!(!gork_ui_sender_allowed("permission", GorkUiModal::Ask));
        assert!(gork_ui_sender_allowed("shield", GorkUiModal::Shield));
        assert!(!gork_ui_sender_allowed("shield", GorkUiModal::Settings));
    }
}
