use adblock::lists::FilterSet;
use adblock::lists::ParseOptions;
use serde_json::{json, Value};

use crate::lists::bundled_aggressive_lists;
use crate::mode::ShieldMode;
use crate::profile::AdblockProfile;

const MAX_CB_RULES: usize = 40_000;

/// Compile WebKit / Safari content-blocker JSON for a Shield mode.
pub fn compile_content_blocker_json(
    profile: &AdblockProfile,
    mode: ShieldMode,
    extra_lists: &[String],
) -> Result<String, String> {
    if !mode.enabled() {
        return Ok("[]".into());
    }
    let mut set = FilterSet::new(true);
    let lists = if matches!(mode, ShieldMode::Aggressive) {
        bundled_aggressive_lists().to_vec()
    } else {
        crate::lists::bundled_standard_lists().to_vec()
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
    let (rules, _) = set
        .into_content_blocking()
        .map_err(|_| "content blocker conversion failed".to_string())?;
    let mut value = serde_json::to_value(&rules).map_err(|err| err.to_string())?;
    if let Some(array) = value.as_array_mut() {
        array.retain(rule_is_network_block);
        if array.len() > MAX_CB_RULES {
            array.truncate(MAX_CB_RULES);
        }
        append_site_exceptions(array, profile);
    }
    validate_content_blocker_json(&value)?;
    serde_json::to_string(&value).map_err(|err| err.to_string())
}

fn rule_is_network_block(rule: &Value) -> bool {
    rule.get("action")
        .and_then(|action| action.get("type"))
        .and_then(Value::as_str)
        .is_some_and(|kind| kind == "block" || kind == "ignore-previous-rules")
}

fn append_site_exceptions(rules: &mut Vec<Value>, profile: &AdblockProfile) {
    let mut off_hosts: Vec<String> = profile
        .site_overrides
        .iter()
        .filter(|(_, mode)| matches!(mode, ShieldMode::Off))
        .map(|(host, _)| format!("*{host}"))
        .collect();
    off_hosts.sort();
    if off_hosts.is_empty() {
        return;
    }
    rules.push(json!({
        "trigger": {
            "url-filter": ".*",
            "if-domain": off_hosts,
        },
        "action": { "type": "ignore-previous-rules" }
    }));
}

pub fn validate_content_blocker_json(value: &Value) -> Result<(), String> {
    let Some(rules) = value.as_array() else {
        return Err("content blocker JSON must be an array".into());
    };
    for (index, rule) in rules.iter().enumerate() {
        let trigger = rule
            .get("trigger")
            .ok_or_else(|| format!("rule {index} missing trigger"))?;
        let action = rule
            .get("action")
            .ok_or_else(|| format!("rule {index} missing action"))?;
        let filter = trigger
            .get("url-filter")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("rule {index} missing url-filter"))?;
        if filter.is_empty() {
            return Err(format!("rule {index} has empty url-filter"));
        }
        if action.get("type").and_then(Value::as_str).is_none() {
            return Err(format!("rule {index} missing action type"));
        }
    }
    Ok(())
}
