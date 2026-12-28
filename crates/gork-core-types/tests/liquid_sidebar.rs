use gork_core_types::layout::{SidebarMode, WindowMetrics};
use gork_core_types::sidebar::{
    clamp_tab_scroll, hit_test_liquid_sidebar, rail_icon_layout, sidebar_rows, tab_list_max_scroll,
    LiquidSidebarHit,
};
use gork_core_types::{BrowserSession, TabId};

fn metrics() -> WindowMetrics {
    WindowMetrics {
        width_dip: 1120,
        height_dip: 720,
    }
}

fn session_with_folder() -> (BrowserSession, u64, TabId, TabId) {
    let mut session = BrowserSession::default();
    let first = session.tabs[0].id;
    let second = session.open_tab("https://kagi.com");
    let folder = session.create_folder_from_active().unwrap();
    (session, folder, first, second)
}

#[test]
fn folder_header_right_edge_does_not_close_a_tab() {
    let (session, folder, _first, _second) = session_with_folder();
    let rows = sidebar_rows(&session);
    let header_index = rows
        .iter()
        .position(|row| matches!(row, gork_core_types::SidebarRow::Folder { .. }))
        .expect("folder header");
    let header =
        session
            .chrome
            .sidebar_row_rect(header_index, true, rows[header_index].indent_dip());
    let hit = hit_test_liquid_sidebar(&session, header.right() - 8, header.y + 8, metrics(), 0);
    assert_eq!(hit, Some(LiquidSidebarHit::Folder(folder)));
}

#[test]
fn tab_close_resolves_the_row_tab_when_folders_exist() {
    let (session, _folder, first, second) = session_with_folder();
    let rows = sidebar_rows(&session);
    let member_index = rows
        .iter()
        .position(|row| matches!(row, gork_core_types::SidebarRow::Tab { tab_id, .. } if *tab_id == second))
        .expect("folder member");
    let row = session
        .chrome
        .sidebar_row_rect(member_index, true, rows[member_index].indent_dip());
    let hit = hit_test_liquid_sidebar(&session, row.right() - 8, row.y + 8, metrics(), 0);
    assert_eq!(
        hit,
        Some(LiquidSidebarHit::TabClose {
            index: member_index,
            id: second,
        })
    );
    assert_ne!(second, first);
    assert_ne!(
        session.tabs.get(member_index).map(|tab| tab.id),
        Some(second),
        "raw tab index must not be used when a folder header occupies a row"
    );
}

#[test]
fn scrolled_tab_hit_testing_matches_painted_rows_and_clips_footer() {
    let mut session = BrowserSession::default();
    for i in 0..24 {
        session.open_tab(format!("https://example.com/{i}"));
    }
    let metrics = metrics();
    let max_scroll = tab_list_max_scroll(&session, metrics);
    assert!(max_scroll > 0);
    assert_eq!(clamp_tab_scroll(-12, &session, metrics), 0);
    assert_eq!(
        clamp_tab_scroll(max_scroll + 40, &session, metrics),
        max_scroll
    );

    let rows = sidebar_rows(&session);
    let last = rows.len() - 1;
    let unscrolled = session
        .chrome
        .sidebar_row_rect(last, true, rows[last].indent_dip());
    let footer = session.chrome.footer_rect(metrics);
    assert!(unscrolled.y >= footer.y);

    let miss = hit_test_liquid_sidebar(&session, unscrolled.x + 12, footer.y + 8, metrics, 0);
    assert!(
        matches!(
            miss,
            Some(
                LiquidSidebarHit::Settings
                    | LiquidSidebarHit::AskGork
                    | LiquidSidebarHit::Workspace
                    | LiquidSidebarHit::Feedback
                    | LiquidSidebarHit::Shield
            )
        ),
        "footer clicks must win over overflow tab rows, got {miss:?}"
    );

    let scrolled_y = unscrolled.y - max_scroll;
    assert!(scrolled_y < footer.y);
    let hit = hit_test_liquid_sidebar(
        &session,
        unscrolled.x + 12,
        scrolled_y + 8,
        metrics,
        max_scroll,
    );
    let last_id = match rows[last] {
        gork_core_types::SidebarRow::Tab { tab_id, .. } => tab_id,
        _ => panic!("expected tab row"),
    };
    assert_eq!(
        hit,
        Some(LiquidSidebarHit::Tab {
            index: last,
            id: last_id,
        })
    );
}

#[test]
fn collapsed_rail_hits_expand_and_painted_icons() {
    let mut session = BrowserSession::default();
    session.chrome.sidebar = SidebarMode::Rail;
    let metrics = metrics();
    let icons = rail_icon_layout(session.chrome, metrics);
    assert_eq!(icons[0].0, LiquidSidebarHit::SidebarToggle);
    for (expected, rect) in icons {
        let hit = hit_test_liquid_sidebar(
            &session,
            rect.x + rect.width / 2,
            rect.y + rect.height / 2,
            metrics,
            0,
        );
        assert_eq!(hit, Some(expected));
    }
    let card = session.chrome.sidebar_card_rect(metrics);
    assert_eq!(
        hit_test_liquid_sidebar(&session, card.x + 4, 300, metrics, 0),
        None,
        "rail mode must ignore empty rail space instead of expanded chrome"
    );
}
