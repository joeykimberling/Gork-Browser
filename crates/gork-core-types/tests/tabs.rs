use gork_core_types::layout::{
    SidebarMode, TabLayout, WindowMetrics, GLASS_RIM_DIP, SIDEBAR_EXPANDED_DIP,
};
use gork_core_types::{should_sync_omnibar, BrowserSession, TabId};

#[test]
fn default_session_uses_vertical_sidebar_tabs() {
    let session = BrowserSession::default();
    assert_eq!(session.chrome.tab_layout, TabLayout::Vertical);
    assert_eq!(session.chrome.sidebar, SidebarMode::Expanded);
    assert_eq!(session.tabs.len(), 1);
    assert_eq!(session.active_tab().unwrap().url, "about:blank");
    assert_eq!(session.workspace_name(), "Personal");
    assert_eq!(session.workspace_color(), (0x10, 0xCE, 0x6A));
}

#[test]
fn ctrl_shift_v_toggles_layout_without_losing_active_tab() {
    let mut session = BrowserSession::default();
    let second = session.open_tab("https://example.com");
    session.toggle_tab_layout();
    assert_eq!(session.chrome.tab_layout, TabLayout::Horizontal);
    assert_eq!(session.active, Some(second));
    session.toggle_tab_layout();
    assert_eq!(session.chrome.tab_layout, TabLayout::Vertical);
}

#[test]
fn ctrl_b_hides_and_restores_sidebar() {
    let mut session = BrowserSession::default();
    session.toggle_sidebar();
    assert_eq!(session.chrome.sidebar, SidebarMode::Hidden);
    session.toggle_sidebar();
    assert_eq!(session.chrome.sidebar, SidebarMode::Expanded);
}

#[test]
fn close_reopen_and_cycle_tabs() {
    let mut session = BrowserSession::default();
    let first = session.tabs[0].id;
    let second = session.open_tab("https://kagi.com");
    session.close_tab(second);
    assert_eq!(session.active, Some(first));
    assert_eq!(session.reopen_closed(), Some(second));
    session.cycle(1);
    assert_eq!(session.active, Some(first));
}

#[test]
fn jump_to_last_tab_with_ctrl_9() {
    let mut session = BrowserSession::default();
    session.open_tab("https://a.example");
    let last = session.open_tab("https://b.example");
    session.jump_to(9);
    assert_eq!(session.active, Some(last));
    session.jump_to(1);
    assert_eq!(session.active, Some(TabId(1)));
}

#[test]
fn vertical_tab_strip_starts_below_essentials_grid() {
    let session = BrowserSession::default();
    let empty_y = session.chrome.vertical_tab_strip_y(false);
    let with_essentials = session.chrome.vertical_tab_strip_y(true);
    let second_row = session.chrome.essential_tile_rect(3);
    assert!(with_essentials > second_row.y + second_row.height);
    assert!(with_essentials > empty_y);
}

#[test]
fn vertical_layout_places_webkit_view_beside_sidebar() {
    let session = BrowserSession::default();
    let rect = session.chrome.web_content_rect(WindowMetrics {
        width_dip: 1120,
        height_dip: 720,
    });
    let card = session.chrome.viewport_card_rect(WindowMetrics {
        width_dip: 1120,
        height_dip: 720,
    });
    assert_eq!(
        card.x,
        GLASS_RIM_DIP + SIDEBAR_EXPANDED_DIP + gork_core_types::layout::GLASS_GUTTER_DIP
    );
    assert_eq!(rect.x, card.x + 1);
    assert_eq!(
        rect.y,
        card.y + gork_core_types::layout::VIEWPORT_HEADER_DIP
    );
    assert_eq!(rect.width, card.width - 2);
}

#[test]
fn compact_hidden_sidebar_does_not_keep_sidebar_inset() {
    let mut session = BrowserSession::default();
    session.toggle_sidebar();
    session.chrome.compact_overlay = true;
    let rect = session.chrome.web_content_rect(WindowMetrics {
        width_dip: 1120,
        height_dip: 720,
    });
    assert_eq!(rect.x, GLASS_RIM_DIP + 1);
    assert_eq!(rect.width, 1120 - GLASS_RIM_DIP - GLASS_RIM_DIP - 2);
}

#[test]
fn horizontal_layout_uses_slim_header_and_no_sidebar() {
    let mut session = BrowserSession::default();
    session.toggle_tab_layout();
    let rect = session.chrome.web_content_rect(WindowMetrics {
        width_dip: 1120,
        height_dip: 720,
    });
    assert_eq!(rect.x, GLASS_RIM_DIP + 1);
    assert_eq!(
        rect.y,
        38 + GLASS_RIM_DIP + gork_core_types::layout::VIEWPORT_HEADER_DIP
    );
}

#[test]
fn essentials_stay_unloaded_until_first_click() {
    let mut session = BrowserSession::default();
    session
        .essentials
        .push(gork_core_types::Essential::unloaded(
            "https://kagi.com",
            "Kagi",
        ));
    assert!(!session.essentials[0].loaded);
    let id = session.activate_essential(0).unwrap();
    assert!(session.essentials[0].loaded);
    assert_eq!(session.active, Some(id));
    assert_eq!(session.active_tab().unwrap().url, "https://kagi.com");
}

#[test]
fn workspace_switch_scopes_tabs() {
    let mut session = BrowserSession::default();
    session.open_tab("https://personal.example");
    session.add_workspace("Work");
    assert_eq!(session.workspace_name(), "Work");
    assert_eq!(session.tabs.len(), 1);
    session.open_tab("https://work.example");
    session.switch_workspace(0);
    assert_eq!(session.workspace_name(), "Personal");
    assert!(session
        .tabs
        .iter()
        .any(|t| t.url == "https://personal.example"));
    session.cycle_workspace(1);
    assert_eq!(session.workspace_name(), "Work");
    assert!(session.tabs.iter().any(|t| t.url == "https://work.example"));
}

#[test]
fn live_url_and_title_callbacks_update_matching_tab() {
    let mut session = BrowserSession::default();
    let first = session.tabs[0].id;
    let second = session.open_tab("https://example.com");
    session.active = Some(first);

    let stale = session.apply_tab_url(TabId(999), "https://stale.example");
    assert!(stale.is_none());
    assert!(!session.apply_tab_title(TabId(999), "Nope"));

    let background = session
        .apply_tab_url(second, "https://www.example.com/")
        .expect("background tab");
    assert!(background.tab_found);
    assert!(!background.is_active);
    assert!(background.origin_changed);
    assert!(session.apply_tab_title(second, "Example Domain"));
    assert_eq!(session.tab(second).unwrap().url, "https://www.example.com/");
    assert_eq!(session.tab(second).unwrap().title, "Example Domain");

    session.active = Some(second);
    let active = session
        .apply_tab_url(second, "https://www.example.com/login")
        .expect("active tab");
    assert!(active.is_active);
    assert!(!active.origin_changed);
    assert!(should_sync_omnibar(false, false));
    assert!(!should_sync_omnibar(true, false));
    assert!(!should_sync_omnibar(false, true));
}
