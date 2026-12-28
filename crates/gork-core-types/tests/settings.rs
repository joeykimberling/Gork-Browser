use gork_core_types::settings::BrowserSettings;
use gork_core_types::GlassBackdrop;

#[test]
fn webhook_fields_are_empty_by_default() {
    let settings = BrowserSettings::default();
    assert!(settings.feedback_webhook_url.is_empty());
    assert!(settings.feedback_webhook_token.is_empty());
    assert!(settings.privacy_defaults_hold());
    assert_eq!(settings.glass_backdrop, GlassBackdrop::Acrylic);
    assert!(settings.block_third_party_cookies);
    assert!(settings.https_first);
    assert!(settings.block_popups);
}

#[test]
fn settings_json_never_serializes_the_webhook_token() {
    let settings = BrowserSettings {
        feedback_webhook_url: "https://example.invalid/hook".into(),
        feedback_webhook_token: "super-secret-token".into(),
        ..BrowserSettings::default()
    };
    let json = serde_json::to_string(&settings).unwrap();
    assert!(json.contains("feedback_webhook_url"));
    assert!(!json.contains("super-secret-token"));
    assert!(!json.contains("feedback_webhook_token"));
}

#[test]
fn glass_clarity_round_trips_through_json() {
    let dir = std::env::temp_dir().join("gork-settings-test");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("settings.json");
    let settings = BrowserSettings {
        glass_clarity: 18,
        feedback_webhook_url: "http://127.0.0.1:9/feedback".into(),
        ..BrowserSettings::default()
    };
    settings.save_to_path(&path).unwrap();
    let loaded = BrowserSettings::load_from_path(&path);
    assert_eq!(loaded.glass_clarity, 18);
    assert_eq!(loaded.feedback_webhook_url, "http://127.0.0.1:9/feedback");
    assert!(loaded.feedback_webhook_token.is_empty());
}
