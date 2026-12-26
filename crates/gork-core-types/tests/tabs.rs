use gork_core_types::layout::{
    ContentRect, SidebarMode, TabLayout, WindowMetrics, SIDEBAR_EXPANDED_DIP, TITLEBAR_HEIGHT_DIP,
};
use gork_core_types::{BrowserSession, TabId};

#[test]
fn default_session_uses_vertical_sidebar_tabs() {
    let session = BrowserSession::default();
    assert_eq!(session.chrome.tab_layout, TabLayout::Vertical);
    assert_eq!(session.chrome.sidebar, SidebarMode::Expanded);
    assert_eq!(session.tabs.len(), 1);
    assert_eq!(session.active_tab().unwrap().url, "about:blank");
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
fn vertical_layout_places_webkit_view_beside_sidebar() {
    let session = BrowserSession::default();
    let rect = session.chrome.web_content_rect(WindowMetrics {
        width_dip: 1080,
        height_dip: 720,
    });
    assert_eq!(
        rect,
        ContentRect {
            x: SIDEBAR_EXPANDED_DIP,
            y: TITLEBAR_HEIGHT_DIP,
            width: 1080 - SIDEBAR_EXPANDED_DIP,
            height: 720 - TITLEBAR_HEIGHT_DIP,
        }
    );
}

#[test]
fn horizontal_layout_uses_two_row_header_and_no_sidebar() {
    let mut session = BrowserSession::default();
    session.toggle_tab_layout();
    let rect = session.chrome.web_content_rect(WindowMetrics {
        width_dip: 1080,
        height_dip: 720,
    });
    assert_eq!(rect.x, 0);
    assert_eq!(rect.y, 36 + 42);
}
