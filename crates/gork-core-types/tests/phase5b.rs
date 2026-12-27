use gork_core_types::shutdown::{
    may_create_optical_glass, must_release_optical_glass, HwndTeardownPhase,
};
use gork_core_types::visual::{
    chevron_points_left, chevron_segments, light_glass_tint_in_range, omnibar_text_rgb,
    ACTIVE_TAB_ACCENT_H_DIP, ACTIVE_TAB_ACCENT_W_DIP, BRAND_MARK_DIP, LIGHT_GLASS_CARD_ALPHA,
    LIGHT_GLASS_PILL_ALPHA, OMNIBAR_TEXT_DARK_RGB, OMNIBAR_TEXT_LIGHT_RGB,
};

#[test]
fn light_glass_fallback_tint_stays_airy() {
    assert!(light_glass_tint_in_range(LIGHT_GLASS_CARD_ALPHA));
    assert!(light_glass_tint_in_range(LIGHT_GLASS_PILL_ALPHA));
    assert!(!light_glass_tint_in_range(0.90));
    assert!(!light_glass_tint_in_range(0.10));
}

#[test]
fn back_chevron_points_left_and_forward_points_right() {
    assert!(chevron_points_left(true));
    assert!(!chevron_points_left(false));

    let back = chevron_segments(10.0, 10.0, true);
    // Tip of `<` sits to the left of the stem.
    assert!(back[0].2 < back[0].0);
    assert!(back[1].2 > back[1].0);

    let forward = chevron_segments(10.0, 10.0, false);
    // Tip of `>` sits to the right of the stem.
    assert!(forward[0].2 > forward[0].0);
    assert!(forward[1].2 < forward[1].0);
}

#[test]
fn omnibar_text_contrasts_with_light_and_dark_glass() {
    assert_eq!(omnibar_text_rgb(false), OMNIBAR_TEXT_LIGHT_RGB);
    assert_eq!(omnibar_text_rgb(true), OMNIBAR_TEXT_DARK_RGB);
    assert_eq!(OMNIBAR_TEXT_LIGHT_RGB, (0x1A, 0x1D, 0x24));
    assert_eq!(OMNIBAR_TEXT_DARK_RGB, (0xF8, 0xFA, 0xFC));
}

#[test]
fn brand_mark_and_active_tab_accent_keep_locked_dips() {
    assert_eq!(BRAND_MARK_DIP, 18);
    assert_eq!(ACTIVE_TAB_ACCENT_W_DIP, 2.5);
    assert_eq!(ACTIVE_TAB_ACCENT_H_DIP, 16.0);
}

#[test]
fn optical_glass_resources_follow_hwnd_teardown() {
    assert!(may_create_optical_glass(HwndTeardownPhase::Running));
    assert!(!may_create_optical_glass(HwndTeardownPhase::Close));
    assert!(must_release_optical_glass(HwndTeardownPhase::Close));
    assert!(must_release_optical_glass(HwndTeardownPhase::Destroy));
    assert!(must_release_optical_glass(HwndTeardownPhase::NcDestroy));
    assert!(!must_release_optical_glass(HwndTeardownPhase::AfterLoop));
}
