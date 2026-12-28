//! Per-origin Boosts. CSS is opt-in per origin; JS stays off unless enabled.
//!
//! Persistence uses atomic temp-file + rename writes. Private windows skip
//! disk writes. Boosts never apply to `gork-ui://` or cross-origin pages.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::atomic_fs::{atomic_write, read_to_string};
use crate::site_origin::{normalized_site_origin, site_origin};

pub const BOOSTS_FILE: &str = "boosts.json";
pub const BOOST_CSS_MAX_BYTES: usize = 64 * 1024;
pub const BOOST_JS_MAX_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Boost {
    pub origin: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub css: String,
    #[serde(default)]
    pub js: String,
    /// JavaScript snippets stay disabled until the user explicitly enables them.
    #[serde(default)]
    pub js_enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct BoostStore {
    #[serde(default)]
    pub items: BTreeMap<String, Boost>,
}

impl BoostStore {
    pub fn get(&self, origin: &str) -> Option<&Boost> {
        let key = normalized_site_origin(origin)?;
        self.items.get(&key)
    }

    pub fn upsert(&mut self, mut boost: Boost) -> bool {
        let Some(origin) = normalized_site_origin(&boost.origin) else {
            return false;
        };
        if boost.css.len() > BOOST_CSS_MAX_BYTES || boost.js.len() > BOOST_JS_MAX_BYTES {
            return false;
        }
        boost.origin = origin.clone();
        self.items.insert(origin, boost);
        true
    }

    pub fn set_enabled(&mut self, origin: &str, enabled: bool) -> bool {
        let Some(key) = normalized_site_origin(origin) else {
            return false;
        };
        if let Some(boost) = self.items.get_mut(&key) {
            boost.enabled = enabled;
            true
        } else {
            false
        }
    }

    pub fn remove(&mut self, origin: &str) -> bool {
        let Some(key) = normalized_site_origin(origin) else {
            return false;
        };
        self.items.remove(&key).is_some()
    }

    /// Boost that may be injected into `page_url`. Exact origin match only.
    pub fn boost_for_page(&self, page_url: &str) -> Option<&Boost> {
        if page_url.trim().to_ascii_lowercase().starts_with("gork-ui:") {
            return None;
        }
        let origin = normalized_site_origin(page_url)?;
        let boost = self.items.get(&origin)?;
        if boost.enabled {
            Some(boost)
        } else {
            None
        }
    }
}

/// True when a Boost for `boost_origin` may run on `page_url`.
pub fn boost_applies_to_page(boost_origin: &str, page_url: &str) -> bool {
    if page_url.trim().to_ascii_lowercase().starts_with("gork-ui:") {
        return false;
    }
    match (
        normalized_site_origin(boost_origin),
        normalized_site_origin(page_url),
    ) {
        (Some(boost), Some(page)) => boost == page,
        _ => false,
    }
}

/// Iframe URLs must match the same exact origin; cross-origin frames are skipped.
pub fn boost_applies_to_frame(boost_origin: &str, frame_url: &str) -> bool {
    boost_applies_to_page(boost_origin, frame_url)
}

pub fn boosts_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join(BOOSTS_FILE)
}

pub fn save_boosts(user_data_dir: &Path, store: &BoostStore) -> io::Result<()> {
    let mut clean = BoostStore::default();
    for boost in store.items.values() {
        let _ = clean.upsert(boost.clone());
    }
    let json = serde_json::to_string_pretty(&clean).unwrap_or_else(|_| "{}".into());
    atomic_write(&boosts_path(user_data_dir), &json)
}

pub fn load_boosts(user_data_dir: &Path) -> BoostStore {
    let Some(text) = read_to_string(&boosts_path(user_data_dir)) else {
        return BoostStore::default();
    };
    let parsed: BoostStore = serde_json::from_str(&text).unwrap_or_default();
    let mut store = BoostStore::default();
    for boost in parsed.items.into_values() {
        let _ = store.upsert(boost);
    }
    store
}

/// Build a main-frame injection script. Returns `None` when the Boost must not run.
pub fn boost_injection_script(boost: &Boost, page_url: &str) -> Option<String> {
    if !boost.enabled || !boost_applies_to_page(&boost.origin, page_url) {
        return None;
    }
    let css = serde_json::to_string(&boost.css).unwrap_or_else(|_| "\"\"".into());
    let js = if boost.js_enabled {
        serde_json::to_string(&boost.js).unwrap_or_else(|_| "\"\"".into())
    } else {
        "\"\"".into()
    };
    Some(format!(
        "(function(){{try{{if(location.protocol==='gork-ui:')return;var o=location.origin;if(o!=={origin})return;var css={css};if(css){{var s=document.getElementById('gork-boost-css');if(!s){{s=document.createElement('style');s.id='gork-boost-css';(document.documentElement||document.head).appendChild(s);}}s.textContent=css;}}var js={js};if(js){{(0,eval)(js);}}}}catch(e){{}}}})();",
        origin = serde_json::to_string(&boost.origin).unwrap_or_else(|_| "\"\"".into()),
        css = css,
        js = js,
    ))
}

/// Remove a previously injected Boost stylesheet from the current document.
pub fn boost_clear_script() -> &'static str {
    "(function(){try{var s=document.getElementById('gork-boost-css');if(s)s.remove();}catch(e){}})();"
}

pub fn origin_from_page_url(url: &str) -> Option<String> {
    site_origin(url).map(|origin| origin.to_origin_string())
}
