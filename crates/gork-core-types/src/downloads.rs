//! Local download history. Files stay on disk; nothing is uploaded.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::atomic_fs::{atomic_write, read_to_string};

pub const DOWNLOADS_CAP: usize = 500;
pub const DOWNLOADS_FILE: &str = "downloads.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DownloadState {
    #[default]
    InProgress,
    Completed,
    Failed,
    Canceled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadRecord {
    pub id: u64,
    pub url: String,
    pub filename: String,
    pub path: String,
    pub received_bytes: u64,
    pub total_bytes: Option<u64>,
    pub state: DownloadState,
    pub error: Option<String>,
}

impl DownloadRecord {
    pub fn start(
        id: u64,
        url: impl Into<String>,
        filename: impl Into<String>,
        path: impl AsRef<Path>,
    ) -> Self {
        Self {
            id,
            url: url.into(),
            filename: filename.into(),
            path: path.as_ref().to_string_lossy().into_owned(),
            received_bytes: 0,
            total_bytes: None,
            state: DownloadState::InProgress,
            error: None,
        }
    }

    pub fn receive(&mut self, received_bytes: u64, total_bytes: Option<u64>) {
        if self.state != DownloadState::InProgress {
            return;
        }
        self.received_bytes = received_bytes;
        if total_bytes.is_some() {
            self.total_bytes = total_bytes;
        }
    }

    pub fn finish(&mut self) {
        if self.state == DownloadState::InProgress {
            self.state = DownloadState::Completed;
            if let Some(total) = self.total_bytes {
                self.received_bytes = self.received_bytes.max(total);
            }
        }
    }

    pub fn fail(&mut self, error: impl Into<String>) {
        if self.state == DownloadState::InProgress {
            self.state = DownloadState::Failed;
            self.error = Some(error.into());
        }
    }

    pub fn cancel(&mut self) {
        if self.state == DownloadState::InProgress {
            self.state = DownloadState::Canceled;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct DownloadStore {
    #[serde(default)]
    pub entries: Vec<DownloadRecord>,
}

impl DownloadStore {
    pub fn upsert(&mut self, record: DownloadRecord) {
        if let Some(existing) = self.entries.iter_mut().find(|item| item.id == record.id) {
            *existing = record;
        } else {
            self.entries.insert(0, record);
        }
        self.cap();
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut DownloadRecord> {
        self.entries.iter_mut().find(|item| item.id == id)
    }

    pub fn remove(&mut self, id: u64) {
        self.entries.retain(|item| item.id != id);
    }

    pub fn clear_completed(&mut self) {
        self.entries
            .retain(|item| item.state == DownloadState::InProgress);
    }

    pub fn clear_all(&mut self) {
        self.entries.clear();
    }

    fn cap(&mut self) {
        if self.entries.len() > DOWNLOADS_CAP {
            self.entries.truncate(DOWNLOADS_CAP);
        }
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        let json = serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into());
        atomic_write(&dir.join(DOWNLOADS_FILE), &json)
    }

    pub fn load(dir: &Path) -> Self {
        let Some(text) = read_to_string(&dir.join(DOWNLOADS_FILE)) else {
            return Self::default();
        };
        let mut store: Self = serde_json::from_str(&text).unwrap_or_default();
        store.fail_stale_in_progress();
        store
    }

    fn fail_stale_in_progress(&mut self) {
        for entry in &mut self.entries {
            if entry.state == DownloadState::InProgress {
                entry.fail("interrupted");
            }
        }
    }

    pub fn next_id(&self) -> u64 {
        self.entries
            .iter()
            .map(|entry| entry.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1)
    }
}

pub const DOWNLOAD_ROW_HEIGHT_PX: i32 = 32;
pub const DOWNLOAD_LIST_TOP_PX: i32 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadRowAction {
    Cancel,
    Open,
    Reveal,
    Remove,
}

pub fn download_row_at(y_px: i32, row_count: usize) -> Option<usize> {
    if y_px < DOWNLOAD_LIST_TOP_PX || row_count == 0 {
        return None;
    }
    let index = ((y_px - DOWNLOAD_LIST_TOP_PX) / DOWNLOAD_ROW_HEIGHT_PX) as usize;
    (index < row_count).then_some(index)
}

pub fn download_row_action(x_px: i32, width_px: i32, state: DownloadState) -> DownloadRowAction {
    let reveal_left = width_px - 168;
    let action_left = width_px - 96;
    if x_px >= action_left {
        return match state {
            DownloadState::InProgress => DownloadRowAction::Cancel,
            DownloadState::Completed => DownloadRowAction::Open,
            DownloadState::Failed | DownloadState::Canceled => DownloadRowAction::Remove,
        };
    }
    if x_px >= reveal_left && state == DownloadState::Completed {
        return DownloadRowAction::Reveal;
    }
    match state {
        DownloadState::InProgress => DownloadRowAction::Cancel,
        DownloadState::Completed => DownloadRowAction::Open,
        DownloadState::Failed | DownloadState::Canceled => DownloadRowAction::Remove,
    }
}

pub fn is_risky_download(filename: &str) -> bool {
    const RISKY: &[&str] = &[
        "exe", "msi", "bat", "cmd", "ps1", "vbs", "js", "scr", "hta", "lnk", "iso", "reg", "dll",
    ];
    let trimmed = filename.trim_end_matches(['.', ' ']);
    let Some((_, ext)) = trimmed.rsplit_once('.') else {
        return false;
    };
    let ext = ext.trim_end_matches(['.', ' ']).to_ascii_lowercase();
    RISKY.iter().any(|item| *item == ext)
}

pub fn sanitize_download_filename(name: &str) -> String {
    let trimmed = name.trim().trim_matches('.');
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return "download".into();
    }
    let mut out = String::new();
    for ch in trimmed.chars() {
        match ch {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => out.push('_'),
            c if c.is_control() => out.push('_'),
            c => out.push(c),
        }
    }
    let cleaned = out.trim().trim_matches('.').to_string();
    if cleaned.is_empty() || is_windows_reserved_filename(&cleaned) {
        "download".into()
    } else {
        cleaned
    }
}

fn is_windows_reserved_filename(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or(name)
        .trim()
        .to_ascii_uppercase();
    matches!(
        stem.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

pub fn bind_runtime_download_id(
    store: &DownloadStore,
    runtime_to_store: &mut HashMap<u64, u64>,
    runtime_id: u64,
) -> u64 {
    if let Some(existing) = runtime_to_store.get(&runtime_id).copied() {
        return existing;
    }
    let mapped_max = runtime_to_store.values().copied().max().unwrap_or(0);
    let id = store.next_id().max(mapped_max.saturating_add(1));
    runtime_to_store.insert(runtime_id, id);
    id
}

pub fn runtime_id_for_store(runtime_to_store: &HashMap<u64, u64>, store_id: u64) -> Option<u64> {
    runtime_to_store
        .iter()
        .find_map(|(runtime, store)| (*store == store_id).then_some(*runtime))
}

pub fn unique_download_path(dir: &Path, filename: &str) -> PathBuf {
    let safe = sanitize_download_filename(filename);
    let candidate = dir.join(&safe);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(&safe);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("download");
    let ext = path.extension().and_then(|s| s.to_str());
    for n in 1..10_000 {
        let name = match ext {
            Some(ext) => format!("{stem} ({n}).{ext}"),
            None => format!("{stem} ({n})"),
        };
        let next = dir.join(name);
        if !next.exists() {
            return next;
        }
    }
    dir.join(format!("{safe}.download"))
}
