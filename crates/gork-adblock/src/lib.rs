//! Hybrid adblocker: brave/adblock-rust plus WebKit content-blocker JSON.
//!
//! Startup loads bundled offline lists or a local cache. Network refresh is
//! the caller's responsibility and must happen only after an explicit user click.

mod content_blocker;
mod cosmetic;
mod engine;
mod http_status;
mod lists;
mod matcher;
mod mode;
mod params;
mod parser;
mod profile;
mod qa;
mod shield_ui;
mod store;

pub use content_blocker::{compile_content_blocker_json, validate_content_blocker_json};
pub use cosmetic::{
    cosmetic_css_for_url, cosmetic_css_for_url_with_lists, cosmetic_exceptions,
    cosmetic_user_script, generic_hide_selectors, selector_is_safe,
};
pub use engine::{load_cached_lists, rules_fingerprint, AdblockRuntime, NetworkDecision};
pub use http_status::refresh_status_ok;
pub use lists::{
    annoyances_starter, bundled_aggressive_lists, bundled_standard_lists, easylist_starter,
    easyprivacy_starter, removeparam_starter, DEFAULT_LIST_URLS, FILTER_LIST_MAX_BYTES,
};
pub use matcher::{extract_host, normalize_host, DomainMatcher};
pub use mode::ShieldMode;
pub use params::{
    is_http_url, rewrite_navigation_url, strip_tracking_params, tracking_param_names,
    unwrap_bounce_tracker,
};
pub use parser::parse_rules;
pub use profile::{
    atomic_write, cached_list_path, content_blocker_path, engine_cache_fingerprint_path,
    engine_cache_path, validate_list_bytes, validate_list_url, AdblockProfile, CustomList,
    ADBLOCK_CACHE_DIR, ADBLOCK_JSON,
};
pub use qa::{
    evaluate_off_phase, evaluate_standard_phase, qa_fixture_html, qa_probe_script, QaAdblockReport,
    QaPhaseReport, QaProbe, QA_FETCH_PATH, QA_IMAGE_PATH, QA_PAGE_PATH, QA_SCRIPT_PATH,
};
pub use shield_ui::{
    cycle_shield_once, next_site_shield_mode, shield_click_action, ShieldClickAction,
};
pub use store::{bundled_list, load_rules, rules_path, save_rules, DEFAULT_LIST_URL};
