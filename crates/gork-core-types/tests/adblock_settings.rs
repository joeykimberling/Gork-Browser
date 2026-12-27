use gork_core_types::settings::BrowserSettings;

#[test]
fn adblock_is_enabled_by_default_and_does_not_auto_update() {
    let settings = BrowserSettings::default();
    assert!(settings.adblock_enabled);
    assert!(!settings.auto_update_content_blockers);
    assert!(settings.privacy_defaults_hold());
}

#[test]
fn adblock_enabled_round_trips_through_json() {
    let dir = std::env::temp_dir().join("gork-adblock-settings-test");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("settings.json");
    let settings = BrowserSettings {
        adblock_enabled: false,
        adblock_list_url: "https://example.invalid/hosts.txt".into(),
        ..BrowserSettings::default()
    };
    settings.save_to_path(&path).unwrap();
    let loaded = BrowserSettings::load_from_path(&path);
    assert!(!loaded.adblock_enabled);
    assert_eq!(loaded.adblock_list_url, "https://example.invalid/hosts.txt");
}
