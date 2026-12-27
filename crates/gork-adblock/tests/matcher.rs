use std::fs;

use gork_adblock::{
    bundled_list, extract_host, load_rules, parse_rules, refresh_status_ok, rules_path, save_rules,
    DomainMatcher, DEFAULT_LIST_URL,
};

fn matcher_from(text: &str) -> DomainMatcher {
    DomainMatcher::from_rules(&parse_rules(text))
}

#[test]
fn exact_and_subdomain_match_but_not_suffix_lookalikes() {
    let matcher = matcher_from("doubleclick.net\n");
    assert!(matcher.is_blocked_host("doubleclick.net"));
    assert!(matcher.is_blocked_host("ads.doubleclick.net"));
    assert!(matcher.is_blocked_host("ADS.DOUBLECLICK.NET"));
    assert!(!matcher.is_blocked_host("notdoubleclick.net"));
    assert!(!matcher.is_blocked_host("doubleclick.net.example"));
    assert!(!matcher.is_blocked_host("example.com"));
}

#[test]
fn strips_ports_trailing_dots_and_extracts_hosts_from_urls() {
    let matcher = matcher_from("ads.example\ntracker.test.\n");
    assert!(matcher.is_blocked_host("ads.example:443"));
    assert!(matcher.is_blocked_host("tracker.test."));
    assert_eq!(
        extract_host("https://Ads.Example:8443/pixel?x=1").as_deref(),
        Some("ads.example")
    );
    assert!(matcher.is_blocked_url("http://cdn.ads.example/a.js"));
    assert!(!matcher.is_blocked_url("https://kagi.com/search?q=ads.example"));
    assert!(!matcher.is_blocked_url("about:blank"));
}

#[test]
fn parser_accepts_plain_hosts_and_easylist_domain_lines() {
    let text = "\
# hosts comment
! easylist comment

0.0.0.0 ads.example
127.0.0.1 tracker.test
||cdn.ads.example^
||pixel.test^$third-party
plain-domain.test
localhost
";
    let rules = parse_rules(text);
    assert!(rules.contains(&"ads.example".to_string()));
    assert!(rules.contains(&"tracker.test".to_string()));
    assert!(rules.contains(&"cdn.ads.example".to_string()));
    assert!(rules.contains(&"pixel.test".to_string()));
    assert!(rules.contains(&"plain-domain.test".to_string()));
    assert!(!rules.iter().any(|d| d == "localhost"));
}

#[test]
fn bundled_defaults_block_known_ad_hosts_without_network() {
    let matcher = DomainMatcher::bundled();
    assert!(!bundled_list().is_empty());
    assert!(matcher.is_blocked_host("doubleclick.net"));
    assert!(matcher.is_blocked_host("ads.doubleclick.net"));
    assert!(!matcher.is_blocked_host("kagi.com"));
    assert!(!matcher.is_blocked_url("https://kagi.com"));
    assert!(DEFAULT_LIST_URL.starts_with("https://"));
}

#[test]
fn local_cache_round_trip_and_startup_fallback() {
    let dir = std::env::temp_dir().join(format!(
        "gork-adblock-cache-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = fs::create_dir_all(&dir);
    let missing = load_rules(&dir);
    assert!(missing.is_blocked_host("doubleclick.net"));

    save_rules(&dir, "||custom-ads.test^\n").unwrap();
    assert_eq!(rules_path(&dir), dir.join("adblock-rules.txt"));
    let loaded = load_rules(&dir);
    assert!(loaded.is_blocked_host("custom-ads.test"));
    assert!(loaded.is_blocked_host("img.custom-ads.test"));
    assert!(!loaded.is_blocked_host("doubleclick.net"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn disabled_matcher_allows_blocked_hosts() {
    let mut matcher = DomainMatcher::bundled();
    assert!(matcher.is_blocked_url("https://ads.doubleclick.net/pagead"));
    matcher.set_enabled(false);
    assert!(!matcher.enabled());
    assert!(!matcher.is_blocked_url("https://ads.doubleclick.net/pagead"));
    matcher.set_enabled(true);
    assert!(matcher.is_blocked_url("https://ads.doubleclick.net/pagead"));
}

#[test]
fn newline_export_round_trips_for_ffi() {
    let matcher = matcher_from("doubleclick.net\nads.example\n");
    let exported = matcher.to_newline_list();
    let restored = DomainMatcher::from_rules(&parse_rules(&exported));
    assert!(restored.is_blocked_host("foo.doubleclick.net"));
    assert!(restored.is_blocked_host("ads.example"));
}

#[test]
fn refresh_accepts_only_2xx_status_codes() {
    assert!(refresh_status_ok(200));
    assert!(refresh_status_ok(204));
    assert!(refresh_status_ok(299));
    assert!(!refresh_status_ok(199));
    assert!(!refresh_status_ok(301));
    assert!(!refresh_status_ok(404));
    assert!(!refresh_status_ok(500));
}
