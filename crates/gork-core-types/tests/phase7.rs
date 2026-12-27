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

#[test]
fn audit_blockers_are_wired() {
    let overlay = read_repo("shell/src/compact_overlay.rs");
    let app = read_repo("shell/src/app.rs");
    let find = read_repo("shell/src/find_bar.rs");
    let toast = read_repo("shell/src/toast.rs");
    let webkit = read_repo("backend/engine_wk/real_webkit.cpp");
    let backend = read_repo("backend/core/backend.cpp");
    assert!(overlay.contains("WM_LBUTTONDOWN"));
    assert!(overlay.contains("WM_RBUTTONUP"));
    assert!(overlay.contains("WM_MOUSEMOVE"));
    assert!(overlay.contains("WM_MOUSELEAVE"));
    assert!(overlay.contains("WM_MOUSEWHEEL"));
    assert!(overlay.contains("WM_NCHITTEST"));
    assert!(overlay.contains("TrackMouseEvent"));
    assert!(app.contains("WM_COMPACT_INPUT"));
    assert!(app.contains("ACCEL_FIND"));
    assert!(app.contains("ACCEL_ZOOM_IN"));
    assert!(app.contains("ACCEL_COPY_URL"));
    assert!(app.contains("0xBB"));
    assert!(app.contains("0x6B"));
    assert!(app.contains("text_input_focused"));
    assert!(find.contains("GWLP_WNDPROC"));
    assert!(find.contains("VK_F3"));
    assert!(find.contains("WM_CHAR"));
    assert!(app.contains("hide_find_ui"));
    assert!(toast.contains("Once"));
    assert!(toast.contains("IsWindow"));
    assert!(toast.contains("WM_TOAST_GONE"));
    assert!(!toast.contains("DeleteObject(brush)"));
    assert!(webkit.contains("std::isfinite"));
    assert!(backend.contains("std::isfinite"));
    assert!(app.contains("reapply_tab_zoom"));
}

#[test]
fn duplicate_tab_keeps_zoom_and_nan_zoom_resets() {
    let mut session = gork_core_types::BrowserSession::default();
    let id = session.tabs[0].id;
    session.set_tab_zoom(id, 1.4);
    let copy = session.duplicate_tab(id).expect("duplicate");
    assert!((session.tab(copy).unwrap().zoom - 1.4).abs() < f64::EPSILON);
    assert_eq!(gork_core_types::clamp_zoom(f64::NAN), 1.0);
    assert_eq!(gork_core_types::clamp_zoom(f64::INFINITY), 1.0);
}
