//! Local HSTS store plus a compact bundled preload list. Never fetched.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use gork_core_types::atomic_fs::{atomic_write, read_to_string};

pub const HSTS_FILE: &str = "hsts.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HstsEntry {
    pub host: String,
    pub include_subdomains: bool,
    /// Unix seconds. `0` means preload / no expiry.
    pub expiry_unix: u64,
    #[serde(default)]
    pub preload: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HstsStore {
    #[serde(default)]
    pub entries: HashMap<String, HstsEntry>,
}

impl HstsStore {
    pub fn with_preload() -> Self {
        let mut store = Self::default();
        for entry in bundled_hsts_preload() {
            store.entries.insert(entry.host.clone(), entry);
        }
        store
    }

    pub fn requires_https(&self, host: &str, now_unix: u64) -> bool {
        let host = normalize_host(host);
        if host.is_empty() {
            return false;
        }
        if self.entry_active(&host, now_unix) {
            return true;
        }
        let mut rest = host.as_str();
        while let Some((_, parent)) = rest.split_once('.') {
            if let Some(entry) = self.entries.get(parent) {
                if entry.include_subdomains && entry_is_active(entry, now_unix) {
                    return true;
                }
            }
            rest = parent;
        }
        false
    }

    pub fn ingest_header(
        &mut self,
        host: &str,
        header_value: &str,
        now_unix: u64,
        private_window: bool,
    ) {
        if private_window {
            return;
        }
        let Some(parsed) = parse_sts_header(header_value) else {
            return;
        };
        let host = normalize_host(host);
        if host.is_empty() {
            return;
        }
        if parsed.max_age == 0 {
            if self.entries.get(&host).is_some_and(|entry| !entry.preload) {
                self.entries.remove(&host);
            }
            return;
        }
        self.entries.insert(
            host.clone(),
            HstsEntry {
                host,
                include_subdomains: parsed.include_subdomains,
                expiry_unix: now_unix.saturating_add(parsed.max_age),
                preload: false,
            },
        );
    }

    pub fn save(&self, dir: &Path, private_window: bool) -> io::Result<()> {
        if private_window {
            return Ok(());
        }
        let persisted = HstsStore {
            entries: self
                .entries
                .iter()
                .filter(|(_, entry)| !entry.preload)
                .map(|(key, entry)| (key.clone(), entry.clone()))
                .collect(),
        };
        let json = serde_json::to_string_pretty(&persisted).unwrap_or_else(|_| "{}".into());
        atomic_write(&hsts_path(dir), &json)
    }

    pub fn load(dir: &Path) -> Self {
        let mut store = Self::with_preload();
        let Some(text) = read_to_string(&hsts_path(dir)) else {
            return store;
        };
        let loaded: Self = serde_json::from_str(&text).unwrap_or_default();
        for (key, entry) in loaded.entries {
            if !entry.preload {
                store.entries.insert(key, entry);
            }
        }
        store
    }

    fn entry_active(&self, host: &str, now_unix: u64) -> bool {
        self.entries
            .get(host)
            .is_some_and(|entry| entry_is_active(entry, now_unix))
    }
}

pub fn hsts_path(dir: &Path) -> PathBuf {
    dir.join(HSTS_FILE)
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedSts {
    pub max_age: u64,
    pub include_subdomains: bool,
}

pub fn parse_sts_header(value: &str) -> Option<ParsedSts> {
    let mut max_age = None;
    let mut include_subdomains = false;
    for part in value.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (key, raw) = part.split_once('=').unwrap_or((part, ""));
        let key = key.trim().to_ascii_lowercase();
        let raw = raw.trim().trim_matches('"');
        match key.as_str() {
            "max-age" => {
                max_age = raw.parse().ok();
            }
            "includesubdomains" => include_subdomains = true,
            _ => {}
        }
    }
    Some(ParsedSts {
        max_age: max_age?,
        include_subdomains,
    })
}

/// Compact bundled preload of well-known HSTS hosts. Zero network fetch.
pub fn bundled_hsts_preload() -> Vec<HstsEntry> {
    const HOSTS: &[(&str, bool)] = &[
        ("google.com", true),
        ("youtube.com", true),
        ("github.com", true),
        ("gitlab.com", true),
        ("microsoft.com", true),
        ("live.com", true),
        ("office.com", true),
        ("apple.com", true),
        ("icloud.com", true),
        ("wikipedia.org", true),
        ("mozilla.org", true),
        ("cloudflare.com", true),
        ("paypal.com", true),
        ("irs.gov", true),
        ("nih.gov", true),
        ("cdc.gov", true),
        ("nasa.gov", true),
        ("login.gov", true),
    ];
    HOSTS
        .iter()
        .map(|(host, include_subdomains)| HstsEntry {
            host: (*host).to_string(),
            include_subdomains: *include_subdomains,
            expiry_unix: 0,
            preload: true,
        })
        .collect()
}

fn entry_is_active(entry: &HstsEntry, now_unix: u64) -> bool {
    entry.preload || entry.expiry_unix == 0 || entry.expiry_unix > now_unix
}

fn normalize_host(host: &str) -> String {
    host.trim()
        .trim_end_matches('.')
        .trim_matches(|c| c == '[' || c == ']')
        .to_ascii_lowercase()
}
