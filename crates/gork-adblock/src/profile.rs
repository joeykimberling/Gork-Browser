use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::lists::FILTER_LIST_MAX_BYTES;
use crate::matcher::normalize_host;
use crate::mode::ShieldMode;

pub const ADBLOCK_JSON: &str = "adblock.json";
pub const ADBLOCK_CACHE_DIR: &str = "adblock";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomList {
    pub url: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdblockProfile {
    #[serde(default)]
    pub global_mode: ShieldMode,
    #[serde(default)]
    pub site_overrides: BTreeMap<String, ShieldMode>,
    #[serde(default)]
    pub custom_lists: Vec<CustomList>,
    #[serde(default)]
    pub custom_rules: String,
}

impl Default for AdblockProfile {
    fn default() -> Self {
        Self {
            global_mode: ShieldMode::Standard,
            site_overrides: BTreeMap::new(),
            custom_lists: Vec::new(),
            custom_rules: String::new(),
        }
    }
}

impl AdblockProfile {
    pub fn path(user_data_dir: &Path) -> PathBuf {
        user_data_dir.join(ADBLOCK_JSON)
    }

    pub fn cache_dir(user_data_dir: &Path) -> PathBuf {
        user_data_dir.join(ADBLOCK_CACHE_DIR)
    }

    pub fn load(user_data_dir: &Path) -> Self {
        let Ok(text) = fs::read_to_string(Self::path(user_data_dir)) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    /// Persist atomically. Private Windows must skip this call.
    pub fn save(&self, user_data_dir: &Path) -> io::Result<()> {
        fs::create_dir_all(user_data_dir)?;
        let json = serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into());
        atomic_write(&Self::path(user_data_dir), json.as_bytes())
    }

    pub fn effective_mode(&self, host: Option<&str>) -> ShieldMode {
        if let Some(host) = host.and_then(normalize_host) {
            if let Some(mode) = self.site_overrides.get(&host) {
                return *mode;
            }
            let mut current = host.as_str();
            while let Some(index) = current.find('.') {
                current = &current[index + 1..];
                if let Some(mode) = self.site_overrides.get(current) {
                    return *mode;
                }
            }
        }
        self.global_mode
    }

    pub fn set_site_override(&mut self, host: &str, mode: Option<ShieldMode>) {
        let Some(host) = normalize_host(host) else {
            return;
        };
        match mode {
            Some(mode) if mode != self.global_mode => {
                self.site_overrides.insert(host, mode);
            }
            _ => {
                self.site_overrides.remove(&host);
            }
        }
    }
}

pub fn validate_list_url(url: &str) -> Result<(), &'static str> {
    let trimmed = url.trim();
    if !trimmed.to_ascii_lowercase().starts_with("https://") {
        return Err("filter list URLs must use https://");
    }
    if trimmed.len() > 2048 {
        return Err("filter list URL is too long");
    }
    if trimmed.contains(['\n', '\r', ' ', '\t']) {
        return Err("filter list URL contains whitespace");
    }
    Ok(())
}

pub fn validate_list_bytes(len: usize) -> Result<(), &'static str> {
    if len == 0 {
        return Err("filter list is empty");
    }
    if len > FILTER_LIST_MAX_BYTES {
        return Err("filter list exceeds the 8 MiB size cap");
    }
    Ok(())
}

pub fn atomic_write(path: &Path, contents: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, contents)?;
    match fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(err) => {
            let _ = fs::remove_file(path);
            fs::rename(&tmp, path).map_err(|_| err)
        }
    }
}

pub fn cached_list_path(user_data_dir: &Path, url: &str) -> PathBuf {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in url.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    AdblockProfile::cache_dir(user_data_dir).join(format!("list-{hash:016x}.txt"))
}

pub fn engine_cache_path(user_data_dir: &Path) -> PathBuf {
    AdblockProfile::cache_dir(user_data_dir).join("engine.bin")
}

pub fn engine_cache_fingerprint_path(user_data_dir: &Path) -> PathBuf {
    AdblockProfile::cache_dir(user_data_dir).join("engine.fp")
}

pub fn content_blocker_path(user_data_dir: &Path, mode: ShieldMode) -> PathBuf {
    AdblockProfile::cache_dir(user_data_dir)
        .join(format!("cb-{}.json", mode.as_str().to_ascii_lowercase()))
}
