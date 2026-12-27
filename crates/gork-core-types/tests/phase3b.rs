use std::time::Duration;

use gork_core_types::chrome_events::{
    awake_visible_tabs, sleep_event_for_tab, tick_visible_awake_tab,
};
use gork_core_types::layout::{
    glance_layout, split_layout, WindowMetrics, GLANCE_HEIGHT_RATIO, GLANCE_WIDTH_RATIO,
    SPLIT_DIVIDER_DIP,
};
use gork_core_types::sidebar::{hit_test_sidebar, sidebar_rows, SidebarHit, SidebarRow};
use gork_core_types::{
    load_session, save_session, BrowserSession, GlancePreview, SessionSnapshot, SplitPair,
    SplitPane, TabId, TabSleepEvent, TabSleepPolicy, TabSleepState,
};

#[test]
fn split_pair_rejects_self_pairing_and_clamps_ratio() {
    assert!(SplitPair::new(TabId(1), TabId(1)).is_none());
    let mut pair = SplitPair::new(TabId(1), TabId(2)).unwrap();
    assert_eq!(pair.ratio, 0.5);
    assert_eq!(pair.focus, SplitPane::Left);
    pair.set_ratio(0.05);
    assert_eq!(pair.ratio, 0.2);
    pair.set_ratio(0.95);
    assert_eq!(pair.ratio, 0.8);
    pair.set_ratio(f32::NAN);
    assert_eq!(pair.ratio, 0.5);
}

#[test]
fn toggle_split_pairs_next_tab_or_opens_blank_partner() {
    let mut session = BrowserSession::default();
    session.toggle_split();
    let split = session.split.clone().expect("split");
    assert_eq!(session.tabs.len(), 2);
    assert_eq!(split.left_tab_id, TabId(1));
    assert_eq!(split.right_tab_id, TabId(2));
    assert_eq!(session.active, Some(TabId(1)));

    session.toggle_split();
    assert!(session.split.is_none());
    assert_eq!(session.active, Some(TabId(1)));
}

#[test]
fn split_focus_switch_updates_active_tab() {
    let mut session = BrowserSession::default();
    let right = session.open_tab("https://kagi.com");
    session.activate(TabId(1));
    session.toggle_split();
    assert!(session.focus_split_right());
    assert_eq!(session.active, Some(right));
    assert_eq!(session.split.as_ref().unwrap().focus, SplitPane::Right);
    assert!(session.focus_split_left());
    assert_eq!(session.active, Some(TabId(1)));
}

#[test]
fn closing_or_moving_a_paired_tab_unsplits() {
    let mut session = BrowserSession::default();
    let second = session.open_tab("https://example.com");
    session.activate(TabId(1));
    session.toggle_split();
    session.close_tab(second);
    assert!(session.split.is_none());

    let mut session = BrowserSession::default();
    session.open_tab("https://example.com");
    session.activate(TabId(1));
    session.toggle_split();
    assert!(session.move_tab(TabId(1), 1));
    assert!(session.split.is_none());
}

#[test]
fn activating_a_non_paired_tab_exits_split() {
    let mut session = BrowserSession::default();
    session.open_tab("https://a.example");
    let third = session.open_tab("https://b.example");
    session.activate(TabId(1));
    session.toggle_split();
    assert!(session.is_split());
    session.activate(third);
    assert!(session.split.is_none());
    assert_eq!(session.active, Some(third));
}

#[test]
fn visible_split_panes_stay_awake_on_idle_tick() {
    let mut session = BrowserSession::default();
    session.open_tab("https://kagi.com");
    session.activate(TabId(1));
    session.toggle_split();
    let awake = awake_visible_tabs(&session);
    assert_eq!(awake.len(), 2);
    assert!(awake.contains(&session.split.as_ref().unwrap().left_tab_id));
    assert!(awake.contains(&session.split.as_ref().unwrap().right_tab_id));

    let policy = TabSleepPolicy {
        idle_threshold: Duration::from_secs(300),
    };
    for id in &awake {
        assert_eq!(
            sleep_event_for_tab(*id, &awake, true),
            TabSleepEvent::Focused
        );
        let state = tick_visible_awake_tab(policy, TabSleepState::Awake, Duration::from_secs(301));
        assert_eq!(state, TabSleepState::Awake);
        assert!(!policy.should_unload(state));
    }

    let hidden = TabId(99);
    assert_eq!(
        sleep_event_for_tab(hidden, &awake, true),
        TabSleepEvent::Blurred
    );
    let blurred = policy.transition(TabSleepState::Awake, TabSleepEvent::Blurred);
    let slept = policy.transition(
        blurred,
        TabSleepEvent::Tick {
            elapsed: Duration::from_secs(301),
        },
    );
    assert_eq!(slept, TabSleepState::Sleeping);
}

#[test]
fn split_layout_geometry_places_divider_between_panes() {
    let session = BrowserSession::default();
    let content = session.chrome.web_content_rect(WindowMetrics {
        width_dip: 1120,
        height_dip: 720,
    });
    let layout = split_layout(content, 0.5);
    assert_eq!(layout.divider.width, SPLIT_DIVIDER_DIP);
    assert_eq!(layout.left.x, content.x);
    assert_eq!(layout.right.x, layout.divider.x + layout.divider.width);
    assert_eq!(
        layout.left.width + layout.divider.width + layout.right.width,
        content.width
    );
    let skewed = split_layout(content, 0.05);
    assert!(skewed.left.width < skewed.right.width);
}

#[test]
fn session_json_without_split_or_folders_still_loads() {
    let json = r#"{"tabs":[{"url":"https://kagi.com","title":"Kagi"}],"active":0}"#;
    let snapshot: SessionSnapshot = serde_json::from_str(json).unwrap();
    assert!(snapshot.split.is_none());
    assert!(snapshot.folders.is_empty());
    let mut session = BrowserSession::default();
    snapshot.apply_to(&mut session);
    assert_eq!(session.tabs.len(), 1);
    assert_eq!(session.active_tab().unwrap().url, "https://kagi.com");
    assert!(session.split.is_none());
    assert!(session.folders.is_empty());
}

#[test]
fn split_and_folders_round_trip_through_session_store() {
    let dir = std::env::temp_dir().join("gork-phase3b-session");
    let _ = std::fs::create_dir_all(&dir);
    let mut session = BrowserSession::default();
    session.open_tab("https://kagi.com");
    session.activate(TabId(1));
    session.toggle_split();
    session.set_split_ratio(0.35);
    session.focus_split_right();
    let folder = session.create_folder_from_active().unwrap();
    session.toggle_folder_collapsed(folder);
    save_session(&dir, &session).unwrap();
    let loaded = load_session(&dir).expect("session");
    let mut restored = BrowserSession::default();
    loaded.apply_to(&mut restored);
    assert!(restored.split.is_some());
    assert!((restored.split.as_ref().unwrap().ratio - 0.35).abs() < f32::EPSILON);
    assert_eq!(restored.split.as_ref().unwrap().focus, SplitPane::Right);
    assert_eq!(restored.folders.len(), 1);
    assert!(restored.folders[0].collapsed);
}

#[test]
fn glance_open_dismiss_and_promote_without_losing_url() {
    let mut session = BrowserSession::default();
    session.open_glance(None);
    let glance = session.glance.clone().unwrap();
    assert_eq!(glance.url, "https://kagi.com");
    session.dismiss_glance();
    assert!(session.glance.is_none());

    if let Some(tab) = session.active_tab_mut() {
        tab.url = "https://example.com".into();
        tab.title = "Example".into();
    }
    session.open_glance(None);
    let promoted = session.promote_glance_to_tab().unwrap();
    assert!(session.glance.is_none());
    assert_eq!(session.active, Some(promoted));
    assert_eq!(session.active_tab().unwrap().url, "https://example.com");
}

#[test]
fn glance_layout_is_centered_card_over_viewport() {
    let session = BrowserSession::default();
    let viewport = session.chrome.web_content_rect(WindowMetrics {
        width_dip: 1120,
        height_dip: 720,
    });
    let glance = glance_layout(viewport);
    let expected_w = ((viewport.width as f32) * GLANCE_WIDTH_RATIO).round() as i32;
    let expected_h = ((viewport.height as f32) * GLANCE_HEIGHT_RATIO).round() as i32;
    assert_eq!(glance.card.width, expected_w);
    assert_eq!(glance.card.height, expected_h);
    assert_eq!(
        glance.card.x,
        viewport.x + (viewport.width - glance.card.width) / 2
    );
    assert!(glance.body.y >= glance.header.y + glance.header.height);
    assert!(glance.expand_button.x + glance.expand_button.width <= glance.close_button.x);
}

#[test]
fn glance_is_not_written_to_session_json() {
    let dir = std::env::temp_dir().join("gork-phase3b-glance-session");
    let _ = std::fs::create_dir_all(&dir);
    let mut session = BrowserSession::default();
    session.open_glance(Some("https://example.com"));
    save_session(&dir, &session).unwrap();
    let text = std::fs::read_to_string(dir.join("session.json")).unwrap();
    assert!(!text.contains("glance"));
    let loaded = load_session(&dir).unwrap();
    let mut restored = BrowserSession::default();
    loaded.apply_to(&mut restored);
    assert!(restored.glance.is_none());
}

#[test]
fn glance_resolve_uses_explicit_url_or_kagi_when_blank() {
    assert_eq!(
        GlancePreview::resolve_url(Some("example.com"), Some("https://kagi.com")),
        "https://example.com"
    );
    assert_eq!(
        GlancePreview::resolve_url(None, Some("about:blank")),
        "https://kagi.com"
    );
}

#[test]
fn folder_lifecycle_ungroups_without_closing_tabs() {
    let mut session = BrowserSession::default();
    let second = session.open_tab("https://kagi.com");
    let folder = session.create_folder_from_active().unwrap();
    assert_eq!(session.folders[0].tab_ids, vec![second]);
    session.add_tab_to_folder(folder, TabId(1));
    assert_eq!(session.folders[0].tab_ids.len(), 2);
    session.remove_tab_from_folder(folder, TabId(1));
    assert_eq!(session.folders[0].tab_ids, vec![second]);
    session.toggle_folder_collapsed(folder);
    assert!(session.folders[0].collapsed);
    session.delete_folder(folder);
    assert!(session.folders.is_empty());
    assert_eq!(session.tabs.len(), 2);
}

#[test]
fn closing_a_tab_removes_it_from_folders() {
    let mut session = BrowserSession::default();
    let second = session.open_tab("https://kagi.com");
    session.create_folder_from_active();
    session.close_tab(second);
    assert!(session.folders[0].tab_ids.is_empty());
}

#[test]
fn collapsed_folder_hides_member_tabs_in_sidebar_hit_testing() {
    let mut session = BrowserSession::default();
    session.open_tab("https://kagi.com");
    let folder = session.create_folder_from_active().unwrap();
    let rows = sidebar_rows(&session);
    assert!(matches!(rows[0], SidebarRow::Tab { .. }));
    assert!(matches!(
        rows[1],
        SidebarRow::Folder {
            collapsed: false,
            ..
        }
    ));
    assert!(matches!(rows[2], SidebarRow::Tab { indent: true, .. }));

    let header = session.chrome.sidebar_row_rect(1, false, 0);
    assert_eq!(
        hit_test_sidebar(&session, header.x + 4, header.y + 4),
        Some(SidebarHit::Folder(folder))
    );

    session.toggle_folder_collapsed(folder);
    let collapsed = sidebar_rows(&session);
    assert_eq!(collapsed.len(), 2);
    assert!(matches!(
        collapsed[1],
        SidebarRow::Folder {
            collapsed: true,
            ..
        }
    ));
    let member = session.chrome.sidebar_row_rect(2, false, 14);
    assert_eq!(hit_test_sidebar(&session, member.x + 4, member.y + 4), None);
}
