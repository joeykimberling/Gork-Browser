use gork_core_types::{
    load_session, read_crash_metadata, save_session, take_crash_metadata, utc_iso8601_from_unix,
    write_crash_metadata, BrowserSession, CrashMetadata,
};

#[test]
fn session_snapshot_round_trips_tab_urls() {
    let dir = std::env::temp_dir().join("gork-session-store-test");
    let _ = std::fs::create_dir_all(&dir);
    let mut session = BrowserSession::default();
    session.open_tab("https://kagi.com");
    session.open_tab("https://example.com");
    save_session(&dir, &session).unwrap();
    let loaded = load_session(&dir).expect("session file");
    assert_eq!(loaded.tabs.len(), 3);
    assert_eq!(loaded.tabs[1].url, "https://kagi.com");
    let mut restored = BrowserSession::default();
    loaded.apply_to(&mut restored);
    assert_eq!(restored.tabs.len(), 3);
    assert_eq!(restored.active_tab().unwrap().url, "https://example.com");
}

#[test]
fn crash_metadata_persists_iso_timestamp_and_module() {
    let dir = std::env::temp_dir().join("gork-crash-meta-test");
    let meta = CrashMetadata {
        timestamp: utc_iso8601_from_unix(0),
        faulting_module: "gork_backend.dll".into(),
        stack_summary: "qa-crash-ui".into(),
    };
    write_crash_metadata(&dir, &meta);
    let loaded = read_crash_metadata(&dir);
    assert_eq!(loaded.timestamp, "1970-01-01T00:00:00Z");
    assert_eq!(loaded.faulting_module, "gork_backend.dll");
    assert_eq!(loaded.stack_summary, "qa-crash-ui");
    let consumed = take_crash_metadata(&dir);
    assert_eq!(consumed.faulting_module, "gork_backend.dll");
    assert!(!dir.join("session.crash.json").exists());
}

#[test]
fn pin_and_activate_essential_stays_unloaded_until_click() {
    let mut session = BrowserSession::default();
    session.open_tab("https://kagi.com");
    session.pin_active_to_essentials();
    assert_eq!(session.essentials.len(), 1);
    assert!(!session.essentials[0].loaded);
    session.activate_essential(0);
    assert!(session.essentials[0].loaded);
}
