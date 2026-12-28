//! Save-new-login decision logic. Persistence of `never_save_origins` is local.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::atomic_fs::{atomic_write, read_to_string};
use crate::containers::PersistencePolicy;

pub const NEVER_SAVE_FILE: &str = "never_save_origins.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct NeverSaveStore {
    #[serde(default)]
    pub origins: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedLogin {
    pub origin: String,
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginSubmission {
    pub origin: String,
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveLoginDecision {
    SkipPrivate,
    SkipNeverSave,
    SkipDuplicate,
    PromptSave,
    PromptUpdate,
}

pub fn decide_save_login(
    policy: PersistencePolicy,
    submission: &LoginSubmission,
    saved: &[SavedLogin],
    never_save: &NeverSaveStore,
) -> SaveLoginDecision {
    if !policy.may_prompt_save_login() {
        return SaveLoginDecision::SkipPrivate;
    }
    if submission.username.trim().is_empty() || submission.password.is_empty() {
        return SaveLoginDecision::SkipDuplicate;
    }
    let origin = normalize_origin(&submission.origin);
    if origin.is_empty() {
        return SaveLoginDecision::SkipDuplicate;
    }
    if never_save
        .origins
        .iter()
        .any(|item| normalize_origin(item) == origin)
    {
        return SaveLoginDecision::SkipNeverSave;
    }
    if saved.iter().any(|entry| {
        normalize_origin(&entry.origin) == origin
            && entry.username == submission.username
            && entry.password == submission.password
    }) {
        return SaveLoginDecision::SkipDuplicate;
    }
    if saved.iter().any(|entry| {
        normalize_origin(&entry.origin) == origin && entry.username == submission.username
    }) {
        return SaveLoginDecision::PromptUpdate;
    }
    SaveLoginDecision::PromptSave
}

pub fn never_save_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join(NEVER_SAVE_FILE)
}

pub fn load_never_save(user_data_dir: &Path) -> NeverSaveStore {
    let Some(text) = read_to_string(&never_save_path(user_data_dir)) else {
        return NeverSaveStore::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save_never_save(user_data_dir: &Path, store: &NeverSaveStore) -> io::Result<()> {
    let json = serde_json::to_string_pretty(store).unwrap_or_else(|_| "{}".into());
    atomic_write(&never_save_path(user_data_dir), &json)
}

pub fn add_never_save_origin(store: &mut NeverSaveStore, origin: &str) {
    let normalized = normalize_origin(origin);
    if normalized.is_empty() {
        return;
    }
    if !store
        .origins
        .iter()
        .any(|item| normalize_origin(item) == normalized)
    {
        store.origins.push(normalized);
    }
}

pub fn normalize_origin(origin: &str) -> String {
    origin.trim().trim_end_matches('/').to_ascii_lowercase()
}

pub fn parse_login_message(payload: &str) -> Option<LoginSubmission> {
    let value: serde_json::Value = serde_json::from_str(payload).ok()?;
    let origin = value.get("origin")?.as_str()?.to_string();
    let username = value.get("username")?.as_str()?.to_string();
    let password = value.get("password")?.as_str()?.to_string();
    if username.trim().is_empty() || password.is_empty() {
        return None;
    }
    Some(LoginSubmission {
        origin,
        username,
        password,
    })
}

/// Bind a login message to the origin WebKit reported for the sending frame.
/// Page-world `origin` is never trusted on its own: a missing, non-HTTPS, or
/// mismatched native origin rejects the submission before any vault lookup.
pub fn bind_native_login_origin(payload: &str, native_origin: &str) -> Option<LoginSubmission> {
    let native = normalize_https_login_origin(native_origin)?;
    let mut submission = parse_login_message(payload)?;
    let claimed = normalize_origin(&submission.origin);
    if claimed.is_empty() || claimed != native {
        return None;
    }
    submission.origin = native;
    Some(submission)
}

pub fn normalize_https_login_origin(origin: &str) -> Option<String> {
    let normalized = normalize_origin(origin);
    let rest = normalized.strip_prefix("https://")?;
    if rest.is_empty() || rest.contains('/') || rest.contains(' ') {
        return None;
    }
    Some(normalized)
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
        let dir = std::env::temp_dir().join(format!("gork-never-save-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn submission() -> LoginSubmission {
        LoginSubmission {
            origin: "https://example.com".into(),
            username: "ada".into(),
            password: "pw".into(),
        }
    }

    #[test]
    fn duplicate_and_update_detection() {
        let saved = vec![SavedLogin {
            origin: "https://example.com".into(),
            username: "ada".into(),
            password: "pw".into(),
        }];
        assert_eq!(
            decide_save_login(
                PersistencePolicy::normal(),
                &submission(),
                &saved,
                &NeverSaveStore::default()
            ),
            SaveLoginDecision::SkipDuplicate
        );
        let mut updated = submission();
        updated.password = "pw2".into();
        assert_eq!(
            decide_save_login(
                PersistencePolicy::normal(),
                &updated,
                &saved,
                &NeverSaveStore::default()
            ),
            SaveLoginDecision::PromptUpdate
        );
        let mut fresh = submission();
        fresh.username = "bob".into();
        assert_eq!(
            decide_save_login(
                PersistencePolicy::normal(),
                &fresh,
                &saved,
                &NeverSaveStore::default()
            ),
            SaveLoginDecision::PromptSave
        );
    }

    #[test]
    fn native_origin_rejects_cross_origin_and_non_https() {
        let payload = r#"{"origin":"https://evil.example","username":"ada","password":"secret"}"#;
        assert!(bind_native_login_origin(payload, "https://bank.example").is_none());
        assert!(bind_native_login_origin(
            r#"{"origin":"http://bank.example","username":"ada","password":"secret"}"#,
            "http://bank.example"
        )
        .is_none());
        let accepted = bind_native_login_origin(
            r#"{"origin":"https://Bank.Example","username":"ada","password":"secret"}"#,
            "https://bank.example",
        )
        .unwrap();
        assert_eq!(accepted.origin, "https://bank.example");
    }

    #[test]
    fn never_save_and_private_window_suppress_prompt() {
        let mut never = NeverSaveStore::default();
        add_never_save_origin(&mut never, "https://example.com/");
        assert_eq!(
            decide_save_login(PersistencePolicy::normal(), &submission(), &[], &never),
            SaveLoginDecision::SkipNeverSave
        );
        assert_eq!(
            decide_save_login(
                PersistencePolicy::private(),
                &submission(),
                &[],
                &NeverSaveStore::default()
            ),
            SaveLoginDecision::SkipPrivate
        );
        let dir = temp_dir();
        save_never_save(&dir, &never).unwrap();
        let loaded = load_never_save(&dir);
        assert_eq!(loaded.origins, vec!["https://example.com".to_string()]);
        let _ = fs::remove_dir_all(&dir);
    }
}
