//! Phase 5b Liquid Glass visual tokens. Platform-independent so Linux tests
//! can lock the light, airy fallback look used on headless CI runners.

/// Minimum luminous white tint for the headless / software-GPU glass fallback.
pub const LIGHT_GLASS_TINT_MIN: f32 = 0.22;
/// Maximum luminous white tint for the headless / software-GPU glass fallback.
pub const LIGHT_GLASS_TINT_MAX: f32 = 0.32;
/// Default card tint used when optical capture is unavailable.
pub const LIGHT_GLASS_CARD_ALPHA: f32 = 0.28;
/// Default pill / omnibar tint on light glass.
pub const LIGHT_GLASS_PILL_ALPHA: f32 = 0.30;
/// Soft floating shadow alpha under glass cards.
pub const LIGHT_GLASS_SHADOW_ALPHA: f32 = 0.10;

/// Light-mode omnibar / body text (`#1A1D24`).
pub const OMNIBAR_TEXT_LIGHT_RGB: (u8, u8, u8) = (0x1A, 0x1D, 0x24);
/// Dark-mode omnibar / body text (`#F8FAFC`).
pub const OMNIBAR_TEXT_DARK_RGB: (u8, u8, u8) = (0xF8, 0xFA, 0xFC);

/// Active-tab accent bar width in DIP.
pub const ACTIVE_TAB_ACCENT_W_DIP: f32 = 2.5;
/// Active-tab accent bar height in DIP.
pub const ACTIVE_TAB_ACCENT_H_DIP: f32 = 16.0;
/// Gork emerald (`#10CE6A`).
pub const ACCENT_EMERALD_RGB: (u8, u8, u8) = (0x10, 0xCE, 0x6A);

/// Brand mark is always square.
pub const BRAND_MARK_DIP: i32 = 18;
/// Essentials vector icon size.
pub const ESSENTIAL_ICON_DIP: i32 = 28;
/// Split-view divider width.
pub const SPLIT_DIVIDER_GLASS_DIP: i32 = 6;
/// Active split-pane top indicator.
pub const SPLIT_ACTIVE_INDICATOR_DIP: i32 = 2;
/// Modal corner radius.
pub const MODAL_GLASS_RADIUS_DIP: i32 = 14;

/// Back chevron points left (`<`); forward chevron points right (`>`).
pub fn chevron_points_left(is_back: bool) -> bool {
    is_back
}

/// Two stroke segments for a navigation chevron, in local pixels around `(cx, cy)`.
pub fn chevron_segments(cx: f32, cy: f32, pointing_left: bool) -> [(f32, f32, f32, f32); 2] {
    let dir = if pointing_left { -1.0 } else { 1.0 };
    [
        (cx - 3.0 * dir, cy - 5.5, cx + 3.5 * dir, cy),
        (cx + 3.5 * dir, cy, cx - 3.0 * dir, cy + 5.5),
    ]
}

pub fn omnibar_text_rgb(dark: bool) -> (u8, u8, u8) {
    if dark {
        OMNIBAR_TEXT_DARK_RGB
    } else {
        OMNIBAR_TEXT_LIGHT_RGB
    }
}

pub fn light_glass_tint_in_range(alpha: f32) -> bool {
    (LIGHT_GLASS_TINT_MIN..=LIGHT_GLASS_TINT_MAX).contains(&alpha)
}
