use gork_core_types::layout::{
    ChromeLayout, WindowMetrics, ASK_GORK_ANCHOR_X_DIP, SIDEBAR_EXPANDED_DIP,
};
use gork_core_types::visual::ask_gork_popover_rect;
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

#[test]
fn window_controls_sit_in_the_sidebar_top_left() {
    let app = read_repo("shell/src/app.rs");
    assert!(!app.contains("CaptionPopup"));
    assert!(!std::path::Path::new(&repo_root().join("shell/src/caption_popup.rs")).exists());
    let titlebar = read_repo("shell/src/titlebar.rs");
    assert!(titlebar.contains("HTCLOSE"));
    assert!(titlebar.contains("HTMINBUTTON"));
    assert!(titlebar.contains("HTMAXBUTTON"));
    let chrome = ChromeLayout::default();
    let metrics = WindowMetrics {
        width_dip: 1120,
        height_dip: 720,
    };
    let buttons = chrome.caption_button_rects(metrics);
    assert_eq!(buttons[0].x, 10);
    assert_eq!(buttons[0].y, 8);
    assert!(buttons[2].right() < SIDEBAR_EXPANDED_DIP);
    let nav = chrome.action_pill_rect(metrics);
    assert!(nav.y >= buttons[0].bottom());
}

#[test]
fn split_view_tab1_tab2_navigate_split_keeps_both_panes_live() {
    let mut session = BrowserSession::default();
    session.active_tab_mut().expect("tab1").url = "http://127.0.0.1/".into();
    let tab1 = session.active.expect("tab1");
    let tab2 = session.open_tab("http://127.0.0.1/split.html");
    session.toggle_split();
    let pair = session.split.clone().expect("split");
    assert_eq!(pair.left_tab_id, tab2);
    assert_eq!(pair.right_tab_id, tab1);
    assert_eq!(
        session.tab(pair.left_tab_id).unwrap().url,
        "http://127.0.0.1/split.html"
    );
    assert_eq!(
        session.tab(pair.right_tab_id).unwrap().url,
        "http://127.0.0.1/"
    );

    let app = read_repo("shell/src/app.rs");
    assert!(app.contains("qa-split"));
    assert!(app.contains("left_tab_id"));
    assert!(app.contains("IsWindowVisible"));
    assert!(app.contains("GetWindowRect"));
    assert!(
        !app.contains("ShowWindow(hwnd, SW_HIDE);\n                            let _ = ShowWindow(hwnd, SW_SHOW);"),
        "reveal_split_panes must not hide/show WKView (drops the backing store)"
    );
    assert!(app.contains("Never clip WKView with SetWindowRgn"));

    let webkit = read_repo("backend/engine_wk/real_webkit.cpp");
    assert!(webkit.contains("gork-ui://"));
    assert!(webkit.contains("WKViewSetIsInWindow(static_cast<WKViewRef>(wk_view), true)"));
    assert!(webkit.contains("SetWindowRgn(hwnd, nullptr, TRUE)"));
}

#[test]
fn ask_gork_and_settings_are_webkit_glass_modals() {
    let settings = read_repo("shell/src/settings_ui.rs");
    let ask = read_repo("shell/src/ask_gork.rs");
    let html = read_repo("shell/assets/ui/settings.html");
    let ask_html = read_repo("shell/assets/ui/ask-gork.html");
    let css = read_repo("shell/assets/ui/glass.css");
    assert!(settings.contains("GorkSettingsWindow"));
    assert!(settings.contains("WS_POPUP"));
    assert!(ask.contains("GorkAskGorkDropdown"));
    assert!(html.contains("Zero Telemetry Active"));
    assert!(html.contains("Built-in Adblocker"));
    assert!(html.contains("Glass Clarity"));
    assert!(html.contains("Import Apple Passwords CSV"));
    assert!(html.contains("Clear Saved Passwords"));
    assert!(ask_html.contains("This Page"));
    assert!(ask_html.contains("Sign in to Grok"));
    assert!(css.contains("-webkit-backdrop-filter: blur(12px) saturate(1.6)"));
    assert!(css.contains("-120deg"));
    assert!(css.contains("Segoe UI Variable"));
    let ask_rect = ask_gork_popover_rect(
        gork_core_types::layout::ContentRect {
            x: 0,
            y: 0,
            width: 1120,
            height: 720,
        },
        ChromeLayout::default(),
    );
    assert_eq!(ask_rect.x, ASK_GORK_ANCHOR_X_DIP);
    let license = read_repo("shell/assets/liquidglass/LICENSE");
    assert!(license.contains("MIT License"));
    let chrome = read_repo("shell/src/chrome.rs");
    assert!(chrome.contains("stroke_line(target, cx - 4.5, cy - 4.5, cx + 4.5, cy + 4.5, ink)"));
}

#[test]
fn accent_acrylic_tint_uses_abgr_for_f4f6fa() {
    let titlebar = read_repo("shell/src/titlebar.rs");
    assert!(titlebar.contains("0x66FAF6F4"));
    assert!(!titlebar.contains("gradient_color: 0x66F4F6FA"));
}
