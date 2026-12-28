//! Per-origin site permissions. Private Windows keep decisions in memory only.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use gork_core_types::atomic_fs::{atomic_write, read_to_string};
use gork_core_types::normalized_site_origin;

pub const PERMISSIONS_FILE: &str = "permissions.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionKind {
    Camera,
    Microphone,
    Geolocation,
    Notifications,
}

impl PermissionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Camera => "camera",
            Self::Microphone => "microphone",
            Self::Geolocation => "geolocation",
            Self::Notifications => "notifications",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "camera" => Some(Self::Camera),
            "microphone" => Some(Self::Microphone),
            "geolocation" => Some(Self::Geolocation),
            "notification" | "notifications" => Some(Self::Notifications),
            "user-media" | "usermedia" => Some(Self::Camera),
            _ => None,
        }
    }
}

/// Encode a permission prompt as `kind\norigin\nrequest_id`.
pub fn encode_permission_event(kind: &str, origin: &str, request_id: u64) -> String {
    format!("{kind}\n{origin}\n{request_id}")
}

pub fn parse_permission_event(payload: &str) -> Option<(PermissionKind, String, u64)> {
    let mut lines = payload.splitn(3, '\n');
    let kind = PermissionKind::parse(lines.next()?)?;
    let origin = lines.next()?.to_string();
    let request_id = lines.next()?.trim().parse().ok()?;
    if origin.is_empty() {
        return None;
    }
    Some((kind, origin, request_id))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionDecision {
    Allow,
    Deny,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PermissionStore {
    #[serde(default)]
    pub origins: HashMap<String, HashMap<String, PermissionDecision>>,
}

impl PermissionStore {
    pub fn decision(&self, origin: &str, kind: PermissionKind) -> Option<PermissionDecision> {
        let key = normalized_site_origin(origin)?;
        self.origins
            .get(&key)
            .and_then(|map| map.get(kind.as_str()).copied())
    }

    pub fn remember(&mut self, origin: &str, kind: PermissionKind, decision: PermissionDecision) {
        let Some(key) = normalized_site_origin(origin) else {
            return;
        };
        self.origins
            .entry(key)
            .or_default()
            .insert(kind.as_str().to_string(), decision);
    }

    pub fn clear_origin(&mut self, origin: &str) {
        if let Some(key) = normalized_site_origin(origin) {
            self.origins.remove(&key);
        }
    }

    pub fn save(&self, dir: &Path, private_window: bool) -> io::Result<()> {
        if private_window {
            return Ok(());
        }
        let json = serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into());
        atomic_write(&permissions_path(dir), &json)
    }

    pub fn load(dir: &Path, private_window: bool) -> Self {
        if private_window {
            return Self::default();
        }
        let Some(text) = read_to_string(&permissions_path(dir)) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }
}

pub fn permissions_path(dir: &Path) -> PathBuf {
    dir.join(PERMISSIONS_FILE)
}
