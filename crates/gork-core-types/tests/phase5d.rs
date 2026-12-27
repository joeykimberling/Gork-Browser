use gork_core_types::visual::{
    contrast_ratio, modal_fill_rgb, primary_ink_rgb, secondary_ink_rgb, INK_PRIMARY_LIGHT_RGB,
    INK_SECONDARY_LIGHT_RGB, MODAL_BORDER_LIGHT_RGB, MODAL_FILL_LIGHT_RGB, PILL_GLASS_ALPHA,
    SIDEBAR_GLASS_ALPHA, SPECULAR_RIM_ALPHA, VIEWPORT_CONTENT_ALPHA,
};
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
fn dcomp_hwnd_target_is_not_topmost() {
    let compositor = read_repo("shell/src/compositor.rs");
    assert!(
        compositor.contains("DCOMP_HWND_TARGET_TOPMOST"),
        "compositor must consult the locked topmost = FALSE token"
    );
    assert!(
        compositor.contains("CreateTargetForHwnd(hwnd, false)")
            || compositor.contains("CreateTargetForHwnd(hwnd, DCOMP_HWND_TARGET_TOPMOST)"),
        "compositor must create the main-window DComp target with topmost = FALSE"
    );
    assert!(
        !compositor.contains("CreateTargetForHwnd(hwnd, true)"),
        "topmost = TRUE covers WebKit2 child HWNDs with the swap chain"
    );
}

#[test]
fn webkit_viewport_stays_fully_transparent_in_the_dcomp_frame() {
    assert_eq!(VIEWPORT_CONTENT_ALPHA, 0.0);
    let chrome = read_repo("shell/src/chrome.rs");
    assert!(
        chrome.contains("VIEWPORT_CONTENT_ALPHA") || chrome.contains("punch_transparent"),
        "chrome must punch the WebKit viewport to alpha 0"
    );
    assert!(
        !chrome.contains("VIEWPORT_BACKDROP_LIGHT_RGB"),
        "opaque white viewport fill covers WebKit2 child HWNDs"
    );
}

#[test]
fn wallpaper_glass_tokens_match_phase_5d_translucency() {
    assert_eq!(SIDEBAR_GLASS_ALPHA, 0.34);
    assert_eq!(PILL_GLASS_ALPHA, 0.52);
    assert_eq!(SPECULAR_RIM_ALPHA, 0.85);
}

#[test]
fn modal_cards_disable_dwm_glass_and_keep_aaa_contrast() {
    assert_eq!(MODAL_FILL_LIGHT_RGB, (0xF4, 0xF7, 0xFC));
    assert_eq!(MODAL_BORDER_LIGHT_RGB, (0xCB, 0xD5, 0xE1));
    assert_eq!(primary_ink_rgb(false), INK_PRIMARY_LIGHT_RGB);
    assert_eq!(secondary_ink_rgb(false), INK_SECONDARY_LIGHT_RGB);
    let fill = modal_fill_rgb(false);
    let primary = contrast_ratio(INK_PRIMARY_LIGHT_RGB, fill);
    let secondary = contrast_ratio(INK_SECONDARY_LIGHT_RGB, fill);
    assert!(primary >= 7.0, "modal primary contrast {primary}");
    assert!(secondary >= 7.0, "modal secondary contrast {secondary}");

    let modal = read_repo("shell/src/modal.rs");
    assert!(
        !modal.contains("DwmExtendFrameIntoClientArea") && !modal.contains("apply_backdrop("),
        "Ask Gork / Settings / Passwords must not extend DWM glass into GDI client area"
    );
    let titlebar = read_repo("shell/src/titlebar.rs");
    assert!(
        titlebar.contains("apply_modal_chrome"),
        "modal popups need a glass-disabled chrome path"
    );
    assert!(
        titlebar.contains("MODAL_EXTEND_DWM_GLASS"),
        "modal chrome must lock DWM glass extension off"
    );
}

#[test]
fn omnibar_edit_is_single_line_with_autohscroll() {
    let app = read_repo("shell/src/app.rs");
    assert!(
        app.contains("ES_AUTOHSCROLL"),
        "omnibar EDIT must set ES_AUTOHSCROLL so URLs never wrap"
    );
    assert!(
        !app.contains("ES_MULTILINE"),
        "omnibar EDIT must stay single-line"
    );
}

#[test]
fn main_window_skips_gdi_redirection_bitmap() {
    let app = read_repo("shell/src/app.rs");
    assert!(
        app.contains("hbrBackground: HBRUSH(std::ptr::null_mut())")
            || app.contains("hbrBackground: HBRUSH(ptr::null_mut())"),
        "main window class must register a NULL background brush"
    );
    assert!(
        app.contains("WS_EX_NOREDIRECTIONBITMAP"),
        "main HWND must use WS_EX_NOREDIRECTIONBITMAP for wallpaper bleed-through"
    );
    assert!(
        app.contains("WM_ERASEBKGND => LRESULT(1)"),
        "WM_ERASEBKGND must return 1 without painting a GDI brush"
    );
    assert!(app.contains("WS_CLIPCHILDREN"));
}
