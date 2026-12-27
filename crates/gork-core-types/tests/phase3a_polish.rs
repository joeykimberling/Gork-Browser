use gork_core_types::chrome_events::{
    on_window_activate, reload_bypass_cache, tab_index_for_vertical_click, ViewVisibilityAction,
};
use gork_core_types::layout::{
    ChromeLayout, ESSENTIAL_TILE_H_DIP, SIDEBAR_NAV_ROW_DIP, SIDEBAR_OMNIBAR_HEIGHT_DIP,
    SIDEBAR_TAB_ROW_DIP,
};
use gork_core_types::{BrowserSession, TabId};

#[test]
fn essentials_grid_covers_both_tile_rows_without_offset() {
    let layout = ChromeLayout::default();
    let grid = layout.essentials_grid_rect();
    let expected_y = layout.essentials_origin_y();
    assert_eq!(grid.y, expected_y);
    assert_eq!(
        grid.height,
        ESSENTIAL_TILE_H_DIP * 2 + gork_core_types::layout::ESSENTIAL_GAP_DIP
    );
    let _ = (SIDEBAR_NAV_ROW_DIP, SIDEBAR_OMNIBAR_HEIGHT_DIP);

    for index in 0..6 {
        let tile = layout.essential_tile_rect(index);
        assert!(tile.y >= grid.y, "tile {index} starts above the grid");
        assert!(
            tile.y + tile.height <= grid.y + grid.height,
            "tile {index} extends below the grid"
        );
        assert!(tile.x >= grid.x);
        assert!(tile.x + tile.width <= grid.x + grid.width);
    }
}

#[test]
fn loading_changed_updates_only_the_named_tab() {
    let mut session = BrowserSession::default();
    let first = session.tabs[0].id;
    let second = session.open_tab("https://kagi.com");
    session.set_tab_loading(first, true);
    session.set_tab_loading(second, true);

    assert!(session.set_tab_loading(first, false));
    assert!(!session.tabs.iter().find(|t| t.id == first).unwrap().loading);
    assert!(
        session
            .tabs
            .iter()
            .find(|t| t.id == second)
            .unwrap()
            .loading
    );
    assert!(session.active_loading());
    assert_eq!(session.active, Some(second));
}

#[test]
fn loading_changed_for_unknown_tab_is_ignored() {
    let mut session = BrowserSession::default();
    session.set_tab_loading(session.tabs[0].id, true);
    assert!(!session.set_tab_loading(TabId(99), false));
    assert!(session.active_loading());
}

#[test]
fn deactivate_keeps_the_visible_page_shown() {
    assert_eq!(
        on_window_activate(true, false),
        ViewVisibilityAction::KeepVisibleBlur
    );
    assert_eq!(on_window_activate(true, true), ViewVisibilityAction::Hide);
    assert_eq!(on_window_activate(false, true), ViewVisibilityAction::Hide);
    assert_eq!(
        on_window_activate(false, false),
        ViewVisibilityAction::ShowAndFocus
    );
}

#[test]
fn vertical_tab_row_click_selects_that_tab() {
    let mut session = BrowserSession::default();
    session.open_tab("https://kagi.com");
    session.open_tab("https://example.com");
    let layout = session.chrome;
    let has_essentials = false;
    let row1 = layout.vertical_tab_row_rect(1, has_essentials);
    let index = tab_index_for_vertical_click(
        layout,
        has_essentials,
        session.tabs.len(),
        row1.x + 4,
        row1.y + 4,
    );
    assert_eq!(index, Some(1));
    let id = session.tabs[1].id;
    assert!(session.activate(id));
    assert_eq!(session.active, Some(id));
}

#[test]
fn vertical_tab_click_misses_gaps_and_out_of_range() {
    let session = BrowserSession::default();
    let layout = session.chrome;
    let row0 = layout.vertical_tab_row_rect(0, false);
    assert_eq!(
        tab_index_for_vertical_click(layout, false, 1, row0.x + 2, row0.y + row0.height + 1),
        None
    );
    assert_eq!(
        tab_index_for_vertical_click(layout, false, 1, row0.x + 2, row0.y + 2),
        Some(0)
    );
    let _ = SIDEBAR_TAB_ROW_DIP;
}

#[test]
fn ctrl_shift_r_bypasses_cache() {
    assert!(!reload_bypass_cache(false));
    assert!(reload_bypass_cache(true));
}
