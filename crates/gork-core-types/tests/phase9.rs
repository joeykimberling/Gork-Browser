use gork_core_types::command_palette::{
    fuzzy_score, palette_items, CommandPaletteState, PaletteAction, PaletteKind,
};
use gork_core_types::downloads::{
    bind_runtime_download_id, download_row_at, sanitize_download_filename, unique_download_path,
    DownloadRecord, DownloadState, DownloadStore, DOWNLOADS_CAP,
};
use gork_core_types::layout::{
    glance_layout, multi_split_layout, split_layout, ChromeLayout, ContentRect, WindowMetrics,
    GLANCE_HEIGHT_RATIO, GLANCE_WIDTH_RATIO, SPLIT_PANE_MIN_DIP,
};
use gork_core_types::tabs::GlancePreview;
use gork_core_types::{load_session, save_session, BrowserSession, SplitLayoutKind, SplitPane};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

fn read_repo(rel: &str) -> String {
    fs::read_to_string(repo_root().join(rel)).unwrap_or_else(|err| panic!("read {rel}: {err}"))
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(name);
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::create_dir_all(&dir);
    dir
}

fn content() -> ContentRect {
    ChromeLayout::default().web_content_rect(WindowMetrics {
        width_dip: 1120,
        height_dip: 720,
    })
}

#[test]
fn split_view_supports_vertical_horizontal_grid_and_unsplit() {
    let mut session = BrowserSession::default();
    let tab1 = session.active.expect("tab1");
    let tab2 = session.open_tab("https://two.example");
    let tab3 = session.open_tab("https://three.example");
    let tab4 = session.open_tab("https://four.example");

    session.split_vertical();
    let split = session.split.as_ref().expect("vertical");
    assert_eq!(split.layout, SplitLayoutKind::Vertical);
    assert_eq!(split.pane_ids().len(), 2);
    assert!(split.contains(tab4));

    session.split_horizontal();
    assert_eq!(
        session.split.as_ref().unwrap().layout,
        SplitLayoutKind::Horizontal
    );

    session.split_grid();
    let grid = session.split.as_ref().expect("grid");
    assert_eq!(grid.layout, SplitLayoutKind::Grid);
    assert_eq!(grid.pane_ids().len(), 4);
    assert_eq!(session.visible_tab_ids().len(), 4);
    assert!(session.visible_tab_ids().contains(&tab1));
    assert!(session.visible_tab_ids().contains(&tab2));
    assert!(session.visible_tab_ids().contains(&tab3));
    assert!(session.visible_tab_ids().contains(&tab4));

    session.unsplit();
    assert!(session.split.is_none());
    assert_eq!(session.visible_tab_ids(), vec![tab4]);
}

#[test]
fn closing_a_grid_pane_collapses_without_dangling_tabs() {
    let mut session = BrowserSession::default();
    session.open_tab("https://two.example");
    session.open_tab("https://three.example");
    let tab4 = session.open_tab("https://four.example");
    session.split_grid();
    session.close_tab_force(tab4);
    let split = session.split.as_ref().expect("still split");
    assert!(!split.contains(tab4));
    assert!(split.pane_ids().len() >= 2);
    assert!(split.pane_ids().len() <= 3);
    for id in split.pane_ids() {
        assert!(session.tab(id).is_some());
    }
}

#[test]
fn swap_panes_and_add_split_tab_keep_unique_ids() {
    let mut session = BrowserSession::default();
    let tab1 = session.active.unwrap();
    let tab2 = session.open_tab("https://two.example");
    session.split_with_tab(tab1);
    let split = session.split.as_ref().unwrap();
    assert!(split.contains(tab1) && split.contains(tab2));
    session.swap_split_panes();
    let swapped = session.split.as_ref().unwrap();
    assert_eq!(swapped.left_tab_id, tab1);
    assert_eq!(swapped.right_tab_id, tab2);
    session.focus_split_pane(SplitPane::Right);
    assert_eq!(session.active, Some(tab2));
}

#[test]
fn multi_split_layout_keeps_nonzero_non_overlapping_panes() {
    let rect = content();
    let vertical = multi_split_layout(rect, SplitLayoutKind::Vertical, 2, 0.5, 0.5);
    assert_eq!(vertical.pane_count, 2);
    assert!(vertical.panes[0].width >= SPLIT_PANE_MIN_DIP.min(rect.width / 2));
    assert!(vertical.panes[0].right() <= vertical.panes[1].x);
    assert!(vertical.dividers.iter().any(|d| d.vertical));

    let horizontal = multi_split_layout(rect, SplitLayoutKind::Horizontal, 2, 0.5, 0.5);
    assert!(horizontal.panes[0].bottom() <= horizontal.panes[1].y);
    assert!(horizontal.dividers.iter().any(|d| !d.vertical));

    let grid = multi_split_layout(rect, SplitLayoutKind::Grid, 4, 0.5, 0.5);
    assert_eq!(grid.pane_count, 4);
    for pane in grid.panes {
        assert!(pane.width > 0 && pane.height > 0);
        assert!(pane.x >= rect.x);
        assert!(pane.right() <= rect.right());
        assert!(pane.y >= rect.y);
        assert!(pane.bottom() <= rect.bottom());
    }
    assert!(grid.panes[0].right() <= grid.panes[1].x);
    assert!(grid.panes[0].bottom() <= grid.panes[2].y);

    let three = multi_split_layout(rect, SplitLayoutKind::Grid, 3, 0.5, 0.5);
    assert_eq!(three.pane_count, 3);
    assert!(three.panes[2].width > three.panes[0].width);

    let legacy = split_layout(rect, 0.5);
    assert_eq!(legacy.left, vertical.panes[0]);
    assert_eq!(legacy.right, vertical.panes[1]);
}

#[test]
fn glance_modal_covers_about_eighty_five_percent_and_has_split_action() {
    assert!((GLANCE_WIDTH_RATIO - 0.85).abs() < f32::EPSILON);
    assert!((GLANCE_HEIGHT_RATIO - 0.85).abs() < f32::EPSILON);
    let glance = glance_layout(content());
    assert!(glance.split_button.width > 0);
    assert!(glance.expand_button.right() <= glance.split_button.x);
    assert!(glance.split_button.right() <= glance.close_button.x);
}

#[test]
fn command_palette_fuzzy_prefix_beats_subsequence_and_filters_commands() {
    assert!(
        fuzzy_score("nt", "New Tab").unwrap()
            > fuzzy_score("nt", "Toggle Compact Mode").unwrap_or(0)
    );
    assert!(fuzzy_score("spl", "Split View Vertical").is_some());
    assert!(fuzzy_score("zzz", "New Tab").is_none());

    let mut session = BrowserSession::default();
    session.open_tab("https://kagi.com");
    session.add_workspace("Work");
    let items = palette_items(&session);
    assert!(items
        .iter()
        .any(|item| item.kind == PaletteKind::Command
            && matches!(item.action, PaletteAction::NewTab)));
    assert!(items
        .iter()
        .any(|item| item.kind == PaletteKind::Workspace && item.title.contains("Work")));
    assert!(items.iter().any(|item| item.kind == PaletteKind::Tab));
}

#[test]
fn command_palette_reads_live_active_workspace_tabs() {
    let mut session = BrowserSession::default();
    let blank = session.active.expect("fresh tab");
    session.workspaces[0].tabs.clear();
    let items = palette_items(&session);
    assert!(items.iter().any(|item| {
        matches!(
            item.action,
            PaletteAction::JumpTab {
                tab_id,
                workspace_index: 0
            } if tab_id == blank.0
        )
    }));

    let live = session.open_tab("https://live.example");
    session.add_workspace("Work");
    session.switch_workspace(0);
    let mutated = session.open_tab("https://mutated.example");
    session.workspaces[0].tabs.clear();
    let items = palette_items(&session);
    assert!(items.iter().any(|item| item.title.contains("mutated.example")
        || matches!(item.action, PaletteAction::JumpTab { tab_id, .. } if tab_id == mutated.0)));
    assert!(items.iter().any(|item| {
        matches!(item.action, PaletteAction::JumpTab { tab_id, .. } if tab_id == live.0)
    }));
    session.switch_workspace(1);
    let work_tab = session.active.expect("work tab");
    session.switch_workspace(0);
    let items = palette_items(&session);
    assert!(items.iter().any(|item| {
        matches!(
            item.action,
            PaletteAction::JumpTab {
                tab_id,
                workspace_index: 1
            } if tab_id == work_tab.0
        )
    }));

    let mut state = CommandPaletteState::default();
    state.refresh("mute", &session);
    assert!(state.open);
    assert!(state
        .items
        .iter()
        .any(|item| item.title.to_ascii_lowercase().contains("mute")));
    state.move_selection(1);
    assert!(state.selected_item().is_some());
}

#[test]
fn download_filename_sanitization_collision_and_state_transitions() {
    assert_eq!(sanitize_download_filename("report.pdf"), "report.pdf");
    assert_eq!(sanitize_download_filename("a/b\\c:d?.txt"), "a_b_c_d_.txt");
    assert_eq!(sanitize_download_filename(".."), "download");
    assert_eq!(sanitize_download_filename(""), "download");
    assert_eq!(sanitize_download_filename("CON"), "download");
    assert_eq!(sanitize_download_filename("nul.txt"), "download");
    assert_eq!(sanitize_download_filename("COM1.log"), "download");
    assert_eq!(sanitize_download_filename("LPT9"), "download");
    assert_eq!(sanitize_download_filename("console.txt"), "console.txt");

    let dir = temp_dir("gork-phase9-download-unique");
    fs::write(dir.join("file.txt"), b"one").unwrap();
    let unique = unique_download_path(&dir, "file.txt");
    assert_eq!(unique.file_name().unwrap(), "file (1).txt");

    let mut rec = DownloadRecord::start(
        1,
        "https://example.com/file.txt",
        "file.txt",
        dir.join("file.txt"),
    );
    assert_eq!(rec.state, DownloadState::InProgress);
    rec.receive(40, Some(100));
    assert_eq!(rec.received_bytes, 40);
    rec.finish();
    assert_eq!(rec.state, DownloadState::Completed);
    rec.fail("nope");
    assert_eq!(rec.state, DownloadState::Completed);

    let mut canceled =
        DownloadRecord::start(2, "https://example.com/a", "a.bin", dir.join("a.bin"));
    canceled.cancel();
    assert_eq!(canceled.state, DownloadState::Canceled);
}

#[test]
fn downloads_store_round_trips_atomically_and_caps_entries() {
    let dir = temp_dir("gork-phase9-downloads-store");
    let mut store = DownloadStore::default();
    for i in 0..(DOWNLOADS_CAP + 12) {
        store.upsert(DownloadRecord::start(
            i as u64 + 1,
            format!("https://example.com/{i}"),
            format!("f{i}.bin"),
            dir.join(format!("f{i}.bin")),
        ));
    }
    assert_eq!(store.entries.len(), DOWNLOADS_CAP);
    store.save(&dir).unwrap();
    let loaded = DownloadStore::load(&dir);
    assert_eq!(loaded.entries.len(), DOWNLOADS_CAP);
    loaded
        .entries
        .iter()
        .for_each(|entry| assert!(!entry.filename.is_empty()));
}

#[test]
fn persisted_download_ids_do_not_collide_with_runtime_ids() {
    let dir = temp_dir("gork-phase9-download-ids");
    let mut store = DownloadStore::default();
    store.upsert(DownloadRecord::start(
        1,
        "https://example.com/a",
        "a.bin",
        dir.join("a.bin"),
    ));
    store.upsert(DownloadRecord::start(
        2,
        "https://example.com/b",
        "b.bin",
        dir.join("b.bin"),
    ));
    store.save(&dir).unwrap();
    let loaded = DownloadStore::load(&dir);
    let mut map = HashMap::new();
    let store_id = bind_runtime_download_id(&loaded, &mut map, 1);
    assert_eq!(store_id, 3);
    assert_eq!(loaded.entries.len(), 2);
    assert!(loaded.entries.iter().any(|entry| entry.id == 1));
    assert!(loaded.entries.iter().any(|entry| entry.id == 2));
}

#[test]
fn persisted_in_progress_downloads_fail_on_load() {
    let dir = temp_dir("gork-phase9-download-stale");
    let mut store = DownloadStore::default();
    store.upsert(DownloadRecord::start(
        1,
        "https://example.com/stale.bin",
        "stale.bin",
        dir.join("stale.bin"),
    ));
    let mut done = DownloadRecord::start(
        2,
        "https://example.com/done.bin",
        "done.bin",
        dir.join("done.bin"),
    );
    done.finish();
    store.upsert(done);
    store.save(&dir).unwrap();
    let loaded = DownloadStore::load(&dir);
    let stale = loaded
        .entries
        .iter()
        .find(|entry| entry.id == 1)
        .expect("stale");
    assert_eq!(stale.state, DownloadState::Failed);
    let finished = loaded
        .entries
        .iter()
        .find(|entry| entry.id == 2)
        .expect("done");
    assert_eq!(finished.state, DownloadState::Completed);
}

#[test]
fn download_popup_hit_tests_each_row() {
    assert_eq!(download_row_at(12, 3), Some(0));
    assert_eq!(download_row_at(44, 3), Some(1));
    assert_eq!(download_row_at(76, 3), Some(2));
    assert_eq!(download_row_at(200, 3), None);
    assert_eq!(download_row_at(4, 3), None);
}

#[test]
fn glance_allowlist_accepts_http_https_only() {
    assert!(GlancePreview::url_allowed("https://kagi.com"));
    assert!(GlancePreview::url_allowed("http://example.com"));
    assert!(!GlancePreview::url_allowed("javascript:alert(1)"));
    assert!(!GlancePreview::url_allowed("file:///tmp/x"));
    assert!(!GlancePreview::url_allowed("data:text/html,hi"));
    assert_eq!(
        GlancePreview::resolve_url(Some("javascript:alert(1)"), Some("https://kagi.com")),
        ""
    );
    let mut session = BrowserSession::default();
    session.open_glance(Some("javascript:alert(1)"));
    assert!(session.glance.is_none());
    session.open_glance(Some("https://example.com/page"));
    assert_eq!(
        session.glance.as_ref().map(|g| g.url.as_str()),
        Some("https://example.com/page")
    );
}

#[test]
fn session_persists_grid_split_layout() {
    let dir = temp_dir("gork-phase9-session-grid");
    let mut session = BrowserSession::default();
    session.open_tab("https://two.example");
    session.open_tab("https://three.example");
    session.open_tab("https://four.example");
    session.split_grid();
    save_session(&dir, &session).unwrap();
    let loaded = load_session(&dir).expect("session");
    let mut restored = BrowserSession::default();
    loaded.apply_to(&mut restored);
    let split = restored.split.expect("grid restored");
    assert_eq!(split.layout, SplitLayoutKind::Grid);
    assert_eq!(split.pane_ids().len(), 4);
}

#[test]
fn phase9_shell_and_webkit_hooks_are_wired() {
    let app = read_repo("shell/src/app.rs");
    let webkit = read_repo("backend/engine_wk/real_webkit.cpp");
    let stub = read_repo("backend/engine_wk/stub_webkit.cpp");
    assert!(app.contains("qa-split"));
    assert!(app.contains("Ctrl+Alt+V") || app.contains("ACCEL_SPLIT_VERTICAL"));
    assert!(app.contains("ACCEL_COMMAND_PALETTE") || app.contains("VK_K"));
    assert!(app.contains("ACCEL_DOWNLOADS") || app.contains("VK_J"));
    assert!(webkit.contains("GorkPaneHost"));
    assert!(webkit.contains("WS_CLIPSIBLINGS"));
    assert!(webkit.contains("WS_CLIPCHILDREN"));
    assert!(webkit.contains("WKViewSetIsInWindow(wk_view, true)"));
    assert!(
        webkit.contains("decidePolicyForNavigationAction")
            || webkit.contains("decide_navigation_policy")
    );
    assert!(webkit.contains("kWKNavigationTypeLinkClicked") || webkit.contains("LinkClicked"));
    assert!(stub.contains("GorkPaneHost"));
    assert!(read_repo("shell/src/command_palette_modal.rs").contains("GorkCommandPalette"));
    assert!(read_repo("shell/src/downloads_popup.rs").contains("GorkDownloadsPopup"));
    assert!(read_repo("shell/src/pip_window.rs").contains("GorkPipWindow"));
    assert!(read_repo("backend/include/gork_backend.h").contains("GORK_BACKEND_ABI_VERSION 2"));
}
