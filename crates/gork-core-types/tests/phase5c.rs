use gork_core_types::layout::{
    split_layout, ChromeLayout, ContentRect, WindowMetrics, ASK_GORK_WIDTH_DIP, SETTINGS_WIDTH_DIP,
};
use gork_core_types::visual::{
    ask_gork_popover_rect, contrast_ratio, modal_fill_rgb, omnibar_fill_rgb,
    opaque_fallback_allowed, passwords_popover_rect, primary_ink_rgb, settings_modal_rect,
    split_layout_is_usable, split_pane_visibility, INK_PRIMARY_DARK_RGB, INK_PRIMARY_LIGHT_RGB,
    LIGHT_GLASS_CARD_ALPHA, LIGHT_GLASS_PILL_WALLPAPER_ALPHA, LIGHT_GLASS_SPECULAR_ALPHA,
    MODAL_FILL_LIGHT_ALPHA,
};
use gork_core_types::BrowserSession;

fn parent(width: i32, height: i32) -> ContentRect {
    ContentRect {
        x: 32,
        y: 30,
        width,
        height,
    }
}

#[test]
fn primary_ink_meets_wcag_aaa_on_omnibar_and_modal_fills() {
    let light_omnibar = contrast_ratio(INK_PRIMARY_LIGHT_RGB, omnibar_fill_rgb(false));
    let dark_omnibar = contrast_ratio(INK_PRIMARY_DARK_RGB, omnibar_fill_rgb(true));
    let light_modal = contrast_ratio(INK_PRIMARY_LIGHT_RGB, modal_fill_rgb(false));
    let dark_modal = contrast_ratio(INK_PRIMARY_DARK_RGB, modal_fill_rgb(true));
    assert!(
        light_omnibar >= 7.0,
        "light omnibar contrast {light_omnibar}"
    );
    assert!(dark_omnibar >= 7.0, "dark omnibar contrast {dark_omnibar}");
    assert!(light_modal >= 7.0, "light modal contrast {light_modal}");
    assert!(dark_modal >= 7.0, "dark modal contrast {dark_modal}");
    assert_eq!(primary_ink_rgb(false), INK_PRIMARY_LIGHT_RGB);
    assert_eq!(primary_ink_rgb(true), INK_PRIMARY_DARK_RGB);
}

#[test]
fn settings_modal_stays_inside_compact_parent_windows() {
    for (w, h) in [(1024, 768), (1024, 720), (1044, 720), (960, 660)] {
        let window = parent(w, h);
        let rect = settings_modal_rect(window);
        assert!(rect.width > 0 && rect.height > 0);
        assert!(rect.width <= SETTINGS_WIDTH_DIP);
        assert!(rect.x >= window.x);
        assert!(rect.y >= window.y);
        assert!(rect.right() <= window.right());
        assert!(rect.bottom() <= window.bottom());
    }
}

#[test]
fn ask_gork_and_passwords_sit_below_the_omnibar_inside_the_parent() {
    let chrome = ChromeLayout::default();
    for (w, h) in [(1024, 768), (1044, 720), (960, 660)] {
        let window = parent(w, h);
        let metrics = WindowMetrics {
            width_dip: w,
            height_dip: h,
        };
        let omnibar = chrome.omnibar_rect(metrics);
        let ask = ask_gork_popover_rect(window, chrome);
        let passwords = passwords_popover_rect(window, chrome, 88);
        assert!(ask.y >= window.y + omnibar.bottom());
        assert!(passwords.y >= window.y + omnibar.bottom());
        assert!(ask.right() <= window.right());
        assert!(ask.bottom() <= window.bottom());
        assert!(passwords.right() <= window.right());
        assert!(passwords.bottom() <= window.bottom());
        assert!(ask.width <= ASK_GORK_WIDTH_DIP);
        assert!(ask.y > window.y + omnibar.y);
    }
}

#[test]
fn wallpaper_glass_tokens_stay_translucent_and_skip_opaque_fallback_when_dwm_is_on() {
    assert_eq!(LIGHT_GLASS_CARD_ALPHA, 0.28);
    assert_eq!(LIGHT_GLASS_PILL_WALLPAPER_ALPHA, 0.45);
    assert_eq!(LIGHT_GLASS_SPECULAR_ALPHA, 0.75);
    assert_eq!(MODAL_FILL_LIGHT_ALPHA, 1.0);
    assert!(!opaque_fallback_allowed(true));
    assert!(opaque_fallback_allowed(false));
}

#[test]
fn split_view_layout_keeps_both_panes_visible_and_awake() {
    let session = BrowserSession::default();
    for (w, h) in [(1120, 720), (1024, 768), (1044, 720), (960, 660)] {
        let content = session.chrome.web_content_rect(WindowMetrics {
            width_dip: w,
            height_dip: h,
        });
        assert!(split_layout_is_usable(content, 0.5));
        let layout = split_layout(content, 0.5);
        assert!(layout.left.width > 0 && layout.right.width > 0);
        assert!(layout.left.right() <= layout.right.x);
    }
    let vis = split_pane_visibility(true);
    assert!(vis.left_visible && vis.right_visible);
    assert!(!vis.left_sleeping && !vis.right_sleeping);
}
