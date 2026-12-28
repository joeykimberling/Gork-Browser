use std::fs;
use std::path::PathBuf;

use gork_core_types::settings::BrowserSettings;
use gork_core_types::telemetry::{find_forbidden_http_crates, find_forbidden_markers};
use gork_core_types::uia::AutomationId;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn default_settings_are_zero_telemetry() {
    let settings = BrowserSettings::default();
    assert!(settings.privacy_defaults_hold());
    assert!(!settings.telemetry_enabled);
    assert!(!settings.auto_update_content_blockers);
}

#[test]
fn crate_manifests_do_not_depend_on_http_or_crash_upload_sdks() {
    let root = workspace_root();
    for rel in [
        "Cargo.toml",
        "crates/gork-core-types/Cargo.toml",
        "crates/gork-adblock/Cargo.toml",
        "crates/gork-passwords/Cargo.toml",
        "crates/gork-security/Cargo.toml",
        "crates/gork-certs/Cargo.toml",
        "ffi/gork-backend-sys/Cargo.toml",
        "ffi/gork-backend/Cargo.toml",
        "shell/Cargo.toml",
    ] {
        let text = fs::read_to_string(root.join(rel)).unwrap_or_default();
        let hits = find_forbidden_http_crates(&text);
        assert!(hits.is_empty(), "{rel} depends on {hits:?}");
    }
}

#[test]
fn source_tree_has_no_historical_telemetry_hosts() {
    let root = workspace_root();
    let mut hits = Vec::new();
    visit(&root, &mut hits);
    assert!(hits.is_empty(), "forbidden telemetry markers: {hits:?}");
}

#[test]
fn required_automation_ids_are_stable() {
    let ids: Vec<_> = AutomationId::ALL.iter().map(|id| id.as_str()).collect();
    for required in [
        "OmnibarInput",
        "VerticalTabStrip",
        "HorizontalTabStrip",
        "FeedbackModal",
        "CrashRecoveryBanner",
    ] {
        assert!(ids.contains(&required), "missing {required}");
    }
}

fn visit(path: &PathBuf, hits: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if matches!(name, "target" | ".git" | "build" | "uploads") {
            continue;
        }
        if path.is_dir() {
            visit(&path, hits);
            continue;
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !matches!(
            ext,
            "rs" | "toml" | "cpp" | "h" | "hpp" | "md" | "txt" | "cmake"
        ) {
            continue;
        }
        // NOTICE/README may mention historical hosts while documenting removal.
        if matches!(
            name,
            "NOTICE" | "README.md" | "CI_CONTRACT.md" | "telemetry.rs"
        ) {
            continue;
        }
        if let Ok(text) = fs::read_to_string(&path) {
            for marker in find_forbidden_markers(&text) {
                hits.push(format!("{}:{marker}", path.display()));
            }
        }
    }
}
