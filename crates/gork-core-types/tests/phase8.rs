use gork_core_types::{
    load_bookmarks, load_history, load_session, save_bookmarks, save_history, save_session,
    should_restore_session, suggest, AutocompleteKind, BookmarkStore, BrowserSession, DropTarget,
    HistoryStore, SessionSnapshot, TabId, FOLDER_DEPTH_CAP,
};

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[test]
fn session_v2_round_trips_workspaces_essentials_pins_and_compact() {
    let dir = temp_dir("gork-phase8-session-v2");
    let mut session = BrowserSession::default();
    session.open_tab("https://kagi.com");
    let pinned = session.active.unwrap();
    session.pin_tab(pinned);
    session.set_tab_zoom(pinned, 1.3);
    session.unload_tab(pinned);
    session.pin_active_to_essentials();
    session.add_workspace("Work");
    session.set_workspace_icon(1, "briefcase");
    session.open_tab("https://work.example");
    session.enable_compact_mode();
    session.chrome.sidebar_width_dip = 220;
    save_session(&dir, &session).unwrap();

    let loaded = load_session(&dir).expect("session");
    assert_eq!(loaded.version, 2);
    assert_eq!(loaded.workspaces.len(), 2);
    assert_eq!(loaded.essentials.len(), 1);
    assert!(loaded.compact.enabled);

    let mut restored = BrowserSession::default();
    loaded.apply_to(&mut restored);
    assert_eq!(restored.workspaces.len(), 2);
    assert_eq!(restored.workspace_name(), "Work");
    assert_eq!(restored.workspace_icon(), "briefcase");
    assert_eq!(restored.essentials.len(), 1);
    restored.switch_workspace(0);
    let tab = restored.tab(pinned).or_else(|| {
        restored
            .tabs
            .iter()
            .find(|tab| tab.url == "https://kagi.com")
    });
    let tab = tab.expect("pinned tab restored");
    assert!(tab.pinned);
    assert_eq!(tab.pinned_url.as_deref(), Some("https://kagi.com"));
    assert!(tab.sleeping);
    assert!((tab.zoom - 1.3).abs() < 0.011);
}

#[test]
fn missing_and_corrupt_session_files_fall_back() {
    let dir = temp_dir("gork-phase8-session-corrupt");
    assert!(load_session(&dir).is_none());
    std::fs::write(dir.join("session.json"), "{not-json").unwrap();
    assert!(load_session(&dir).is_none());
    let snapshot = SessionSnapshot::default();
    let mut session = BrowserSession::default();
    snapshot.apply_to(&mut session);
    assert_eq!(session.tabs.len(), 1);
}

#[test]
fn nested_folders_restore_with_parent_links() {
    let dir = temp_dir("gork-phase8-nested-folders");
    let mut session = BrowserSession::default();
    let parent = session.create_folder("Parent");
    let child = session.create_subfolder(parent, "Child").unwrap();
    let tab = session.open_tab("https://nested.example");
    session.add_tab_to_folder(child, tab);
    session.toggle_folder_collapsed(child);
    save_session(&dir, &session).unwrap();
    let loaded = load_session(&dir).unwrap();
    let mut restored = BrowserSession::default();
    loaded.apply_to(&mut restored);
    assert_eq!(restored.folders.len(), 2);
    let child_folder = restored
        .folders
        .iter()
        .find(|folder| folder.name == "Child")
        .unwrap();
    assert_eq!(child_folder.parent_id, Some(parent));
    assert!(child_folder.collapsed);
    assert!(child_folder
        .tab_ids
        .iter()
        .any(|id| restored.tab(*id).is_some()));
}

#[test]
fn qa_cli_url_skips_restore_on_clean_profile() {
    let dir = temp_dir("gork-phase8-qa-restore");
    assert!(!should_restore_session(
        true,
        Some("https://example.com"),
        &dir,
        false
    ));
    let session = BrowserSession::default();
    save_session(&dir, &session).unwrap();
    assert!(!should_restore_session(
        true,
        Some("http://127.0.0.1/smoke.html"),
        &dir,
        false
    ));
    assert!(!should_restore_session(
        true,
        Some("http://127.0.0.1/smoke.html"),
        &dir,
        true
    ));
    assert!(should_restore_session(false, None, &dir, false));
    assert!(should_restore_session(true, None, &dir, false));
}

#[test]
fn history_records_skips_internal_urls_and_ranks() {
    let mut history = HistoryStore::default();
    history.record("about:blank", "Blank");
    history.record("gork://settings", "Settings");
    history.record("data:text/html,hi", "Data");
    history.record("https://kagi.com", "Kagi");
    history.record("https://kagi.com", "Kagi Search");
    history.record("https://example.com", "Example");
    assert_eq!(history.entries.len(), 2);
    assert_eq!(
        history
            .entries
            .iter()
            .find(|e| e.url == "https://kagi.com")
            .unwrap()
            .visit_count,
        2
    );
    let hits = history.search("kagi", 5);
    assert_eq!(hits[0].url, "https://kagi.com");

    let dir = temp_dir("gork-phase8-history");
    save_history(&dir, &history).unwrap();
    let loaded = load_history(&dir);
    assert_eq!(loaded.entries.len(), 2);
}

#[test]
fn bookmark_toggle_round_trip() {
    let mut store = BookmarkStore::default();
    assert!(store.toggle("https://kagi.com", "Kagi"));
    assert!(store.is_bookmarked("https://kagi.com"));
    assert!(!store.toggle("https://kagi.com", "Kagi"));
    assert!(!store.is_bookmarked("https://kagi.com"));
    store.toggle("https://example.com", "Example");
    let dir = temp_dir("gork-phase8-bookmarks");
    save_bookmarks(&dir, &store).unwrap();
    let loaded = load_bookmarks(&dir);
    assert!(loaded.is_bookmarked("https://example.com"));
}

#[test]
fn autocomplete_ranks_tabs_bookmarks_history_and_kagi_fallback() {
    let mut session = BrowserSession::default();
    session.open_tab("https://kagi.com");
    if let Some(tab) = session.active_tab_mut() {
        tab.title = "Kagi".into();
    }
    let mut history = HistoryStore::default();
    history.record("https://kagi.com/search?q=rust", "Rust");
    history.record("https://docs.example/kagi", "Docs");
    let mut bookmarks = BookmarkStore::default();
    bookmarks.toggle("https://kagi.com/maps", "Kagi Maps");
    let items = suggest("kagi", &session, &history, &bookmarks);
    assert!(items
        .iter()
        .any(|item| item.kind == AutocompleteKind::OpenTab));
    assert!(items
        .iter()
        .any(|item| item.kind == AutocompleteKind::Bookmark));
    assert!(items.iter().any(
        |item| item.kind == AutocompleteKind::Search && item.title.contains("Search Kagi for")
    ));
    let urls: Vec<_> = items.iter().map(|item| item.url.as_str()).collect();
    let mut deduped = urls.clone();
    deduped.sort();
    deduped.dedup();
    assert_eq!(urls.len(), deduped.len());
}

#[test]
fn workspace_crud_never_deletes_the_last_workspace() {
    let mut session = BrowserSession::default();
    assert!(!session.delete_workspace(0));
    session.add_workspace("Work");
    session.rename_workspace(1, "Studio");
    session.set_workspace_icon(1, "star");
    session.reorder_workspace(1, 0);
    assert_eq!(session.workspace_name(), "Studio");
    session.switch_workspace_one_based(2);
    assert_eq!(
        session.workspaces[session.active_workspace].name,
        "Personal"
    );
    assert!(session.delete_workspace(0));
    assert_eq!(session.workspaces.len(), 1);
}

#[test]
fn pinned_close_unloads_and_reset_restores_pinned_url() {
    let mut session = BrowserSession::default();
    let id = session.open_tab("https://pin.example");
    session.pin_tab(id);
    if let Some(tab) = session.tab_mut(id) {
        tab.url = "https://pin.example/other".into();
    }
    session.close_tab(id);
    assert!(session.tab(id).is_some());
    assert!(session.tab(id).unwrap().sleeping);
    let url = session.reset_pinned_tab(id).unwrap();
    assert_eq!(url, "https://pin.example");
    session.close_tab_force(id);
    assert!(session.tab(id).is_none());
}

#[test]
fn nested_folder_cycle_and_depth_cap() {
    let mut session = BrowserSession::default();
    let mut parent = session.create_folder("L0");
    let root = parent;
    for i in 1..FOLDER_DEPTH_CAP {
        parent = session
            .create_subfolder(parent, format!("L{i}"))
            .expect("within cap");
    }
    assert!(session.create_subfolder(parent, "too-deep").is_none());
    let other = session.create_folder("Other");
    assert!(!session.nest_folder(root, Some(parent)));
    assert!(session.nest_folder(other, Some(root)));
}

#[test]
fn drag_drop_reorders_and_moves_between_zones() {
    let mut session = BrowserSession::default();
    let first = session.tabs[0].id;
    let second = session.open_tab("https://b.example");
    let third = session.open_tab("https://c.example");
    assert!(session.apply_drop(
        third,
        DropTarget::Tab {
            id: first,
            after: false
        }
    ));
    assert_eq!(session.tabs[0].id, third);
    let folder = session.create_folder("Group");
    assert!(session.apply_drop(second, DropTarget::Folder { id: folder }));
    assert_eq!(session.folder_for_tab(second).unwrap().id, folder);
    assert!(session.apply_drop(second, DropTarget::Pinned));
    assert!(session.tab(second).unwrap().pinned);
    assert!(session.apply_drop(second, DropTarget::EssentialsZone));
    assert_eq!(session.essentials.len(), 1);
    session.unload_other_tabs(third);
    assert!(session.tab(first).unwrap().sleeping);
    session.activate(first);
    assert!(!session.tab(first).unwrap().sleeping);
    let _ = TabId(0);
}

#[test]
fn phase8_shell_wires_persistence_autocomplete_and_polish() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let app = std::fs::read_to_string(root.join("shell/src/app.rs")).unwrap();
    let modal = std::fs::read_to_string(root.join("shell/src/omnibar_modal.rs")).unwrap();
    let backend = std::fs::read_to_string(root.join("backend/core/backend.cpp")).unwrap();
    let webkit = std::fs::read_to_string(root.join("backend/engine_wk/real_webkit.cpp")).unwrap();
    assert!(app.contains("ACCEL_BOOKMARK"));
    assert!(app.contains("ACCEL_FIND_NEXT"));
    assert!(app.contains("ACCEL_FIND_PREV"));
    assert!(app.contains("ACCEL_WS_1"));
    assert!(app.contains("toggle_bookmark_active"));
    assert!(app.contains("Bookmarked"));
    assert!(app.contains("should_restore_session"));
    assert!(app.contains("layout_children()"));
    assert!(app.contains("WM_FIND_COUNT"));
    assert!(app.contains("Unload Tab"));
    assert!(app.contains("Reset Pinned Tab"));
    assert!(app.contains("show_workspace_menu"));
    assert!(app.contains("apply_drop"));
    assert!(app.contains("if app.shutdown_done"));
    assert!(app.contains("autocomplete_ui.take()"));
    assert!(app.contains("let skip_crash_banner = self.args.qa_mode && self.args.url.is_some()"));
    assert!(app.contains("if self.args.qa_mode"));
    let overlay = std::fs::read_to_string(root.join("shell/src/compact_overlay.rs")).unwrap();
    let chrome = std::fs::read_to_string(root.join("shell/src/chrome.rs")).unwrap();
    assert!(overlay.contains("apply_backdrop"));
    assert!(overlay.contains("DWMWCP_ROUND"));
    assert!(chrome.contains("rgba(244, 246, 250, 0.92)"));
    assert!(chrome.contains("floating_sidebar_fill"));
    assert!(modal.contains("suggest("));
    assert!(modal.contains("EN_CHANGE") || modal.contains("0x0300"));
    assert!(modal.contains("explicit"));
    assert!(backend.contains("gork_backend_set_find_count_callback"));
    assert!(webkit.contains("engine_notify_find_count"));
    assert!(webkit.contains("WKPageSetPageFindClient(page, nullptr)"));
    assert!(!app.contains("theme marketplace"));
    let uia = std::fs::read_to_string(root.join("shell/src/uia.rs")).unwrap();
    let rename = std::fs::read_to_string(root.join("shell/src/workspace_rename.rs")).unwrap();
    let atomic =
        std::fs::read_to_string(root.join("crates/gork-core-types/src/atomic_fs.rs")).unwrap();
    assert!(uia.contains("WM_OMNIBAR_EDIT_KEY"));
    assert!(app.contains("WM_OMNIBAR_EDIT_KEY"));
    assert!(app.contains("workspace_rename"));
    assert!(rename.contains("rename_workspace") || app.contains("rename_workspace"));
    assert!(app.contains("clear_crash_marker"));
    assert!(atomic.contains("MoveFileExW"));
    assert!(!atomic.contains("remove_file(path)"));
}

#[test]
fn multi_workspace_restore_does_not_collide_new_ids() {
    let dir = temp_dir("gork-phase8-restore-ids");
    let mut session = BrowserSession::default();
    let first = session.open_tab("https://one.example");
    let folder_a = session.create_folder("A");
    session.add_tab_to_folder(folder_a, first);
    session.add_workspace("Work");
    let second = session.open_tab("https://two.example");
    let folder_b = session.create_folder("B");
    let nested = session.create_subfolder(folder_b, "B-child").unwrap();
    session.add_tab_to_folder(nested, second);
    save_session(&dir, &session).unwrap();

    let loaded = load_session(&dir).unwrap();
    let mut restored = BrowserSession::default();
    loaded.apply_to(&mut restored);

    let mut tab_ids = std::collections::HashSet::new();
    let mut folder_ids = std::collections::HashSet::new();
    let mut workspace_ids = std::collections::HashSet::new();
    restored.stash_for_persist();
    for workspace in &restored.workspaces {
        assert!(workspace_ids.insert(workspace.id));
        for tab in &workspace.tabs {
            assert!(tab_ids.insert(tab.id), "duplicate tab id {}", tab.id.0);
        }
        for folder in &workspace.folders {
            assert!(
                folder_ids.insert(folder.id),
                "duplicate folder id {}",
                folder.id
            );
        }
    }

    restored.switch_workspace(0);
    let new_tab = restored.open_tab("https://three.example");
    assert!(tab_ids.insert(new_tab));
    let new_folder = restored.create_folder("C");
    assert!(folder_ids.insert(new_folder));
    restored.add_workspace("Later");
    restored.stash_for_persist();
    let newest = restored.workspaces.last().unwrap();
    assert!(workspace_ids.insert(newest.id));
}

#[test]
fn cyclic_and_overdeep_folders_are_sanitized_on_load() {
    let dir = temp_dir("gork-phase8-cyclic-folders");
    let json = r#"{
      "version": 2,
      "active_workspace_id": 1,
      "workspaces": [{
        "id": 1,
        "name": "Personal",
        "icon": "circle",
        "active_tab_id": 1,
        "tabs": [{"id": 1, "url": "https://cycle.example", "title": "Cycle"}],
        "folders": [
          {"id": 1, "name": "A", "parent_id": 2, "child_folder_ids": [2], "tab_ids": [1]},
          {"id": 2, "name": "B", "parent_id": 1, "child_folder_ids": [1], "tab_ids": []},
          {"id": 3, "name": "D1", "parent_id": null, "child_folder_ids": [4], "tab_ids": []},
          {"id": 4, "name": "D2", "parent_id": 3, "child_folder_ids": [5], "tab_ids": []},
          {"id": 5, "name": "D3", "parent_id": 4, "child_folder_ids": [6], "tab_ids": []},
          {"id": 6, "name": "D4", "parent_id": 5, "child_folder_ids": [7], "tab_ids": []},
          {"id": 7, "name": "D5", "parent_id": 6, "child_folder_ids": [8], "tab_ids": []},
          {"id": 8, "name": "D6", "parent_id": 7, "child_folder_ids": [9], "tab_ids": []},
          {"id": 9, "name": "D7", "parent_id": 8, "child_folder_ids": [], "tab_ids": []}
        ]
      }]
    }"#;
    std::fs::write(dir.join("session.json"), json).unwrap();
    let loaded = load_session(&dir).unwrap();
    let mut restored = BrowserSession::default();
    loaded.apply_to(&mut restored);
    for folder in &restored.folders {
        assert!(restored.folder_depth(folder.id) < FOLDER_DEPTH_CAP);
        if let Some(parent) = folder.parent_id {
            assert_ne!(parent, folder.id);
        }
    }
}

#[test]
fn atomic_write_replaces_existing_file() {
    let dir = temp_dir("gork-phase8-atomic");
    let path = dir.join("session.json");
    gork_core_types::atomic_fs::atomic_write(&path, "one").unwrap();
    gork_core_types::atomic_fs::atomic_write(&path, "two").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "two");
}
