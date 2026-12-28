//! Unified Library modal state. Live updates go through JS apply, never disk HTML.

use serde_json::json;

use crate::bookmarks::BookmarkStore;
use crate::downloads::DownloadStore;
use crate::history::HistoryStore;

pub const LIBRARY_CALLBACK_TAB_ID: u64 = u64::MAX - 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibraryTab {
    #[default]
    History,
    Bookmarks,
    Downloads,
    Passwords,
    Boosts,
    Shortcuts,
}

impl LibraryTab {
    pub fn parse(value: &str) -> Self {
        match value {
            "bookmarks" => Self::Bookmarks,
            "downloads" => Self::Downloads,
            "passwords" => Self::Passwords,
            "boosts" => Self::Boosts,
            "shortcuts" => Self::Shortcuts,
            _ => Self::History,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::History => "history",
            Self::Bookmarks => "bookmarks",
            Self::Downloads => "downloads",
            Self::Passwords => "passwords",
            Self::Boosts => "boosts",
            Self::Shortcuts => "shortcuts",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryState {
    pub open: bool,
    pub tab: LibraryTab,
    pub query: String,
    pub status: String,
}

impl LibraryState {
    pub fn open_tab(&mut self, tab: LibraryTab) {
        self.open = true;
        self.tab = tab;
        self.status.clear();
    }

    pub fn close(&mut self) {
        self.open = false;
        self.query.clear();
        self.status.clear();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryPasswordRow {
    pub index: usize,
    pub origin: String,
    pub username: String,
    pub totp: String,
    pub remaining_secs: u64,
}

pub fn library_apply_script(
    state: &LibraryState,
    history: &HistoryStore,
    bookmarks: &BookmarkStore,
    downloads: &DownloadStore,
    passwords: &[LibraryPasswordRow],
    extra: serde_json::Value,
    dark: bool,
) -> String {
    let history_rows: Vec<_> = history
        .search(&state.query, 200)
        .into_iter()
        .map(|entry| {
            json!({
                "url": entry.url,
                "title": entry.title,
                "visits": entry.visit_count,
            })
        })
        .collect();
    let bookmark_rows: Vec<_> = bookmarks
        .search(&state.query, 200)
        .into_iter()
        .map(|item| {
            json!({
                "id": item.id,
                "url": item.url,
                "title": item.title,
                "folder": item.folder.clone().unwrap_or_default(),
            })
        })
        .collect();
    let folders: Vec<_> = bookmarks
        .folders
        .iter()
        .map(|folder| {
            json!({
                "id": folder.id,
                "name": folder.name,
                "parentId": folder.parent_id,
            })
        })
        .collect();
    let download_rows: Vec<_> = downloads
        .entries
        .iter()
        .map(|item| {
            json!({
                "id": item.id,
                "url": item.url,
                "filename": item.filename,
                "path": item.path,
                "state": format!("{:?}", item.state),
                "risky": crate::downloads::is_risky_download(&item.filename),
            })
        })
        .collect();
    let password_rows: Vec<_> = passwords
        .iter()
        .map(|row| {
            json!({
                "index": row.index,
                "origin": row.origin,
                "username": row.username,
                "totp": row.totp,
                "remaining": row.remaining_secs,
            })
        })
        .collect();
    let payload = json!({
        "dark": dark,
        "tab": state.tab.as_str(),
        "query": state.query,
        "status": state.status,
        "history": history_rows,
        "bookmarks": bookmark_rows,
        "folders": folders,
        "downloads": download_rows,
        "passwords": password_rows,
        "extra": extra,
    });
    format!(
        "window.gorkLibraryApply && window.gorkLibraryApply({});",
        serde_json::to_string(&payload).unwrap_or_else(|_| "{}".into())
    )
}
