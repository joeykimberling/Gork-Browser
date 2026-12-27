use gork_core_types::layout::{
    split_layout, ChromeLayout, WindowMetrics, ASK_GORK_ANCHOR_X_DIP, CAPTION_CAPSULE_HEIGHT_DIP,
    CAPTION_CAPSULE_WIDTH_DIP, ESSENTIAL_TILE_H_DIP, ESSENTIAL_TILE_W_DIP, GLASS_RIM_DIP,
    SIDEBAR_EXPANDED_DIP, SIDEBAR_MAX_DIP, SIDEBAR_MIN_DIP, VIEWPORT_HEADER_DIP,
    ZEN_ELEMENT_SEPARATION_DIP,
};
use gork_core_types::settings::{AppearanceMode, BrowserSettings};
use gork_core_types::visual::{
    ask_gork_popover_rect, split_layout_is_usable, BRAND_ACCENT_LIGHT_RGB, DARK_GLASS_TINT_ALPHA,
    INK_PRIMARY_DARK_RGB, INK_PRIMARY_LIGHT_RGB, LIGHT_GLASS_TINT_RGB, SIDEBAR_GLASS_ALPHA,
};
use gork_core_types::{BrowserSession, TabId};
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
fn zen_v4_geometry_kills_the_grey_header_and_uses_a_four_dip_bezel() {
    assert_eq!(ZEN_ELEMENT_SEPARATION_DIP, 4);
    assert_eq!(GLASS_RIM_DIP, 4);
    assert_eq!(VIEWPORT_HEADER_DIP, 0);
    assert_eq!(SIDEBAR_EXPANDED_DIP, 214);
    assert_eq!(SIDEBAR_MIN_DIP, 184);
    assert_eq!(SIDEBAR_MAX_DIP, 260);
    assert_eq!(ESSENTIAL_TILE_W_DIP, 60);
    assert_eq!(ESSENTIAL_TILE_H_DIP, 40);
    assert_eq!(CAPTION_CAPSULE_WIDTH_DIP, 74);
    assert_eq!(CAPTION_CAPSULE_HEIGHT_DIP, 24);

    let chrome = ChromeLayout::default();
    let metrics = WindowMetrics {
        width_dip: 1120,
        height_dip: 720,
    };
    let viewport = chrome.web_content_rect(metrics);
    assert_eq!(viewport.y, 4);
    assert_eq!(viewport.right(), 1120 - 4);
    assert_eq!(viewport.bottom(), 720 - 4);
    assert_eq!(
        viewport.x,
        SIDEBAR_EXPANDED_DIP + ZEN_ELEMENT_SEPARATION_DIP
    );

    let buttons = chrome.caption_button_rects(metrics);
    assert_eq!(buttons[0].x, 10);
    assert_eq!(buttons[0].y, 8);
    assert!(buttons[0].right() <= SIDEBAR_EXPANDED_DIP);
    assert!(buttons[2].right() <= SIDEBAR_EXPANDED_DIP);
}

#[test]
fn adaptive_liquid_glass_tokens_match_v4() {
    assert_eq!(SIDEBAR_GLASS_ALPHA, 0.42);
    assert_eq!(LIGHT_GLASS_TINT_RGB, (0xF4, 0xF6, 0xFA));
    assert_eq!(DARK_GLASS_TINT_ALPHA, 0.52);
    assert_eq!(INK_PRIMARY_LIGHT_RGB, (0x15, 0x14, 0x1A));
    assert_eq!(INK_PRIMARY_DARK_RGB, (0xF7, 0xF6, 0xFB));
    assert_eq!(BRAND_ACCENT_LIGHT_RGB, (0x0E, 0xA8, 0x58));
    assert_eq!(
        BrowserSettings::default().appearance,
        AppearanceMode::System
    );
}

#[test]
fn ask_gork_anchors_beside_the_214_dip_sidebar() {
    let chrome = ChromeLayout::default();
    let parent = gork_core_types::layout::ContentRect {
        x: 0,
        y: 0,
        width: 1120,
        height: 720,
    };
    let ask = ask_gork_popover_rect(parent, chrome);
    assert_eq!(ask.x, ASK_GORK_ANCHOR_X_DIP);
}

#[test]
fn split_view_open_navigate_resize_activate_keeps_distinct_panes() {
    let mut session = BrowserSession::default();
    session.active_tab_mut().expect("first tab").url = "http://127.0.0.1/".into();
    session.active_tab_mut().expect("first tab").title = "Gork Browser Showcase".into();
    let showcase = session.active.expect("showcase tab");
    let split_tab = session.open_tab("http://127.0.0.1/split.html");
    session.tab_mut(split_tab).unwrap().title = "Gork Split Pane".into();
    assert_eq!(session.active, Some(split_tab));

    session.toggle_split();
    let pair = session.split.clone().expect("split pair");
    assert_eq!(pair.left_tab_id, split_tab);
    assert_eq!(pair.right_tab_id, showcase);
    assert_ne!(pair.left_tab_id, pair.right_tab_id);
    assert_eq!(
        session.tab(pair.left_tab_id).unwrap().url,
        "http://127.0.0.1/split.html"
    );
    assert_eq!(
        session.tab(pair.right_tab_id).unwrap().url,
        "http://127.0.0.1/"
    );
    assert_eq!(
        session.visible_tab_ids(),
        vec![pair.left_tab_id, pair.right_tab_id]
    );

    for (w, h) in [(1120, 720), (1024, 720), (960, 660), (800, 600)] {
        let content = session.chrome.web_content_rect(WindowMetrics {
            width_dip: w,
            height_dip: h,
        });
        assert!(split_layout_is_usable(content, 0.5));
        let layout = split_layout(content, 0.5);
        assert!(layout.left.width > 0 && layout.right.width > 0);
        assert_eq!(layout.divider.width, 6);
        assert!(layout.left.right() <= layout.right.x);
    }

    session.set_split_ratio(0.35);
    let resized = split_layout(
        session.chrome.web_content_rect(WindowMetrics {
            width_dip: 1024,
            height_dip: 720,
        }),
        session.split.as_ref().unwrap().ratio,
    );
    assert!(resized.left.width > 0 && resized.right.width > 0);

    assert!(session.activate(showcase));
    assert!(session.is_split());
    assert_eq!(session.active, Some(showcase));
    assert_eq!(
        session.visible_tab_ids(),
        vec![pair.left_tab_id, pair.right_tab_id]
    );
    assert!(session.focus_split_pane(gork_core_types::SplitPane::Left));
    assert_eq!(session.active, Some(split_tab));
    let _ = TabId(0);
}

#[test]
fn native_split_path_presents_both_webkit_hwnds_after_resize() {
    let app = read_repo("shell/src/app.rs");
    assert!(app.contains("place_view(pair.left_tab_id, split.left, dpi)"));
    assert!(app.contains("place_view(pair.right_tab_id, split.right, dpi)"));
    assert!(app.contains("SetWindowRgn(hwnd, HRGN::default(), true)"));
    assert!(app.contains("SWP_FRAMECHANGED"));
    assert!(app.contains("WM_NCACTIVATE"));
    assert!(app.contains("WM_NCPAINT"));
    assert!(app.contains("SetForegroundWindow(hwnd)"));
    assert!(app.contains("handle_ncactivate"));
    let titlebar_activate = read_repo("shell/src/titlebar.rs");
    assert!(titlebar_activate.contains("LPARAM(-1)"));
    assert!(titlebar_activate.contains("windows_server_sku"));
    assert!(titlebar_activate.contains("0x66FAF6F4"));
    assert!(app.contains("ShowWindow(hwnd, SW_HIDE)"));
    assert!(app.contains("reveal_split_panes"));

    let webkit = read_repo("backend/engine_wk/real_webkit.cpp");
    assert!(webkit.contains("SetWindowRgn(hwnd, nullptr, TRUE)"));
    assert!(webkit.contains("WKViewSetIsInWindow(wk_view, true)"));
    assert!(webkit.contains("SendMessageW(hwnd, WM_SIZE"));
    assert!(webkit.contains("SWP_FRAMECHANGED"));

    let titlebar = read_repo("shell/src/titlebar.rs");
    assert!(titlebar.contains("info.rcWork"));
    assert!(titlebar.contains("return LRESULT(0)"));
}
