use gork_core_types::layout::{
    split_layout, ChromeLayout, ContentRect, WindowMetrics, SETTINGS_WIDTH_DIP,
};
use gork_core_types::visual::{settings_modal_rect, MODAL_WINDOW_INSET_DIP, SETTINGS_HEIGHT_DIP};
use gork_core_types::BrowserSession;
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

fn parent(width: i32, height: i32) -> ContentRect {
    ContentRect {
        x: 0,
        y: 0,
        width,
        height,
    }
}

#[test]
fn webkit_settings_modal_stays_inside_1024x720_and_legacy_gdi_stays_closed() {
    for (w, h) in [(1024, 720), (960, 660), (1120, 720)] {
        let window = parent(w, h);
        let rect = settings_modal_rect(window);
        assert!(rect.width > 0 && rect.height > 0);
        assert!(rect.width <= SETTINGS_WIDTH_DIP);
        assert!(rect.height <= SETTINGS_HEIGHT_DIP);
        assert!(rect.x >= window.x + MODAL_WINDOW_INSET_DIP);
        assert!(rect.y >= window.y + MODAL_WINDOW_INSET_DIP);
        assert!(rect.right() <= window.right() - MODAL_WINDOW_INSET_DIP);
        assert!(rect.bottom() <= window.bottom() - MODAL_WINDOW_INSET_DIP);
        assert!(rect.x >= window.x);
        assert!(rect.y >= window.y);
        assert!(rect.right() <= window.right());
        assert!(rect.bottom() <= window.bottom());
    }

    let settings = read_repo("shell/src/settings_ui.rs");
    let app = read_repo("shell/src/app.rs");
    let html = read_repo("shell/assets/ui/settings.html");
    let css = read_repo("shell/assets/ui/glass.css");
    assert!(settings.contains("GorkSettingsWindow"));
    assert!(settings.contains("WS_POPUP"));
    assert!(settings.contains("clamp_popup_to_parent"));
    assert!(settings.contains("WM_WINDOWPOSCHANGING"));
    assert!(settings.contains("fill_child_views"));
    assert!(settings.contains("hide_legacy_settings_windows"));
    assert!(settings.contains("DWMWCP_ROUND"));
    assert!(settings.contains("VK_ESCAPE"));
    assert!(!settings.contains("ID_SAVE"));
    assert!(!settings.contains("BS_AUTOCHECKBOX"));
    assert!(app.contains("layout_settings_modal"));
    assert!(app.contains("close_settings_view"));
    assert!(html.contains("Save"));
    assert!(css.contains("overflow: hidden"));
    assert!(css.contains("height: 100%"));
}

#[test]
fn split_view_places_both_engine_views_visible_nonzero_and_non_overlapping() {
    let mut session = BrowserSession::default();
    session.active_tab_mut().expect("tab1").url = "http://127.0.0.1/".into();
    let tab1 = session.active.expect("tab1");
    let tab2 = session.open_tab("http://127.0.0.1/split.html");
    session.toggle_split();
    let pair = session.split.clone().expect("split");
    assert_eq!(pair.left_tab_id, tab2);
    assert_eq!(pair.right_tab_id, tab1);
    assert_eq!(session.visible_tab_ids(), vec![tab2, tab1]);

    let chrome = ChromeLayout::default();
    for (w, h) in [(1024, 720), (960, 660), (1120, 720)] {
        let content = chrome.web_content_rect(WindowMetrics {
            width_dip: w,
            height_dip: h,
        });
        let layout = split_layout(content, 0.5);
        assert!(layout.left.width > 0 && layout.left.height > 0);
        assert!(layout.right.width > 0 && layout.right.height > 0);
        assert!(layout.left.right() <= layout.right.x);
        assert!(layout.left.x >= content.x);
        assert!(layout.right.right() <= content.right());
        assert!(layout.left.y >= content.y);
        assert!(layout.right.bottom() <= content.bottom());
    }

    let app = read_repo("shell/src/app.rs");
    assert!(app.contains("place_view(pair.left_tab_id, split.left, dpi)"));
    assert!(app.contains("place_view(pair.right_tab_id, split.right, dpi)"));
    assert!(app.contains("reveal_split_panes"));
    assert!(app.contains("ShowWindow(hwnd, SW_SHOW)"));
    assert!(
        !app.contains("ShowWindow(hwnd, SW_HIDE);\n                            let _ = ShowWindow(hwnd, SW_SHOW);"),
        "split panes must stay visible"
    );

    let webkit = read_repo("backend/engine_wk/real_webkit.cpp");
    assert!(webkit.contains("GetClientRect(parent, &parent_client)"));
    assert!(webkit.contains("WKViewSetIsInWindow(static_cast<WKViewRef>(wk_view), true)"));
    assert!(
        !webkit.contains("WKViewSetIsInWindow(static_cast<WKViewRef>(wk_view), false)"),
        "split resize must keep the previously visible pane in-window"
    );
    assert!(webkit.contains("WKViewSetIsInWindow(wk_view, true)"));
    assert!(app.contains("self.layout_children();"));
    assert!(app.contains("self.log_split_diagnostics();"));
}
