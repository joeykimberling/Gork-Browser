use gork_core_types::layout::{ContentRect, SETTINGS_WIDTH_DIP};
use gork_core_types::visual::{
    settings_modal_button_rects, settings_modal_buttons_overlap, PILL_BUTTON_PRIMARY_FILL_RGB,
    PILL_BUTTON_PRIMARY_TEXT_RGB, PILL_BUTTON_RADIUS_DIP, PILL_BUTTON_SECONDARY_BORDER_RGB,
    PILL_BUTTON_SECONDARY_FILL_RGB, PILL_BUTTON_SECONDARY_TEXT_RGB, PILL_GLASS_ALPHA,
    SETTINGS_HEIGHT_DIP, SIDEBAR_GLASS_ALPHA, SPECULAR_RIM_ALPHA,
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
fn main_hwnd_uses_premultiplied_hwnd_render_target_without_dcomp() {
    let chrome = read_repo("shell/src/chrome.rs");
    assert!(
        chrome.contains("CreateHwndRenderTarget"),
        "chrome must paint main_hwnd with ID2D1HwndRenderTarget"
    );
    assert!(
        chrome.contains("D2D1_ALPHA_MODE_PREMULTIPLIED"),
        "HWND render target must use premultiplied alpha"
    );
    assert!(
        chrome.contains("DXGI_FORMAT_B8G8R8A8_UNORM"),
        "HWND render target must use B8G8R8A8_UNORM"
    );
    assert!(
        !chrome.contains("Compositor::create") && !chrome.contains("CreateTargetForHwnd"),
        "main_hwnd must never attach an IDCompositionTarget"
    );

    let app = read_repo("shell/src/app.rs");
    assert!(
        !app.contains("WS_EX_NOREDIRECTIONBITMAP"),
        "main_hwnd must not use WS_EX_NOREDIRECTIONBITMAP"
    );
    assert!(
        !app.contains("WS_EX_LAYERED"),
        "main_hwnd must not use WS_EX_LAYERED"
    );
    assert!(
        app.contains("hbrBackground: HBRUSH(ptr::null_mut())"),
        "main window class must keep a NULL background brush"
    );
    assert!(app.contains("WM_ERASEBKGND => LRESULT(1)"));
    assert!(app.contains("reveal_split_panes"));

    let webkit = read_repo("backend/engine_wk/real_webkit.cpp");
    assert!(webkit.contains("ShowWindow(hwnd, SW_SHOW)"));
    assert!(webkit.contains("InvalidateRect(hwnd, nullptr, TRUE)"));
}

#[test]
fn acrylic_glass_tokens_and_backdrop_match_phase_5e() {
    assert_eq!(SIDEBAR_GLASS_ALPHA, 0.42);
    assert_eq!(PILL_GLASS_ALPHA, 0.05);
    assert_eq!(SPECULAR_RIM_ALPHA, 0.78);

    let chrome = read_repo("shell/src/chrome.rs");
    assert!(
        chrome.contains("target.Clear(Some(&rgb_u8(0, 0, 0, 0.0)))"),
        "chrome must clear to true transparent alpha"
    );
    assert!(
        chrome.contains("SIDEBAR_GLASS_ALPHA")
            || read_repo("shell/src/theme.rs").contains("SIDEBAR_GLASS_ALPHA"),
        "sidebar fill must use the adaptive glass token"
    );

    let titlebar = read_repo("shell/src/titlebar.rs");
    assert!(titlebar.contains("DWMSBT_TRANSIENTWINDOW"));
    assert!(titlebar.contains("DwmExtendFrameIntoClientArea"));
    assert!(titlebar.contains("cxLeftWidth: -1"));
    assert!(
        titlebar.contains("if applied_hr.is_err()")
            && titlebar.contains("SetWindowCompositionAttribute"),
        "accent-policy Acrylic is only a fallback when DWMWA_SYSTEMBACKDROP_TYPE fails"
    );

    let optical = read_repo("shell/src/optical_glass.rs");
    assert!(
        optical.contains("liquid_verre::Engine::new") || optical.contains("probe_liquid_verre"),
        "liquid-verre-rs hardware DXGI adapter probe must stay intact"
    );
}

#[test]
fn unfocused_omnibar_url_is_single_line_with_ellipsis() {
    let glass = read_repo("shell/src/glass.rs");
    assert!(glass.contains("DWRITE_WORD_WRAPPING_NO_WRAP"));
    assert!(glass.contains("CreateEllipsisTrimmingSign"));
    assert!(glass.contains("DWRITE_TRIMMING_GRANULARITY_CHARACTER"));
    assert!(glass.contains("SetTrimming"));
    let chrome = read_repo("shell/src/chrome.rs");
    assert!(chrome.contains("draw_text_single_line"));
    let app = read_repo("shell/src/app.rs");
    assert!(app.contains("ES_AUTOHSCROLL"));
    assert!(!app.contains("ES_MULTILINE"));
}

#[test]
fn modal_push_buttons_use_modern_owner_drawn_pills() {
    assert_eq!(PILL_BUTTON_RADIUS_DIP, 8);
    assert_eq!(PILL_BUTTON_SECONDARY_FILL_RGB, (0xFF, 0xFF, 0xFF));
    assert_eq!(PILL_BUTTON_SECONDARY_BORDER_RGB, (0xCB, 0xD5, 0xE1));
    assert_eq!(PILL_BUTTON_SECONDARY_TEXT_RGB, (0x18, 0x1C, 0x24));
    assert_eq!(PILL_BUTTON_PRIMARY_FILL_RGB, (0x10, 0xB9, 0x81));
    assert_eq!(PILL_BUTTON_PRIMARY_TEXT_RGB, (0xFF, 0xFF, 0xFF));

    let pills = read_repo("shell/src/pill_button.rs");
    assert!(pills.contains("BS_OWNERDRAW"));
    assert!(pills.contains("RoundRect"));
    assert!(pills.contains("PILL_BUTTON_RADIUS_DIP"));
    assert!(pills.contains("Segoe UI"));

    let ask = read_repo("shell/src/ask_gork.rs");
    assert!(ask.contains("GorkAskGorkDropdown"));
    assert!(ask.contains("WS_POPUP"));
    let settings = read_repo("shell/src/settings_ui.rs");
    assert!(settings.contains("GorkSettingsWindow"));
    assert!(settings.contains("WS_POPUP"));
    let ask_html = read_repo("shell/assets/ui/ask-gork.html");
    assert!(ask_html.contains("Sign in to Grok"));
    let settings_html = read_repo("shell/assets/ui/settings.html");
    assert!(settings_html.contains("Save"));
}

#[test]
fn settings_modal_button_rects_never_overlap() {
    for (w, h) in [
        (SETTINGS_WIDTH_DIP, SETTINGS_HEIGHT_DIP),
        (460, 700),
        (420, 560),
        (400, 520),
    ] {
        let rects = settings_modal_button_rects(w, h);
        assert!(
            !settings_modal_buttons_overlap(rects),
            "Settings buttons overlap at {w}x{h}: {rects:?}"
        );
        assert!(rects.clear_passwords.right() <= w);
        if w >= SETTINGS_WIDTH_DIP {
            assert!(
                rects.clear_passwords.width >= 196,
                "Clear Saved Passwords needs room for the full label at {w}x{h}"
            );
        }
        assert!(rects.save.right() <= w);
        assert!(rects.save.bottom() <= h);
        assert!(rects.clear_passwords.bottom() <= rects.save.y);
    }
    let compact = settings_modal_button_rects(SETTINGS_WIDTH_DIP, SETTINGS_HEIGHT_DIP);
    let gap = compact.save.y - compact.clear_passwords.bottom();
    assert!(
        gap >= 8,
        "Clear Saved Passwords and Save need a visible gap, got {gap}"
    );
}

#[test]
fn settings_button_rects_stay_inside_the_card() {
    let rects = settings_modal_button_rects(SETTINGS_WIDTH_DIP, SETTINGS_HEIGHT_DIP);
    for rect in [
        rects.about,
        rects.refresh,
        rects.import_csv,
        rects.clear_passwords,
        rects.save,
    ] {
        assert!(rect.x >= 0 && rect.y >= 0);
        assert!(rect.right() <= SETTINGS_WIDTH_DIP);
        assert!(rect.bottom() <= SETTINGS_HEIGHT_DIP);
        let _ = ContentRect {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        };
    }
}
