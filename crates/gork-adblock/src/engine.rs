use std::fs;
use std::path::Path;

use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request;
use adblock::Engine;
use sha2::{Digest, Sha256};

use crate::cosmetic::cosmetic_user_script;
use crate::lists::{
    annoyances_starter, bundled_aggressive_lists, bundled_standard_lists, easylist_starter,
    easyprivacy_starter, removeparam_starter,
};
use crate::matcher::extract_host;
use crate::mode::ShieldMode;
use crate::params::rewrite_navigation_url;
use crate::profile::{
    atomic_write, engine_cache_fingerprint_path, engine_cache_path, validate_list_bytes,
    AdblockProfile,
};

const ENGINE_CACHE_VERSION: &str = "gork-adblock-engine-v2";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkDecision {
    pub blocked: bool,
    pub rewritten_url: Option<String>,
    pub filter: Option<String>,
}

pub struct AdblockRuntime {
    engine: Engine,
    profile: AdblockProfile,
    extra_lists: Vec<String>,
    private_window: bool,
}

impl AdblockRuntime {
    pub fn bundled() -> Self {
        Self::from_profile(AdblockProfile::default(), Vec::new(), false)
    }

    pub fn load(user_data_dir: &Path, private_window: bool) -> Self {
        let profile = if private_window {
            AdblockProfile::default()
        } else {
            AdblockProfile::load(user_data_dir)
        };
        let extra = if private_window {
            Vec::new()
        } else {
            load_cached_lists(user_data_dir, &profile)
        };
        let mut runtime = Self::from_profile(profile, extra, private_window);
        if !private_window {
            let _ = runtime.try_load_cache(user_data_dir);
        }
        runtime
    }

    fn from_profile(
        profile: AdblockProfile,
        extra_lists: Vec<String>,
        private_window: bool,
    ) -> Self {
        let engine = compile_engine(&profile, &extra_lists);
        Self {
            engine,
            profile,
            extra_lists,
            private_window,
        }
    }

    pub fn profile(&self) -> &AdblockProfile {
        &self.profile
    }

    pub fn profile_mut(&mut self) -> &mut AdblockProfile {
        &mut self.profile
    }

    pub fn extra_lists(&self) -> &[String] {
        &self.extra_lists
    }

    pub fn private_window(&self) -> bool {
        self.private_window
    }

    pub fn rebuild(&mut self) {
        self.engine = compile_engine(&self.profile, &self.extra_lists);
    }

    pub fn set_extra_lists(&mut self, lists: Vec<String>) {
        self.extra_lists = lists;
        self.rebuild();
    }

    pub fn reload_cached_lists(&mut self, user_data_dir: &Path) {
        if self.private_window {
            return;
        }
        self.extra_lists = load_cached_lists(user_data_dir, &self.profile);
        self.rebuild();
    }

    pub fn persist(&self, user_data_dir: &Path) -> std::io::Result<()> {
        if self.private_window {
            return Ok(());
        }
        self.profile.save(user_data_dir)?;
        self.write_cache(user_data_dir)
    }

    pub fn write_cache(&self, user_data_dir: &Path) -> std::io::Result<()> {
        if self.private_window {
            return Ok(());
        }
        let bytes = self.engine.serialize_raw().map_err(|err| {
            std::io::Error::new(std::io::ErrorKind::InvalidData, format!("{err:?}"))
        })?;
        atomic_write(&engine_cache_path(user_data_dir), &bytes)?;
        atomic_write(
            &engine_cache_fingerprint_path(user_data_dir),
            self.fingerprint().as_bytes(),
        )
    }

    pub fn fingerprint(&self) -> String {
        rules_fingerprint(&self.profile, &self.extra_lists)
    }

    fn try_load_cache(&mut self, user_data_dir: &Path) -> bool {
        let expected = self.fingerprint();
        let Ok(stored) = fs::read_to_string(engine_cache_fingerprint_path(user_data_dir)) else {
            return false;
        };
        if stored.trim() != expected {
            return false;
        }
        let path = engine_cache_path(user_data_dir);
        let Ok(bytes) = fs::read(&path) else {
            return false;
        };
        if validate_list_bytes(bytes.len().max(1)).is_err() && bytes.is_empty() {
            return false;
        }
        self.engine.deserialize(&bytes).is_ok()
    }

    pub fn effective_mode(&self, url: &str) -> ShieldMode {
        self.profile.effective_mode(extract_host(url).as_deref())
    }

    pub fn check_network(
        &self,
        url: &str,
        source_url: &str,
        request_type: &str,
    ) -> NetworkDecision {
        let mode = self.effective_mode(if source_url.is_empty() {
            url
        } else {
            source_url
        });
        if !mode.enabled() {
            return NetworkDecision {
                blocked: false,
                rewritten_url: None,
                filter: None,
            };
        }
        let Ok(request) = Request::new(url, source_url, request_type) else {
            return NetworkDecision {
                blocked: false,
                rewritten_url: None,
                filter: None,
            };
        };
        let result = self.engine.check_network_request(&request);
        NetworkDecision {
            blocked: result.matched && result.exception.is_none(),
            rewritten_url: result.rewritten_url,
            filter: result.filter,
        }
    }

    pub fn rewrite_main_frame(&self, url: &str) -> String {
        if !self.effective_mode(url).enabled() {
            return url.to_string();
        }
        let stripped = rewrite_navigation_url(url);
        let decision = self.check_network(&stripped, &stripped, "document");
        decision.rewritten_url.unwrap_or(stripped)
    }

    pub fn cosmetic_css(&self, url: &str) -> String {
        if !self.effective_mode(url).enabled() {
            return String::new();
        }
        let lists = cosmetic_lists(&self.profile, &self.extra_lists);
        let borrowed: Vec<&str> = lists.iter().map(String::as_str).collect();
        crate::cosmetic::cosmetic_css_for_url_with_lists(&self.engine, url, &borrowed)
    }

    pub fn cosmetic_script(&self, url: &str) -> String {
        let host = extract_host(url).unwrap_or_default();
        cosmetic_user_script(&host, &self.cosmetic_css(url))
    }

    pub fn content_blocker_json(&self, mode: ShieldMode) -> Result<String, String> {
        crate::compile_content_blocker_json(&self.profile, mode, &self.extra_lists)
    }

    pub fn domain_fallback_list(&self) -> String {
        crate::DomainMatcher::bundled().to_newline_list()
    }
}

pub fn rules_fingerprint(profile: &AdblockProfile, extra_lists: &[String]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(ENGINE_CACHE_VERSION.as_bytes());
    hasher.update(b"\n");
    hasher.update(profile.global_mode.as_str().as_bytes());
    hasher.update(b"\n");
    hasher.update(easylist_starter().as_bytes());
    hasher.update(easyprivacy_starter().as_bytes());
    hasher.update(removeparam_starter().as_bytes());
    if matches!(profile.global_mode, ShieldMode::Aggressive)
        || profile
            .site_overrides
            .values()
            .any(|mode| matches!(mode, ShieldMode::Aggressive))
    {
        hasher.update(annoyances_starter().as_bytes());
    }
    for list in extra_lists {
        hasher.update(b"\n--extra--\n");
        hasher.update(list.as_bytes());
    }
    hasher.update(b"\n--custom--\n");
    hasher.update(profile.custom_rules.as_bytes());
    for (host, mode) in &profile.site_overrides {
        hasher.update(host.as_bytes());
        hasher.update(b"=");
        hasher.update(mode.as_str().as_bytes());
        hasher.update(b"\n");
    }
    format!("{:x}", hasher.finalize())
}

fn compile_engine(profile: &AdblockProfile, extra_lists: &[String]) -> Engine {
    let mut set = FilterSet::new(true);
    let lists = if matches!(profile.global_mode, ShieldMode::Aggressive)
        || profile
            .site_overrides
            .values()
            .any(|mode| matches!(mode, ShieldMode::Aggressive))
    {
        bundled_aggressive_lists().to_vec()
    } else {
        bundled_standard_lists().to_vec()
    };
    for list in lists {
        set.add_filter_list(list, ParseOptions::default());
    }
    for list in extra_lists {
        set.add_filter_list(list, ParseOptions::default());
    }
    if !profile.custom_rules.trim().is_empty() {
        set.add_filter_list(&profile.custom_rules, ParseOptions::default());
    }
    Engine::from_filter_set(set, true)
}

fn cosmetic_lists(profile: &AdblockProfile, extra_lists: &[String]) -> Vec<String> {
    let mut lists: Vec<String> = if matches!(profile.global_mode, ShieldMode::Aggressive)
        || profile
            .site_overrides
            .values()
            .any(|mode| matches!(mode, ShieldMode::Aggressive))
    {
        bundled_aggressive_lists()
            .into_iter()
            .map(str::to_string)
            .collect()
    } else {
        bundled_standard_lists()
            .into_iter()
            .map(str::to_string)
            .collect()
    };
    lists.extend(extra_lists.iter().cloned());
    if !profile.custom_rules.trim().is_empty() {
        lists.push(profile.custom_rules.clone());
    }
    lists
}

pub fn load_cached_lists(user_data_dir: &Path, profile: &AdblockProfile) -> Vec<String> {
    let mut lists = Vec::new();
    for list in &profile.custom_lists {
        if !list.enabled {
            continue;
        }
        let path = crate::profile::cached_list_path(user_data_dir, &list.url);
        if let Ok(text) = fs::read_to_string(path) {
            if validate_list_bytes(text.len()).is_ok() {
                lists.push(text);
            }
        }
    }
    lists
}
