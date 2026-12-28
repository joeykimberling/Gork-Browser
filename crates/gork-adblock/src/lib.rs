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
mod store;

pub use content_blocker::{compile_content_blocker_json, validate_content_blocker_json};
pub use cosmetic::{
    cosmetic_css_for_url, cosmetic_css_for_url_with_lists, cosmetic_user_script,
    generic_hide_selectors, selector_is_safe,
};
pub use engine::{AdblockRuntime, NetworkDecision};
pub use http_status::refresh_status_ok;
pub use lists::{
    bundled_aggressive_lists, bundled_standard_lists, ANNOYANCES_STARTER, DEFAULT_LIST_URLS,
    EASYLIST_STARTER, EASYPRIVACY_STARTER, FILTER_LIST_MAX_BYTES, REMOVEPARAM_STARTER,
};
pub use matcher::{extract_host, normalize_host, DomainMatcher};
pub use mode::ShieldMode;
pub use params::{
    is_http_url, rewrite_navigation_url, strip_tracking_params, tracking_param_names,
    unwrap_bounce_tracker,
};
pub use parser::parse_rules;
pub use profile::{
    cached_list_path, content_blocker_path, engine_cache_path, validate_list_bytes,
    validate_list_url, AdblockProfile, CustomList, ADBLOCK_CACHE_DIR, ADBLOCK_JSON,
};
pub use store::{bundled_list, load_rules, rules_path, save_rules, DEFAULT_LIST_URL};
