//! Local bookmarks. Toggle is idempotent per URL.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::atomic_fs::{atomic_write, read_to_string};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: u64,
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub tag: Option<String>,
    pub created_unix: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct BookmarkStore {
    #[serde(default)]
    pub items: Vec<Bookmark>,
    #[serde(default = "default_next_id")]
    next_id: u64,
}

fn default_next_id() -> u64 {
    1
}

impl BookmarkStore {
    pub fn is_bookmarked(&self, url: &str) -> bool {
        self.items.iter().any(|item| item.url == url)
    }

    pub fn find(&self, url: &str) -> Option<&Bookmark> {
        self.items.iter().find(|item| item.url == url)
    }

    /// Returns true when the URL is bookmarked after the toggle.
    pub fn toggle(&mut self, url: &str, title: &str) -> bool {
        if url.trim().is_empty() || url == "about:blank" {
            return self.is_bookmarked(url);
        }
        if let Some(index) = self.items.iter().position(|item| item.url == url) {
            self.items.remove(index);
            return false;
        }
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        self.items.push(Bookmark {
            id,
            url: url.to_string(),
            title: if title.trim().is_empty() {
                url.to_string()
            } else {
                title.to_string()
            },
            folder: None,
            tag: None,
            created_unix: unix_now(),
        });
        true
    }

    pub fn search(&self, query: &str, limit: usize) -> Vec<&Bookmark> {
        let needle = query.trim().to_ascii_lowercase();
        self.items
            .iter()
            .filter(|item| {
                needle.is_empty()
                    || item.url.to_ascii_lowercase().contains(&needle)
                    || item.title.to_ascii_lowercase().contains(&needle)
            })
            .take(limit)
            .collect()
    }
}

pub fn bookmarks_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join("bookmarks.json")
}

pub fn save_bookmarks(user_data_dir: &Path, store: &BookmarkStore) -> io::Result<()> {
    let json = serde_json::to_string_pretty(store).unwrap_or_else(|_| "{}".into());
    atomic_write(&bookmarks_path(user_data_dir), &json)
}

pub fn load_bookmarks(user_data_dir: &Path) -> BookmarkStore {
    let Some(text) = read_to_string(&bookmarks_path(user_data_dir)) else {
        return BookmarkStore::default();
    };
    let mut store: BookmarkStore = serde_json::from_str(&text).unwrap_or_default();
    let max_id = store.items.iter().map(|item| item.id).max().unwrap_or(0);
    if store.next_id <= max_id {
        store.next_id = max_id + 1;
    }
    store
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
