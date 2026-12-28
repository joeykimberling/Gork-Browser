//! Unsolicited popup policy.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupDecision {
    Allow,
    Block,
}

/// Allow a popup only when blocking is off or the navigation has a user gesture.
pub fn popup_allowed(block_popups: bool, has_user_gesture: bool) -> PopupDecision {
    if !block_popups || has_user_gesture {
        PopupDecision::Allow
    } else {
        PopupDecision::Block
    }
}
