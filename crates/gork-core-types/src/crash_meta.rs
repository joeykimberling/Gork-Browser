use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrashMetadata {
    pub timestamp: String,
    pub faulting_module: String,
    pub stack_summary: String,
}

impl Default for CrashMetadata {
    fn default() -> Self {
        Self {
            timestamp: utc_iso8601_now(),
            faulting_module: "gork-browser.exe".into(),
            stack_summary: String::new(),
        }
    }
}

pub fn crash_meta_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join("session.crash.json")
}

pub fn write_crash_metadata(user_data_dir: &Path, meta: &CrashMetadata) {
    let _ = fs::create_dir_all(user_data_dir);
    if let Ok(json) = serde_json::to_string_pretty(meta) {
        let _ = fs::write(crash_meta_path(user_data_dir), json);
    }
}

pub fn read_crash_metadata(user_data_dir: &Path) -> CrashMetadata {
    fs::read_to_string(crash_meta_path(user_data_dir))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn take_crash_metadata(user_data_dir: &Path) -> CrashMetadata {
    let meta = read_crash_metadata(user_data_dir);
    let _ = fs::remove_file(crash_meta_path(user_data_dir));
    meta
}

pub fn utc_iso8601_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    utc_iso8601_from_unix(secs)
}

pub fn utc_iso8601_from_unix(secs: u64) -> String {
    let days = secs / 86400;
    let tod = secs % 86400;
    let hour = tod / 3600;
    let min = (tod % 3600) / 60;
    let sec = tod % 60;
    let (year, month, day) = civil_from_days(days as i64);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{min:02}:{sec:02}Z")
}

fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year as i32, m as u32, d as u32)
}
