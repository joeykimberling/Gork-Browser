use gork_core_types::layout::{split_layout, WindowMetrics, SETTINGS_WIDTH_DIP};
use gork_core_types::visual::{
    settings_modal_button_rects, settings_modal_buttons_overlap,
    SETTINGS_CLEAR_PASSWORDS_MIN_WIDTH_DIP, SETTINGS_HEIGHT_DIP,
};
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
fn split_view_keeps_distinct_visible_non_overlapping_panes() {
    let mut session = BrowserSession::default();
    session.open_tab("http://127.0.0.1/split.html");
    session.toggle_split();
    let split = session.split.clone().expect("split pair");
    assert_ne!(split.left_tab_id, split.right_tab_id);
    assert_eq!(
        session.visible_tab_ids(),
        vec![split.left_tab_id, split.right_tab_id]
    );

    for (w, h) in [(1120, 720), (1024, 768), (960, 660), (800, 600)] {
        let content = session.chrome.web_content_rect(WindowMetrics {
            width_dip: w,
            height_dip: h,
        });
        let layout = split_layout(content, split.ratio);
        assert!(layout.left.width > 0 && layout.left.height > 0);
        assert!(layout.right.width > 0 && layout.right.height > 0);
        assert!(layout.left.right() <= layout.divider.x);
        assert!(layout.divider.right() <= layout.right.x);
        assert!(layout.left.x + layout.left.width <= layout.right.x);
    }

    assert!(session.activate(split.right_tab_id));
    assert!(
        session.is_split(),
        "activating the sibling pane must keep Split View"
    );
    assert_eq!(
        session.visible_tab_ids(),
        vec![split.left_tab_id, split.right_tab_id]
    );
    session.set_split_ratio(0.35);
    let content = session.chrome.web_content_rect(WindowMetrics {
        width_dip: 960,
        height_dip: 660,
    });
    let resized = split_layout(content, session.split.as_ref().unwrap().ratio);
    assert!(resized.left.width > 0 && resized.right.width > 0);
    assert!(resized.left.right() <= resized.right.x);
}

#[test]
fn split_view_native_path_presents_both_webkit_hwnds() {
    let app = read_repo("shell/src/app.rs");
    assert!(app.contains("place_view(pair.left_tab_id, split.left, dpi)"));
    assert!(app.contains("place_view(pair.right_tab_id, split.right, dpi)"));
    assert!(app.contains("reveal_split_panes"));
    assert!(app.contains("SWP_NOZORDER | SWP_SHOWWINDOW"));
    assert!(app.contains("UpdateWindow"));
    assert!(app.contains("WS_CLIPCHILDREN"));
    assert!(
        app.contains("if visible.contains(id)") && app.contains("Self::show_view_hwnd(*view)"),
        "visible split panes must be shown, not only non-visible tabs hidden"
    );

    let webkit = read_repo("backend/engine_wk/real_webkit.cpp");
    assert!(webkit.contains("WKViewSetIsInWindow(wk_view, true)"));
    assert!(webkit.contains("WKViewSetIsInWindow(static_cast<WKViewRef>(wk_view), true)"));
    assert!(webkit.contains("WKViewSetIsInWindow(wk_view, false)"));
    assert!(webkit.contains("Keep the view in-window across Split View resizes"));
    assert!(webkit.contains("SWP_NOZORDER | SWP_SHOWWINDOW"));
    assert!(webkit.contains("ShowWindow(hwnd, SW_SHOW)"));
    assert!(webkit.contains("InvalidateRect(hwnd, nullptr, TRUE)"));
    assert!(webkit.contains("UpdateWindow(hwnd)"));

    let stub = read_repo("backend/engine_wk/stub_webkit.cpp");
    assert!(stub.contains("SWP_NOZORDER | SWP_SHOWWINDOW"));
    assert!(stub.contains("UpdateWindow"));
}

#[test]
fn settings_clear_saved_passwords_fits_the_full_label() {
    let rects = settings_modal_button_rects(SETTINGS_WIDTH_DIP, SETTINGS_HEIGHT_DIP);
    assert!(!settings_modal_buttons_overlap(rects));
    assert!(
        rects.clear_passwords.width >= SETTINGS_CLEAR_PASSWORDS_MIN_WIDTH_DIP,
        "Clear Saved Passwords width {} is too narrow for the full label",
        rects.clear_passwords.width
    );
    assert!(rects.clear_passwords.right() <= SETTINGS_WIDTH_DIP - 16);
    assert!(rects.import_csv.right() + 8 <= rects.clear_passwords.x);
    assert!(rects.clear_passwords.bottom() <= rects.save.y);
}

#[test]
fn acrylic_glass_chain_stays_intact_on_main_hwnd() {
    let app = read_repo("shell/src/app.rs");
    assert!(app.contains("hbrBackground: HBRUSH(ptr::null_mut())"));
    assert!(app.contains("WM_ERASEBKGND => LRESULT(1)"));
    assert!(app.contains("WS_CLIPCHILDREN"));
    assert!(app.contains("WS_OVERLAPPEDWINDOW"));
    assert!(app.contains("WS_CAPTION"));
    assert!(app.contains("MAIN_WINDOW_STYLE"));
    assert!(
        !app.contains("WS_POPUP\n                | WS_THICKFRAME"),
        "main_hwnd must not be created as WS_POPUP"
    );

    let chrome = read_repo("shell/src/chrome.rs");
    assert!(chrome.contains("CreateHwndRenderTarget"));
    assert!(chrome.contains("DXGI_FORMAT_B8G8R8A8_UNORM"));
    assert!(chrome.contains("D2D1_ALPHA_MODE_PREMULTIPLIED"));
    assert!(chrome.contains("target.Clear(Some(&rgb_u8(0, 0, 0, 0.0)))"));
    assert!(
        chrome.contains("SIDEBAR_GLASS_ALPHA")
            || read_repo("shell/src/theme.rs").contains("SIDEBAR_GLASS_ALPHA")
    );
    assert!(!chrome.contains("CreateTargetForHwnd"));

    let titlebar = read_repo("shell/src/titlebar.rs");
    assert!(titlebar.contains("DWMSBT_TRANSIENTWINDOW"));
    assert!(titlebar.contains("DwmExtendFrameIntoClientArea"));
    assert!(titlebar.contains("cxLeftWidth: -1"));
    assert!(titlebar.contains("EnableTransparency"));
    assert!(titlebar.contains("HRESULT=0x"));
    assert!(titlebar.contains("if applied_hr.is_err()"));
    assert!(titlebar.contains("ACCENT_ENABLE_ACRYLICBLURBEHIND"));
    assert!(titlebar.contains("return LRESULT(0)"));
    assert!(titlebar.contains("IsZoomed"));
    assert!(titlebar.contains("DWMWCP_ROUND"));
    assert!(
        titlebar.contains("WM_NCHITTEST") || read_repo("shell/src/app.rs").contains("WM_NCHITTEST")
    );

    let glass = read_repo("shell/src/glass.rs");
    assert!(!glass.contains("SetWindowCompositionAttribute"));
}
