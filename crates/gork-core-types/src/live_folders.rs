//! Sidebar Live Folders backed by RSS/Atom URLs. Refresh is click-only.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::atomic_fs::{atomic_write, read_to_string};
use crate::feeds::{parse_feed, FeedItem};
use crate::site_origin::url_is_http_or_https;

pub const LIVE_FOLDERS_FILE: &str = "live_folders.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveFolder {
    pub id: u64,
    pub name: String,
    pub feed_url: String,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default)]
    pub items: Vec<LiveFolderItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveFolderItem {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct LiveFolderStore {
    #[serde(default)]
    pub folders: Vec<LiveFolder>,
    #[serde(default = "default_next_id")]
    next_id: u64,
}

fn default_next_id() -> u64 {
    1
}

/// Live Folder feeds are fetched only over HTTPS.
pub fn feed_url_is_https(url: &str) -> bool {
    let trimmed = url.trim();
    trimmed.to_ascii_lowercase().starts_with("https://") && url_is_http_or_https(trimmed)
}

impl LiveFolderStore {
    pub fn add(&mut self, name: &str, feed_url: &str) -> Option<u64> {
        if !feed_url_is_https(feed_url) {
            return None;
        }
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        self.folders.push(LiveFolder {
            id,
            name: if name.trim().is_empty() {
                "Live Folder".into()
            } else {
                name.trim().to_string()
            },
            feed_url: feed_url.trim().to_string(),
            collapsed: false,
            items: Vec::new(),
        });
        Some(id)
    }

    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.folders.len();
        self.folders.retain(|folder| folder.id != id);
        self.folders.len() != before
    }

    pub fn toggle_collapsed(&mut self, id: u64) {
        if let Some(folder) = self.folders.iter_mut().find(|folder| folder.id == id) {
            folder.collapsed = !folder.collapsed;
        }
    }

    pub fn apply_feed_xml(&mut self, id: u64, xml: &str) -> Result<usize, String> {
        let parsed = parse_feed(xml).map_err(|err| format!("{err:?}"))?;
        let Some(folder) = self.folders.iter_mut().find(|folder| folder.id == id) else {
            return Err("missing live folder".into());
        };
        folder.items = parsed
            .items
            .into_iter()
            .map(|FeedItem { title, url }| LiveFolderItem { title, url })
            .collect();
        if folder.name == "Live Folder" && !parsed.title.trim().is_empty() {
            folder.name = parsed.title;
        }
        Ok(folder.items.len())
    }
}

pub fn live_folders_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join(LIVE_FOLDERS_FILE)
}

pub fn save_live_folders(user_data_dir: &Path, store: &LiveFolderStore) -> io::Result<()> {
    let json = serde_json::to_string_pretty(store).unwrap_or_else(|_| "{}".into());
    atomic_write(&live_folders_path(user_data_dir), &json)
}

pub fn load_live_folders(user_data_dir: &Path) -> LiveFolderStore {
    let Some(text) = read_to_string(&live_folders_path(user_data_dir)) else {
        return LiveFolderStore::default();
    };
    let mut store: LiveFolderStore = serde_json::from_str(&text).unwrap_or_default();
    store
        .folders
        .retain(|folder| feed_url_is_https(&folder.feed_url));
    for folder in &mut store.folders {
        folder.items.retain(|item| url_is_http_or_https(&item.url));
    }
    let max_id = store
        .folders
        .iter()
        .map(|folder| folder.id)
        .max()
        .unwrap_or(0);
    if store.next_id <= max_id {
        store.next_id = max_id + 1;
    }
    store
}
