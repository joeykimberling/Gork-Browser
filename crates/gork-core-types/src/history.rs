//! Local browsing history. Never leaves the user profile directory.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::atomic_fs::{atomic_write, read_to_string};

pub const HISTORY_CAP: usize = 5_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub url: String,
    pub title: String,
    pub visit_count: u32,
    pub last_visited_unix: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct HistoryStore {
    #[serde(default)]
    pub entries: Vec<HistoryEntry>,
}

impl HistoryStore {
    pub fn record(&mut self, url: &str, title: &str) {
        if !should_record_history(url) {
            return;
        }
        let now = unix_now();
        if let Some(existing) = self.entries.iter_mut().find(|e| e.url == url) {
            existing.visit_count = existing.visit_count.saturating_add(1);
            existing.last_visited_unix = now;
            if !title.trim().is_empty() {
                existing.title = title.to_string();
            }
        } else {
            self.entries.push(HistoryEntry {
                url: url.to_string(),
                title: if title.trim().is_empty() {
                    url.to_string()
                } else {
                    title.to_string()
                },
                visit_count: 1,
                last_visited_unix: now,
            });
        }
        self.entries
            .sort_by_key(|entry| std::cmp::Reverse(entry.last_visited_unix));
        if self.entries.len() > HISTORY_CAP {
            self.entries.truncate(HISTORY_CAP);
        }
    }

    pub fn search(&self, query: &str, limit: usize) -> Vec<&HistoryEntry> {
        let needle = query.trim().to_ascii_lowercase();
        let now = unix_now();
        let mut scored: Vec<(i64, &HistoryEntry)> = self
            .entries
            .iter()
            .filter(|entry| {
                needle.is_empty()
                    || entry.url.to_ascii_lowercase().contains(&needle)
                    || entry.title.to_ascii_lowercase().contains(&needle)
            })
            .map(|entry| (frecency(entry, now), entry))
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.url.cmp(&b.1.url)));
        scored.into_iter().take(limit).map(|(_, e)| e).collect()
    }

    pub fn delete_url(&mut self, url: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| entry.url != url);
        self.entries.len() != before
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

pub fn should_record_history(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed == "about:blank" {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    !(lower.starts_with("gork://")
        || lower.starts_with("gork-ui://")
        || lower.starts_with("data:")
        || lower.starts_with("about:"))
}

pub fn history_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join("history.json")
}

pub fn save_history(user_data_dir: &Path, store: &HistoryStore) -> io::Result<()> {
    let json = serde_json::to_string_pretty(store).unwrap_or_else(|_| "{}".into());
    atomic_write(&history_path(user_data_dir), &json)
}

pub fn load_history(user_data_dir: &Path) -> HistoryStore {
    let Some(text) = read_to_string(&history_path(user_data_dir)) else {
        return HistoryStore::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn frecency(entry: &HistoryEntry, now: u64) -> i64 {
    let age = now.saturating_sub(entry.last_visited_unix);
    let recency = if age < 3_600 {
        100
    } else if age < 86_400 {
        70
    } else if age < 604_800 {
        40
    } else if age < 2_592_000 {
        15
    } else {
        4
    };
    i64::from(entry.visit_count) * 12 + recency
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
