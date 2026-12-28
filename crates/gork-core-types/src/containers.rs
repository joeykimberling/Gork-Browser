//! Named persistent containers and Private Window isolation policy.
//!
//! Container IDs are sanitized before they ever become filesystem path
//! segments. Private Windows never persist browsing data.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::atomic_fs::{atomic_write, read_to_string};

pub const CONTAINERS_FILE: &str = "containers.json";
pub const DEFAULT_CONTAINER_ID: &str = "personal";
pub const PRIVATE_CONTAINER_ID: &str = "private";
pub const CONTAINER_ID_MAX_LEN: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContainerDef {
    pub id: String,
    pub name: String,
    /// Accent color as `#RRGGBB`.
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContainerStore {
    #[serde(default)]
    pub containers: Vec<ContainerDef>,
}

impl Default for ContainerStore {
    fn default() -> Self {
        Self {
            containers: default_containers(),
        }
    }
}

impl ContainerStore {
    pub fn get(&self, id: &str) -> Option<&ContainerDef> {
        let sanitized = sanitize_container_id(id)?;
        self.containers.iter().find(|item| item.id == sanitized)
    }

    pub fn color_for(&self, id: &str) -> (u8, u8, u8) {
        self.get(id)
            .and_then(|item| parse_hex_color(&item.color))
            .unwrap_or((0x3D, 0xDC, 0x97))
    }

    pub fn display_name(&self, id: &str) -> String {
        self.get(id)
            .map(|item| item.name.clone())
            .unwrap_or_else(|| "Personal".into())
    }
}

pub fn default_containers() -> Vec<ContainerDef> {
    vec![
        ContainerDef {
            id: "personal".into(),
            name: "Personal".into(),
            color: "#3DDC97".into(),
        },
        ContainerDef {
            id: "work".into(),
            name: "Work".into(),
            color: "#4C8DFF".into(),
        },
        ContainerDef {
            id: "shopping".into(),
            name: "Shopping".into(),
            color: "#F5A524".into(),
        },
    ]
}

/// Accept only `[a-z0-9_-]{1,32}`. Rejects path traversal, separators, and dots.
pub fn sanitize_container_id(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > CONTAINER_ID_MAX_LEN {
        return None;
    }
    if trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains(':')
        || trimmed.contains('\0')
    {
        return None;
    }
    let lowered = trimmed.to_ascii_lowercase();
    if !lowered
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
    {
        return None;
    }
    if lowered == PRIVATE_CONTAINER_ID {
        return None;
    }
    Some(lowered)
}

pub fn container_storage_dir(user_data_dir: &Path, container_id: &str) -> Option<PathBuf> {
    let id = sanitize_container_id(container_id)?;
    Some(user_data_dir.join("containers").join(id))
}

pub fn containers_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join(CONTAINERS_FILE)
}

pub fn load_containers(user_data_dir: &Path) -> ContainerStore {
    let Some(text) = read_to_string(&containers_path(user_data_dir)) else {
        return ContainerStore::default();
    };
    let mut store: ContainerStore = serde_json::from_str(&text).unwrap_or_default();
    store
        .containers
        .retain(|item| sanitize_container_id(&item.id).is_some());
    for item in &mut store.containers {
        if let Some(id) = sanitize_container_id(&item.id) {
            item.id = id;
        }
        if parse_hex_color(&item.color).is_none() {
            item.color = "#3DDC97".into();
        }
        if item.name.trim().is_empty() {
            item.name = item.id.clone();
        }
    }
    if store.containers.is_empty() {
        store.containers = default_containers();
    }
    store
}

pub fn save_containers(user_data_dir: &Path, store: &ContainerStore) -> io::Result<()> {
    let mut clean = store.clone();
    clean
        .containers
        .retain(|item| sanitize_container_id(&item.id).is_some());
    if clean.containers.is_empty() {
        clean.containers = default_containers();
    }
    let json = serde_json::to_string_pretty(&clean).unwrap_or_else(|_| "{}".into());
    atomic_write(&containers_path(user_data_dir), &json)
}

pub fn parse_hex_color(value: &str) -> Option<(u8, u8, u8)> {
    let hex = value.trim().strip_prefix('#')?;
    if hex.len() != 6 || !hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some((r, g, b))
}

/// Persistence gates for a browser window. Private Windows fail closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PersistencePolicy {
    pub private_window: bool,
}

impl PersistencePolicy {
    pub fn normal() -> Self {
        Self {
            private_window: false,
        }
    }

    pub fn private() -> Self {
        Self {
            private_window: true,
        }
    }

    pub fn may_write_history(self) -> bool {
        !self.private_window
    }

    pub fn may_write_session(self) -> bool {
        !self.private_window
    }

    pub fn may_write_downloads(self) -> bool {
        !self.private_window
    }

    pub fn may_write_autocomplete(self) -> bool {
        !self.private_window
    }

    pub fn may_prompt_save_login(self) -> bool {
        !self.private_window
    }

    pub fn may_write_containers(self) -> bool {
        !self.private_window
    }

    pub fn may_restore_session(self) -> bool {
        !self.private_window
    }

    pub fn may_write_bookmarks(self) -> bool {
        !self.private_window
    }

    pub fn may_write_boosts(self) -> bool {
        !self.private_window
    }

    pub fn may_write_shortcuts(self) -> bool {
        !self.private_window
    }

    pub fn may_write_live_folders(self) -> bool {
        !self.private_window
    }

    pub fn may_write_hsts(self) -> bool {
        !self.private_window
    }

    pub fn may_write_permissions(self) -> bool {
        !self.private_window
    }

    pub fn may_write_settings(self) -> bool {
        !self.private_window
    }

    pub fn may_write_adblock(self) -> bool {
        !self.private_window
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("gork-containers-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn default_containers_round_trip() {
        let dir = temp_dir();
        let store = ContainerStore::default();
        save_containers(&dir, &store).unwrap();
        let loaded = load_containers(&dir);
        assert_eq!(loaded.containers.len(), 3);
        assert_eq!(loaded.containers[0].id, "personal");
        assert_eq!(loaded.containers[1].name, "Work");
        assert_eq!(loaded.containers[2].color, "#F5A524");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sanitize_rejects_path_traversal() {
        assert_eq!(sanitize_container_id("Work"), Some("work".into()));
        assert!(sanitize_container_id("../etc").is_none());
        assert!(sanitize_container_id("..\\windows").is_none());
        assert!(sanitize_container_id("foo/bar").is_none());
        assert!(sanitize_container_id("foo\\bar").is_none());
        assert!(sanitize_container_id("a.b").is_none());
        assert!(sanitize_container_id("").is_none());
        assert!(sanitize_container_id("private").is_none());
        assert!(container_storage_dir(Path::new("/tmp/profile"), "../x").is_none());
        let dir = container_storage_dir(Path::new("/tmp/profile"), "work").unwrap();
        assert!(dir.ends_with("containers/work"));
    }

    #[test]
    fn private_policy_blocks_every_persist_path() {
        let policy = PersistencePolicy::private();
        assert!(!policy.may_write_history());
        assert!(!policy.may_write_session());
        assert!(!policy.may_write_downloads());
        assert!(!policy.may_write_autocomplete());
        assert!(!policy.may_prompt_save_login());
        assert!(!policy.may_restore_session());
        let normal = PersistencePolicy::normal();
        assert!(normal.may_write_history());
        assert!(normal.may_prompt_save_login());
    }
}
