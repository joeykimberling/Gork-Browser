//! Platform-independent Passwords dropdown state.
//!
//! Rows never carry raw passwords. Autofill is allowed only on HTTPS origins.

/// One visible account row in the Safari-style dropdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasswordDropdownRow {
    pub username: String,
    pub site_label: String,
    pub source: String,
    pub totp_code: String,
    pub totp_remaining: u64,
}

/// Keyboard-navigable dropdown state for saved passwords.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PasswordDropdownState {
    pub open: bool,
    pub https: bool,
    pub rows: Vec<PasswordDropdownRow>,
    pub selected: usize,
}

impl PasswordDropdownState {
    pub fn open_for_url(url: &str, rows: Vec<PasswordDropdownRow>) -> Self {
        let https = url_is_https(url);
        Self {
            open: true,
            https,
            rows: if https { rows } else { Vec::new() },
            selected: 0,
        }
    }

    pub fn dismiss(&mut self) {
        self.open = false;
        self.rows.clear();
        self.selected = 0;
        self.https = false;
    }

    pub fn move_down(&mut self) {
        if self.rows.is_empty() {
            return;
        }
        self.selected = (self.selected + 1) % self.rows.len();
    }

    pub fn move_up(&mut self) {
        if self.rows.is_empty() {
            return;
        }
        if self.selected == 0 {
            self.selected = self.rows.len() - 1;
        } else {
            self.selected -= 1;
        }
    }

    pub fn selected_row(&self) -> Option<&PasswordDropdownRow> {
        self.rows.get(self.selected)
    }

    pub fn empty_message(&self) -> &'static str {
        if !self.https {
            "Autofill requires HTTPS"
        } else {
            "No saved passwords for this site"
        }
    }

    pub fn can_autofill(&self) -> bool {
        self.open && self.https && self.selected_row().is_some()
    }
}

pub fn url_is_https(url: &str) -> bool {
    url.trim().to_ascii_lowercase().starts_with("https://")
}

/// After a live redirect, origin matching must use the committed tab URL.
pub fn redirect_origin_changed(previous_url: &str, committed_url: &str) -> bool {
    previous_url.trim() != committed_url.trim()
        && https_host_key(previous_url) != https_host_key(committed_url)
}

fn https_host_key(url: &str) -> Option<String> {
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://")?;
    let authority_end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
    let authority = rest.get(..authority_end)?;
    if authority.is_empty() {
        None
    } else {
        Some(authority.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> Vec<PasswordDropdownRow> {
        vec![
            PasswordDropdownRow {
                username: "ada".into(),
                site_label: "Example".into(),
                source: "Apple Passwords CSV".into(),
                totp_code: String::new(),
                totp_remaining: 0,
            },
            PasswordDropdownRow {
                username: "bob".into(),
                site_label: "Example".into(),
                source: "Apple Passwords CSV".into(),
                totp_code: String::new(),
                totp_remaining: 0,
            },
        ]
    }

    #[test]
    fn up_down_enter_selection_wraps() {
        let mut state = PasswordDropdownState::open_for_url("https://example.com", rows());
        assert_eq!(state.selected_row().unwrap().username, "ada");
        state.move_down();
        assert_eq!(state.selected_row().unwrap().username, "bob");
        state.move_down();
        assert_eq!(state.selected_row().unwrap().username, "ada");
        state.move_up();
        assert_eq!(state.selected_row().unwrap().username, "bob");
        assert!(state.can_autofill());
    }

    #[test]
    fn non_https_blocks_autofill_and_clears_rows() {
        let state = PasswordDropdownState::open_for_url("http://example.com", rows());
        assert!(!state.https);
        assert!(state.rows.is_empty());
        assert!(!state.can_autofill());
        assert_eq!(state.empty_message(), "Autofill requires HTTPS");
    }

    #[test]
    fn https_without_matches_shows_empty_state() {
        let state = PasswordDropdownState::open_for_url("https://example.com", Vec::new());
        assert!(state.https);
        assert_eq!(state.empty_message(), "No saved passwords for this site");
        assert!(!state.can_autofill());
    }
}
