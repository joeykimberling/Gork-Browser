//! Local omnibox suggestions. Ranking never leaves the machine.

use crate::bookmarks::BookmarkStore;
use crate::history::HistoryStore;
use crate::omnibar::{resolve_omnibar, OmnibarResolution};
use crate::tabs::{BrowserSession, TabId};

pub const AUTOCOMPLETE_LIMIT: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutocompleteKind {
    OpenTab,
    Bookmark,
    History,
    Search,
    Navigate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutocompleteSuggestion {
    pub kind: AutocompleteKind,
    pub title: String,
    pub subtitle: String,
    pub url: String,
    pub tab_id: Option<TabId>,
    pub workspace_index: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AutocompleteState {
    pub query: String,
    pub items: Vec<AutocompleteSuggestion>,
    pub selected: usize,
    pub open: bool,
    pub explicit: bool,
}

impl AutocompleteState {
    pub fn refresh(
        &mut self,
        query: &str,
        session: &BrowserSession,
        history: &HistoryStore,
        bookmarks: &BookmarkStore,
    ) {
        self.query = query.to_string();
        self.items = suggest(query, session, history, bookmarks);
        self.open = !query.trim().is_empty() && !self.items.is_empty();
        self.selected = 0;
        self.explicit = false;
    }

    pub fn move_selection(&mut self, delta: isize) {
        if self.items.is_empty() {
            self.selected = 0;
            self.explicit = false;
            return;
        }
        let len = self.items.len() as isize;
        self.selected = (self.selected as isize + delta).rem_euclid(len) as usize;
        self.explicit = true;
    }

    pub fn selected_item(&self) -> Option<&AutocompleteSuggestion> {
        self.items.get(self.selected)
    }

    pub fn dismiss(&mut self) {
        self.open = false;
        self.items.clear();
        self.selected = 0;
        self.explicit = false;
    }
}

pub fn suggest(
    query: &str,
    session: &BrowserSession,
    history: &HistoryStore,
    bookmarks: &BookmarkStore,
) -> Vec<AutocompleteSuggestion> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let needle = trimmed.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut seen = Vec::new();

    for (ws_index, workspace) in session.workspaces.iter().enumerate() {
        let tabs = if ws_index == session.active_workspace {
            session.tabs.as_slice()
        } else {
            workspace.tabs.as_slice()
        };
        for tab in tabs {
            if matches_query(&tab.title, &tab.url, &needle) && remember(&mut seen, &tab.url) {
                out.push(AutocompleteSuggestion {
                    kind: AutocompleteKind::OpenTab,
                    title: format!("Switch to tab · {}", tab.title),
                    subtitle: tab.url.clone(),
                    url: tab.url.clone(),
                    tab_id: Some(tab.id),
                    workspace_index: Some(ws_index),
                });
            }
        }
    }

    for bookmark in bookmarks.search(trimmed, AUTOCOMPLETE_LIMIT) {
        if remember(&mut seen, &bookmark.url) {
            out.push(AutocompleteSuggestion {
                kind: AutocompleteKind::Bookmark,
                title: bookmark.title.clone(),
                subtitle: bookmark.url.clone(),
                url: bookmark.url.clone(),
                tab_id: None,
                workspace_index: None,
            });
        }
    }

    for entry in history.search(trimmed, AUTOCOMPLETE_LIMIT) {
        if remember(&mut seen, &entry.url) {
            out.push(AutocompleteSuggestion {
                kind: AutocompleteKind::History,
                title: entry.title.clone(),
                subtitle: entry.url.clone(),
                url: entry.url.clone(),
                tab_id: None,
                workspace_index: None,
            });
        }
    }

    match resolve_omnibar(trimmed) {
        OmnibarResolution::Url { url } => {
            if remember(&mut seen, &url) {
                out.push(AutocompleteSuggestion {
                    kind: AutocompleteKind::Navigate,
                    title: format!("Go to {url}"),
                    subtitle: url.clone(),
                    url,
                    tab_id: None,
                    workspace_index: None,
                });
            }
        }
        OmnibarResolution::Search { query, url } | OmnibarResolution::Bang { query, url, .. } => {
            out.push(AutocompleteSuggestion {
                kind: AutocompleteKind::Search,
                title: format!("Search Kagi for \"{query}\""),
                subtitle: url.clone(),
                url,
                tab_id: None,
                workspace_index: None,
            });
        }
        OmnibarResolution::Empty => {}
    }

    out.truncate(AUTOCOMPLETE_LIMIT);
    out
}

fn matches_query(title: &str, url: &str, needle: &str) -> bool {
    title.to_ascii_lowercase().contains(needle) || url.to_ascii_lowercase().contains(needle)
}

fn remember(seen: &mut Vec<String>, url: &str) -> bool {
    if seen.iter().any(|item| item == url) {
        false
    } else {
        seen.push(url.to_string());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bookmarks::BookmarkStore;
    use crate::history::HistoryStore;
    use crate::tabs::BrowserSession;

    #[test]
    fn move_selection_advances_and_marks_explicit() {
        let mut session = BrowserSession::default();
        session.open_tab("https://kagi.com");
        let history = HistoryStore::default();
        let bookmarks = BookmarkStore::default();
        let mut state = AutocompleteState::default();
        state.refresh("kagi", &session, &history, &bookmarks);
        assert!(state.items.len() >= 2);
        assert_eq!(state.selected, 0);
        assert!(!state.explicit);
        state.move_selection(1);
        assert_eq!(state.selected, 1);
        assert!(state.explicit);
        let next = (state.selected + 1) % state.items.len();
        state.move_selection(1);
        assert_eq!(state.selected, next);
        assert!(state.explicit);
    }
}
