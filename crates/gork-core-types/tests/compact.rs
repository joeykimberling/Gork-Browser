use gork_core_types::compact::{
    CompactEvent, CompactHolds, CompactReveal, CompactState, COMPACT_EDGE_ZONE_DEFAULT_DIP,
    COMPACT_HIDE_GRACE_MS, COMPACT_SIDEBAR_EXIT_KEEP_DIP,
};
use gork_core_types::layout::{SidebarMode, GLASS_RIM_DIP};
use gork_core_types::settings::BrowserSettings;
use gork_core_types::BrowserSession;

#[test]
fn compact_defaults_match_the_four_dip_bezel() {
    let state = CompactState::default();
    assert!(!state.enabled);
    assert_eq!(state.edge_zone_dip, COMPACT_EDGE_ZONE_DEFAULT_DIP);
    assert_eq!(state.edge_zone_dip, 4);
    assert_eq!(state.reveal, CompactReveal::Hidden);
    assert!(!state.sidebar_visible());
}

#[test]
fn edge_zone_is_clamped_between_two_and_eight_dip() {
    let mut state = CompactState::default();
    state.set_edge_zone_dip(1);
    assert_eq!(state.edge_zone_dip, 2);
    state.set_edge_zone_dip(99);
    assert_eq!(state.edge_zone_dip, 8);
    state.set_edge_zone_dip(6);
    assert_eq!(state.edge_zone_dip, 6);
}

#[test]
fn entering_the_left_edge_reveals_instantly() {
    let mut state = CompactState::enabled_from(SidebarMode::Expanded);
    assert_eq!(state.reveal, CompactReveal::Hidden);
    state.handle(CompactEvent::PointerMoved {
        x_dip: 2,
        y_dip: 40,
        now_ms: 10,
        foreground: true,
        over_gork: true,
    });
    assert_eq!(state.reveal, CompactReveal::Visible);
    assert!(state.sidebar_visible());
    assert!(state.holds.pointer);
}

#[test]
fn hide_waits_150ms_and_reentry_cancels_the_grace_timer() {
    let mut state = CompactState::enabled_from(SidebarMode::Expanded);
    state.handle(CompactEvent::PointerMoved {
        x_dip: 1,
        y_dip: 20,
        now_ms: 0,
        foreground: true,
        over_gork: true,
    });
    state.handle(CompactEvent::PointerMoved {
        x_dip: 400,
        y_dip: 20,
        now_ms: 20,
        foreground: true,
        over_gork: true,
    });
    assert_eq!(state.reveal, CompactReveal::HidePending);
    assert!(state.sidebar_visible());
    state.handle(CompactEvent::Tick {
        now_ms: 20 + COMPACT_HIDE_GRACE_MS - 1,
    });
    assert_eq!(state.reveal, CompactReveal::HidePending);
    state.handle(CompactEvent::PointerMoved {
        x_dip: 3,
        y_dip: 20,
        now_ms: 100,
        foreground: true,
        over_gork: true,
    });
    assert_eq!(state.reveal, CompactReveal::Visible);
    state.handle(CompactEvent::PointerMoved {
        x_dip: 400,
        y_dip: 20,
        now_ms: 120,
        foreground: true,
        over_gork: true,
    });
    state.handle(CompactEvent::Tick {
        now_ms: 120 + COMPACT_HIDE_GRACE_MS,
    });
    assert_eq!(state.reveal, CompactReveal::Hidden);
    assert!(!state.sidebar_visible());
}

#[test]
fn nested_popup_ids_keep_the_sidebar_open_until_the_last_popup_closes() {
    let mut state = CompactState::enabled_from(SidebarMode::Expanded);
    state.handle(CompactEvent::HoldPopup("menu".into()));
    state.handle(CompactEvent::HoldPopup("submenu".into()));
    assert!(state.sidebar_visible());
    state.handle(CompactEvent::ReleasePopup("menu".into()));
    assert!(state.holds.has_popup("submenu"));
    assert!(state.sidebar_visible());
    state.handle(CompactEvent::PointerMoved {
        x_dip: 400,
        y_dip: 40,
        now_ms: 0,
        foreground: true,
        over_gork: true,
    });
    state.handle(CompactEvent::Tick { now_ms: 400 });
    assert!(
        state.sidebar_visible(),
        "submenu hold must outlive the grace timer"
    );
    state.handle(CompactEvent::ReleasePopup("submenu".into()));
    state.handle(CompactEvent::Tick { now_ms: 400 });
    assert_eq!(state.reveal, CompactReveal::HidePending);
    state.handle(CompactEvent::Tick {
        now_ms: 400 + COMPACT_HIDE_GRACE_MS,
    });
    assert!(!state.sidebar_visible());
}

#[test]
fn entering_compact_mode_suppresses_hover_until_the_pointer_leaves_the_edge() {
    let mut state = CompactState::default();
    state.handle(CompactEvent::PointerMoved {
        x_dip: 1,
        y_dip: 12,
        now_ms: 0,
        foreground: true,
        over_gork: true,
    });
    state.enable(SidebarMode::Expanded, true);
    assert!(state.suppress_initial_hover);
    assert!(!state.sidebar_visible());
    state.handle(CompactEvent::PointerMoved {
        x_dip: 2,
        y_dip: 12,
        now_ms: 10,
        foreground: true,
        over_gork: true,
    });
    assert!(!state.sidebar_visible());
    state.handle(CompactEvent::PointerMoved {
        x_dip: 40,
        y_dip: 12,
        now_ms: 20,
        foreground: true,
        over_gork: true,
    });
    assert!(!state.suppress_initial_hover);
    state.handle(CompactEvent::PointerMoved {
        x_dip: 1,
        y_dip: 12,
        now_ms: 30,
        foreground: true,
        over_gork: true,
    });
    assert!(state.sidebar_visible());
}

#[test]
fn sidebar_side_exit_keeps_the_overlay_while_the_pointer_stays_within_200_dip() {
    let mut state = CompactState::enabled_from(SidebarMode::Expanded);
    state.handle(CompactEvent::PointerMoved {
        x_dip: 2,
        y_dip: 30,
        now_ms: 0,
        foreground: true,
        over_gork: true,
    });
    state.handle(CompactEvent::PointerMoved {
        x_dip: -40,
        y_dip: 30,
        now_ms: 10,
        foreground: true,
        over_gork: false,
    });
    assert!(state.sidebar_visible());
    state.handle(CompactEvent::Tick { now_ms: 400 });
    assert!(state.sidebar_visible());
    state.handle(CompactEvent::PointerMoved {
        x_dip: -(COMPACT_SIDEBAR_EXIT_KEEP_DIP + 1),
        y_dip: 30,
        now_ms: 410,
        foreground: true,
        over_gork: false,
    });
    assert_eq!(state.reveal, CompactReveal::HidePending);
}

#[test]
fn holds_are_a_union_and_manual_pin_survives_pointer_leave() {
    let mut holds = CompactHolds::default();
    assert!(!holds.any());
    holds.manual_pin = true;
    holds.address_editing = true;
    holds.insert_popup("find");
    assert!(holds.any());
    holds.address_editing = false;
    holds.remove_popup("find");
    assert!(holds.any());

    let mut state = CompactState::enabled_from(SidebarMode::Rail);
    state.handle(CompactEvent::TogglePin);
    assert!(state.holds.manual_pin);
    assert!(state.sidebar_visible());
    state.handle(CompactEvent::PointerMoved {
        x_dip: 300,
        y_dip: 10,
        now_ms: 0,
        foreground: true,
        over_gork: true,
    });
    state.handle(CompactEvent::Tick { now_ms: 500 });
    assert!(state.sidebar_visible());
    state.handle(CompactEvent::TogglePin);
    state.handle(CompactEvent::Tick { now_ms: 500 });
    assert_eq!(state.reveal, CompactReveal::HidePending);
}

#[test]
fn escape_closes_the_topmost_popup_before_dismissing_a_keyboard_pin() {
    let mut state = CompactState::enabled_from(SidebarMode::Expanded);
    state.handle(CompactEvent::HoldPopup("find".into()));
    state.handle(CompactEvent::KeyboardPin);
    let first = state.handle(CompactEvent::Escape);
    assert_eq!(first.closed_popup.as_deref(), Some("find"));
    assert!(state.holds.keyboard_focus);
    let second = state.handle(CompactEvent::Escape);
    assert!(second.dismissed_keyboard_pin);
    assert!(second.return_focus_to_page);
    assert!(!state.holds.keyboard_focus);
}

#[test]
fn hover_reveal_does_not_imply_keyboard_focus() {
    let mut state = CompactState::enabled_from(SidebarMode::Expanded);
    state.handle(CompactEvent::PointerMoved {
        x_dip: 0,
        y_dip: 8,
        now_ms: 0,
        foreground: true,
        over_gork: true,
    });
    assert!(state.sidebar_visible());
    assert!(!state.holds.keyboard_focus);
    assert!(!state.holds.address_editing);
}

#[test]
fn twenty_reveal_hide_cycles_issue_zero_webkit_resizes() {
    let mut session = BrowserSession::default();
    session.enable_compact_mode();
    let metrics = gork_core_types::layout::WindowMetrics {
        width_dip: 1120,
        height_dip: 720,
    };
    let baseline = session.chrome.web_content_rect(metrics);
    assert_eq!(baseline.x, GLASS_RIM_DIP);
    assert_eq!(baseline.y, GLASS_RIM_DIP);
    assert_eq!(baseline.width, 1120 - GLASS_RIM_DIP * 2);
    assert_eq!(baseline.height, 720 - GLASS_RIM_DIP * 2);

    let mut resizes = 0u32;
    for cycle in 0..20 {
        session.compact.handle(CompactEvent::PointerMoved {
            x_dip: 1,
            y_dip: 24,
            now_ms: cycle * 1000,
            foreground: true,
            over_gork: true,
        });
        session.sync_compact_chrome();
        let shown = session.chrome.web_content_rect(metrics);
        if shown != baseline {
            resizes += 1;
        }
        session.compact.handle(CompactEvent::PointerMoved {
            x_dip: 120,
            y_dip: 24,
            now_ms: cycle * 1000 + 10,
            foreground: true,
            over_gork: true,
        });
        session.compact.handle(CompactEvent::Tick {
            now_ms: cycle * 1000 + 10 + COMPACT_HIDE_GRACE_MS,
        });
        session.sync_compact_chrome();
        let hidden = session.chrome.web_content_rect(metrics);
        if hidden != baseline {
            resizes += 1;
        }
    }
    assert_eq!(resizes, 0);
    assert_eq!(session.compact.webkit_resize_calls, 0);
}

#[test]
fn settings_round_trip_and_hidden_sidebar_migrates_to_compact_mode() {
    let dir = std::env::temp_dir().join("gork-compact-settings-test");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("settings.json");
    let settings = BrowserSettings {
        compact_mode: true,
        compact_hide_sidebar: true,
        compact_hide_top_toolbar: false,
        compact_edge_zone_dip: 6,
        ..BrowserSettings::default()
    };
    settings.save_to_path(&path).unwrap();
    let loaded = BrowserSettings::load_from_path(&path);
    assert!(loaded.compact_mode);
    assert!(loaded.compact_hide_sidebar);
    assert!(!loaded.compact_hide_top_toolbar);
    assert_eq!(loaded.compact_edge_zone_dip, 6);

    std::fs::write(
        &path,
        r#"{
            "search_template": "https://kagi.com/search?q=%s",
            "auto_update_content_blockers": false,
            "share_crash_reports": "Never",
            "kagi_suggestions_enabled": false,
            "telemetry_enabled": false,
            "sidebar_mode": "Hidden"
        }"#,
    )
    .unwrap();
    let migrated = BrowserSettings::load_from_path(&path);
    assert!(migrated.compact_mode);
    assert_eq!(
        migrated.sidebar_mode,
        gork_core_types::settings::SidebarModeSerde::Expanded
    );
}

#[test]
fn existing_settings_json_without_compact_fields_still_loads() {
    let loaded: BrowserSettings = serde_json::from_str(
        r#"{
            "search_template": "https://kagi.com/search?q=%s",
            "auto_update_content_blockers": false,
            "share_crash_reports": "Never",
            "kagi_suggestions_enabled": false,
            "telemetry_enabled": false
        }"#,
    )
    .unwrap();
    assert!(!loaded.compact_mode);
    assert_eq!(loaded.compact_edge_zone_dip, 4);
}
