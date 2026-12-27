use gork_core_types::ask_gork::{
    ask_gork_dispatch_after_clipboard, AskGorkDispatchResult, ASK_GORK_CLIPBOARD_ERROR,
};
use gork_core_types::passwords::{PasswordDropdownRow, PasswordDropdownState};

#[test]
fn dropdown_keyboard_selection_and_https_gate() {
    let rows = vec![
        PasswordDropdownRow {
            username: "ada".into(),
            site_label: "Example".into(),
            source: "Apple Passwords CSV".into(),
        },
        PasswordDropdownRow {
            username: "grace".into(),
            site_label: "Example".into(),
            source: "iCloud for Windows".into(),
        },
    ];
    let mut state = PasswordDropdownState::open_for_url("https://example.com/login", rows.clone());
    state.move_down();
    assert_eq!(state.selected_row().unwrap().username, "grace");
    state.move_up();
    assert_eq!(state.selected_row().unwrap().username, "ada");
    assert!(state.can_autofill());

    let blocked = PasswordDropdownState::open_for_url("http://example.com", rows);
    assert_eq!(blocked.empty_message(), "Autofill requires HTTPS");
    assert!(!blocked.can_autofill());
}

#[test]
fn ask_gork_clipboard_error_status_is_explicit() {
    assert_eq!(
        ask_gork_dispatch_after_clipboard(false),
        AskGorkDispatchResult::ClipboardFailed
    );
    assert!(ASK_GORK_CLIPBOARD_ERROR
        .to_ascii_lowercase()
        .contains("clipboard"));
}
