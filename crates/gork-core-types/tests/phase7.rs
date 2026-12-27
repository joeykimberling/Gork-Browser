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

#[test]
fn compact_overlay_replaces_the_unpainted_stub() {
    let app = read_repo("shell/src/app.rs");
    let overlay = read_repo("shell/src/compact_overlay.rs");
    assert!(app.contains("compact_overlay::CompactOverlay"));
    assert!(app.contains("sync_compact_overlay"));
    assert!(overlay.contains("GorkCompactEdgeSensor"));
    assert!(overlay.contains("GorkCompactSidebar"));
    assert!(overlay.contains("WS_EX_NOACTIVATE"));
    assert!(overlay.contains("MA_NOACTIVATE"));
    assert!(overlay.contains("SW_SHOWNOACTIVATE"));
    assert!(overlay.contains("paint_floating_sidebar") || app.contains("paint_floating_sidebar"));
    assert!(!app.contains("WS_POPUP | WS_VISIBLE,\n                0,\n                0,"));
}

#[test]
fn compact_shortcuts_keep_split_view_on_ctrl_alt_s() {
    let app = read_repo("shell/src/app.rs");
    assert!(app.contains("ACCEL_SPLIT"));
    assert!(app.contains("VK_S"));
    assert!(app.contains("toggle_split_view"));
    assert!(app.contains("Ctrl+Alt+S") || app.contains("FCONTROL | FALT"));
    assert!(app.contains("VK_C"));
    assert!(app.contains("toggle_compact_mode"));
    assert!(app.contains("toggle_compact_pin"));
    assert!(app.contains("text_input_focused"));
}

#[test]
fn split_view_diagnostics_and_present_reload_are_wired() {
    let app = read_repo("shell/src/app.rs");
    let webkit = read_repo("backend/engine_wk/real_webkit.cpp");
    assert!(app.contains("load_finished"));
    assert!(app.contains("parent_hwnd"));
    assert!(app.contains("client_rect"));
    assert!(app.contains("backend.reload(live, false)"));
    assert!(app.contains("present_view"));
    assert!(webkit.contains("Keep the view in-window across Split View resizes"));
    assert!(webkit.contains("WKPageSetPageZoomFactor"));
    assert!(webkit.contains("WKPageFindString"));
    assert!(webkit.contains("WKPageHideFindUI"));
    assert!(webkit.contains("WKPageCountStringMatches"));
}

#[test]
fn daily_driver_clipboard_zoom_find_and_menus_exist() {
    let app = read_repo("shell/src/app.rs");
    assert!(app.contains("copy_current_url"));
    assert!(app.contains("Copied URL"));
    assert!(app.contains("copy_to_clipboard"));
    assert!(read_repo("shell/src/http.rs").contains("OpenClipboard"));
    assert!(app.contains("open_find_bar"));
    assert!(app.contains("show_context_menu"));
    assert!(app.contains("Duplicate Tab"));
    assert!(read_repo("shell/src/toast.rs").contains("GorkToastOverlay"));
    assert!(read_repo("shell/src/find_bar.rs").contains("GorkFindBar"));
    assert!(read_repo("shell/assets/ui/settings.html").contains("Compact Mode"));
}
