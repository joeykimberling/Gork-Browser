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
    pub folder_id: Option<u64>,
    #[serde(default)]
    pub tag: Option<String>,
    pub created_unix: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookmarkFolder {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub parent_id: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct BookmarkStore {
    #[serde(default)]
    pub items: Vec<Bookmark>,
    #[serde(default)]
    pub folders: Vec<BookmarkFolder>,
    #[serde(default = "default_next_id")]
    next_id: u64,
    #[serde(default = "default_next_id")]
    next_folder_id: u64,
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

    pub fn find_id(&self, id: u64) -> Option<&Bookmark> {
        self.items.iter().find(|item| item.id == id)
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
        self.add_bookmark(url, title, None)
    }

    pub fn add_bookmark(&mut self, url: &str, title: &str, folder: Option<&str>) -> bool {
        if url.trim().is_empty() || url == "about:blank" {
            return false;
        }
        if self.is_bookmarked(url) {
            return false;
        }
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        let folder_name = folder.map(str::trim).filter(|name| !name.is_empty());
        let folder_id = folder_name.and_then(|name| {
            self.folder_by_path(name)
                .map(|item| item.id)
                .or_else(|| self.add_folder_path(name))
        });
        self.items.push(Bookmark {
            id,
            url: url.to_string(),
            title: if title.trim().is_empty() {
                url.to_string()
            } else {
                title.to_string()
            },
            folder: folder_name.map(ToOwned::to_owned),
            folder_id,
            tag: None,
            created_unix: unix_now(),
        });
        true
    }

    pub fn edit_bookmark(&mut self, id: u64, title: &str, url: &str, folder: Option<&str>) -> bool {
        let folder_name = folder.map(str::trim).filter(|name| !name.is_empty());
        let folder_id = folder_name.and_then(|name| {
            self.folder_by_path(name)
                .map(|item| item.id)
                .or_else(|| self.add_folder_path(name))
        });
        let Some(item) = self.items.iter_mut().find(|item| item.id == id) else {
            return false;
        };
        if !url.trim().is_empty() {
            item.url = url.trim().to_string();
        }
        if !title.trim().is_empty() {
            item.title = title.trim().to_string();
        }
        item.folder = folder_name.map(ToOwned::to_owned);
        item.folder_id = folder_id;
        true
    }

    pub fn delete_bookmark(&mut self, id: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|item| item.id != id);
        self.items.len() != before
    }

    pub fn add_folder(&mut self, name: &str, parent_id: Option<u64>) -> Option<u64> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return None;
        }
        let id = self.next_folder_id.max(1);
        self.next_folder_id = id + 1;
        self.folders.push(BookmarkFolder {
            id,
            name: trimmed.to_string(),
            parent_id,
        });
        Some(id)
    }

    pub fn add_folder_path(&mut self, path: &str) -> Option<u64> {
        let mut parent = None;
        let mut current_path = String::new();
        for part in path.split('/').filter(|part| !part.trim().is_empty()) {
            if !current_path.is_empty() {
                current_path.push('/');
            }
            current_path.push_str(part);
            if let Some(existing) = self.folder_by_path(&current_path) {
                parent = Some(existing.id);
                continue;
            }
            parent = self.add_folder(part, parent);
        }
        parent
    }

    pub fn folder_by_path(&self, path: &str) -> Option<&BookmarkFolder> {
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        if parts.is_empty() {
            return None;
        }
        let mut parent = None;
        let mut found = None;
        for part in parts {
            found = self
                .folders
                .iter()
                .find(|folder| folder.name == part && folder.parent_id == parent);
            parent = found.map(|folder| folder.id);
            found?;
        }
        found
    }

    pub fn rename_folder(&mut self, id: u64, name: &str) -> bool {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return false;
        }
        let Some(folder) = self.folders.iter_mut().find(|folder| folder.id == id) else {
            return false;
        };
        folder.name = trimmed.to_string();
        true
    }

    pub fn delete_folder(&mut self, id: u64) -> bool {
        let before = self.folders.len();
        self.folders
            .retain(|folder| folder.id != id && folder.parent_id != Some(id));
        for item in &mut self.items {
            if item.folder_id == Some(id) {
                item.folder_id = None;
                item.folder = None;
            }
        }
        self.folders.len() != before
    }

    pub fn search(&self, query: &str, limit: usize) -> Vec<&Bookmark> {
        let needle = query.trim().to_ascii_lowercase();
        self.items
            .iter()
            .filter(|item| {
                needle.is_empty()
                    || item.url.to_ascii_lowercase().contains(&needle)
                    || item.title.to_ascii_lowercase().contains(&needle)
                    || item
                        .folder
                        .as_deref()
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .contains(&needle)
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
    let max_folder = store.folders.iter().map(|item| item.id).max().unwrap_or(0);
    if store.next_folder_id <= max_folder {
        store.next_folder_id = max_folder + 1;
    }
    store
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
