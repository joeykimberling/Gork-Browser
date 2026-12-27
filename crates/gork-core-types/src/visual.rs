//! Phase 5b/5c/5d Liquid Glass visual tokens. Platform-independent so Linux tests
//! can lock contrast, translucency, modal framing, and split-pane visibility.

use crate::layout::{
    split_layout, ChromeLayout, ContentRect, WindowMetrics, ASK_GORK_WIDTH_DIP,
    PASSWORDS_WIDTH_DIP, SETTINGS_WIDTH_DIP,
};

/// Minimum luminous white tint for the headless / software-GPU glass fallback.
pub const LIGHT_GLASS_TINT_MIN: f32 = 0.22;
/// Maximum luminous white tint for the headless / software-GPU glass fallback.
pub const LIGHT_GLASS_TINT_MAX: f32 = 0.32;
/// Default card tint used when optical capture is unavailable.
pub const LIGHT_GLASS_CARD_ALPHA: f32 = 0.28;
/// Default pill / omnibar tint on light glass.
pub const LIGHT_GLASS_PILL_ALPHA: f32 = 0.30;
/// Airy pill / essentials / active-tab fill over wallpaper (`rgba(255,255,255,0.45)`).
pub const LIGHT_GLASS_PILL_WALLPAPER_ALPHA: f32 = 0.45;
/// Crisp specular rim on light glass (`rgba(255,255,255,0.75)`).
pub const LIGHT_GLASS_SPECULAR_ALPHA: f32 = 0.75;

/// Phase 6 light adaptive glass tint (`rgba(244, 246, 250, 0.42)`).
pub const SIDEBAR_GLASS_ALPHA: f32 = 0.42;
/// Phase 6 omnibar / essentials tile fill on light glass (`rgba(0, 0, 0, 0.05)`).
pub const PILL_GLASS_ALPHA: f32 = 0.05;
/// Phase 6 specular rim highlight.
pub const SPECULAR_RIM_ALPHA: f32 = 0.78;
/// Light adaptive glass RGB (`#F4F6FA`).
pub const LIGHT_GLASS_TINT_RGB: (u8, u8, u8) = (0xF4, 0xF6, 0xFA);
/// Dark adaptive glass RGB (`#12161C`) at 52% opacity.
pub const DARK_GLASS_TINT_RGB: (u8, u8, u8) = (0x12, 0x16, 0x1C);
pub const DARK_GLASS_TINT_ALPHA: f32 = 0.52;
pub const LIGHT_HOVER_PILL_ALPHA: f32 = 0.09;
pub const DARK_HOVER_PILL_ALPHA: f32 = 0.145;
pub const LIGHT_TILE_FILL_ALPHA: f32 = 0.05;
pub const LIGHT_TILE_HOVER_ALPHA: f32 = 0.09;
pub const DARK_TILE_FILL_ALPHA: f32 = 0.08;
pub const DARK_TILE_HOVER_ALPHA: f32 = 0.14;
pub const LIGHT_ACTIVE_TAB_ALPHA: f32 = 0.72;
pub const DARK_ACTIVE_TAB_ALPHA: f32 = 0.15;
pub const LIGHT_HAIRLINE_ALPHA: f32 = 0.08;
pub const DARK_HAIRLINE_ALPHA: f32 = 0.10;
pub const LIGHT_PRIMARY_TEXT_ALPHA: f32 = 0.95;
pub const DARK_PRIMARY_TEXT_ALPHA: f32 = 0.95;
pub const LIGHT_SECONDARY_TEXT_ALPHA: f32 = 0.58;
pub const DARK_SECONDARY_TEXT_ALPHA: f32 = 0.62;
pub const SPECULAR_LIGHT_ANGLE_DEG: f32 = -120.0;
pub const CAPTION_IDLE_OPACITY: f32 = 0.55;
pub const CAPTION_HOVER_OPACITY: f32 = 1.0;
pub const BRAND_ACCENT_LIGHT_RGB: (u8, u8, u8) = (0x0E, 0xA8, 0x58);
pub const BRAND_ACCENT_LIGHT_BRIGHT_RGB: (u8, u8, u8) = (0x10, 0xCE, 0x6A);
pub const BRAND_ACCENT_DARK_RGB: (u8, u8, u8) = (0x10, 0xCE, 0x6A);
pub const BRAND_ACCENT_DARK_BRIGHT_RGB: (u8, u8, u8) = (0x2E, 0xE8, 0x85);
/// Main HWND paints with `ID2D1HwndRenderTarget`, never an `IDCompositionTarget`.
pub const MAIN_WINDOW_HWND_RENDER_TARGET: bool = true;
/// DirectComposition is never attached to `main_hwnd`.
pub const MAIN_WINDOW_DCOMP_TARGET: bool = false;
/// DirectComposition HWND target sits under child HWNDs (`topmost = FALSE`).
pub const DCOMP_HWND_TARGET_TOPMOST: bool = false;
/// WebKit2 content viewport is punched fully transparent when a DComp frame exists.
pub const VIEWPORT_CONTENT_ALPHA: f32 = 0.0;
/// Main window class uses a NULL background brush.
pub const MAIN_WINDOW_HBRBACKGROUND_NULL: bool = true;
/// Main HWND is never created with `WS_EX_NOREDIRECTIONBITMAP`.
pub const MAIN_WINDOW_NOREDIRECTIONBITMAP: bool = false;
/// Main HWND is never created with `WS_EX_LAYERED`.
pub const MAIN_WINDOW_LAYERED: bool = false;
/// HWND render target uses premultiplied BGRA so DWM Acrylic can show through.
pub const MAIN_WINDOW_PREMULTIPLIED_ALPHA: bool = true;
/// Omnibar `EDIT` uses `ES_AUTOHSCROLL`.
pub const OMNIBAR_EDIT_AUTOHSCROLL: bool = true;
/// Omnibar `EDIT` is single-line (`ES_MULTILINE` is never set).
pub const OMNIBAR_EDIT_MULTILINE: bool = false;
/// Unfocused omnibar URL never wraps (`DWRITE_WORD_WRAPPING_NO_WRAP`).
pub const OMNIBAR_URL_NO_WRAP: bool = true;
/// Unfocused omnibar URL uses character-granularity ellipsis trimming.
pub const OMNIBAR_URL_ELLIPSIS_TRIM: bool = true;
/// Ask Gork / Settings / Passwords never extend DWM glass into the GDI client area.
pub const MODAL_EXTEND_DWM_GLASS: bool = false;
/// Soft floating shadow alpha under glass cards.
pub const LIGHT_GLASS_SHADOW_ALPHA: f32 = 0.10;
/// Soft dark sidebar tint used in dark mode over wallpaper.
pub const DARK_GLASS_CARD_ALPHA: f32 = 0.52;

/// Light-mode primary ink (`#15141A`).
pub const INK_PRIMARY_LIGHT_RGB: (u8, u8, u8) = (0x15, 0x14, 0x1A);
/// Light-mode secondary ink (`rgba(21, 20, 26, 0.58)` over glass).
pub const INK_SECONDARY_LIGHT_RGB: (u8, u8, u8) = (0x15, 0x14, 0x1A);
/// Dark-mode primary ink (`#F7F6FB`).
pub const INK_PRIMARY_DARK_RGB: (u8, u8, u8) = (0xF7, 0xF6, 0xFB);
/// Dark-mode secondary ink (`rgba(247, 246, 251, 0.62)`).
pub const INK_SECONDARY_DARK_RGB: (u8, u8, u8) = (0xF7, 0xF6, 0xFB);

/// Light-mode omnibar / body text. Phase 5c locks this to `#181C24`.
pub const OMNIBAR_TEXT_LIGHT_RGB: (u8, u8, u8) = INK_PRIMARY_LIGHT_RGB;
/// Dark-mode omnibar / body text (`#F8FAFC`).
pub const OMNIBAR_TEXT_DARK_RGB: (u8, u8, u8) = INK_PRIMARY_DARK_RGB;

/// Light omnibar fill (`#F4F7FB`).
pub const OMNIBAR_FILL_LIGHT_RGB: (u8, u8, u8) = (0xF4, 0xF7, 0xFB);
/// Dark omnibar fill (`#2A2C34`).
pub const OMNIBAR_FILL_DARK_RGB: (u8, u8, u8) = (0x2A, 0x2C, 0x34);

/// Crisp light modal card (`#F4F7FC`). Opaque so GDI text stays sharp.
pub const MODAL_FILL_LIGHT_RGB: (u8, u8, u8) = (0xF4, 0xF7, 0xFC);
pub const MODAL_FILL_LIGHT_ALPHA: f32 = 1.0;
/// Frosted dark modal card.
pub const MODAL_FILL_DARK_RGB: (u8, u8, u8) = (0x1A, 0x1C, 0x22);
pub const MODAL_FILL_DARK_ALPHA: f32 = 0.92;
/// Light modal hairline (`#CBD5E1`).
pub const MODAL_BORDER_LIGHT_RGB: (u8, u8, u8) = (0xCB, 0xD5, 0xE1);
/// Dark modal hairline.
pub const MODAL_BORDER_DARK_RGB: (u8, u8, u8) = (0x3F, 0x4A, 0x5A);

/// Opaque viewport backdrop so WebKit pages stay crisp over glass chrome.
pub const VIEWPORT_BACKDROP_LIGHT_RGB: (u8, u8, u8) = (0xFF, 0xFF, 0xFF);
pub const VIEWPORT_BACKDROP_DARK_RGB: (u8, u8, u8) = (0x16, 0x18, 0x1E);

/// Active-tab accent bar width in DIP.
pub const ACTIVE_TAB_ACCENT_W_DIP: f32 = 2.5;
/// Active-tab accent bar height in DIP.
pub const ACTIVE_TAB_ACCENT_H_DIP: f32 = 16.0;
/// Gork emerald (`#10CE6A`).
pub const ACCENT_EMERALD_RGB: (u8, u8, u8) = (0x10, 0xCE, 0x6A);

/// Owner-drawn modal pill button corner radius.
pub const PILL_BUTTON_RADIUS_DIP: i32 = 8;
/// Secondary pill fill (`#FFFFFF`).
pub const PILL_BUTTON_SECONDARY_FILL_RGB: (u8, u8, u8) = (0xFF, 0xFF, 0xFF);
/// Secondary pill hairline (`#CBD5E1`).
pub const PILL_BUTTON_SECONDARY_BORDER_RGB: (u8, u8, u8) = (0xCB, 0xD5, 0xE1);
/// Secondary pill label (`#181C24`).
pub const PILL_BUTTON_SECONDARY_TEXT_RGB: (u8, u8, u8) = (0x18, 0x1C, 0x24);
/// Primary pill fill (`#10B981`).
pub const PILL_BUTTON_PRIMARY_FILL_RGB: (u8, u8, u8) = (0x10, 0xB9, 0x81);
/// Primary pill pressed fill, slightly deeper emerald.
pub const PILL_BUTTON_PRIMARY_PRESSED_RGB: (u8, u8, u8) = (0x0E, 0xA5, 0x72);
/// Primary pill label (`#FFFFFF`).
pub const PILL_BUTTON_PRIMARY_TEXT_RGB: (u8, u8, u8) = (0xFF, 0xFF, 0xFF);
/// Settings Save control id, matching `settings_ui`.
pub const SETTINGS_SAVE_BUTTON_ID: i32 = 1303;
/// Minimum width for the Settings `Clear Saved Passwords` pill so the label
/// fits with 8px horizontal padding and no ellipsis.
pub const SETTINGS_CLEAR_PASSWORDS_MIN_WIDTH_DIP: i32 = 196;
/// Import CSV pill width after the Clear Saved Passwords row was widened.
pub const SETTINGS_IMPORT_CSV_WIDTH_DIP: i32 = 216;
/// Settings About control id, matching `settings_ui`.
pub const SETTINGS_ABOUT_BUTTON_ID: i32 = 1304;

/// Brand mark is always square.
pub const BRAND_MARK_DIP: i32 = 18;
/// Essentials vector icon size.
pub const ESSENTIAL_ICON_DIP: i32 = 18;
/// Split-view divider width.
pub const SPLIT_DIVIDER_GLASS_DIP: i32 = 6;
/// Active split-pane top indicator.
pub const SPLIT_ACTIVE_INDICATOR_DIP: i32 = 2;
/// Modal corner radius.
pub const MODAL_GLASS_RADIUS_DIP: i32 = 14;

/// Settings card height before clamping to the parent window.
pub const SETTINGS_HEIGHT_DIP: i32 = 640;
/// Ask Gork popover height.
pub const ASK_GORK_HEIGHT_DIP: i32 = 176;
/// Passwords popover height when empty.
pub const PASSWORDS_HEIGHT_DIP: i32 = 88;
/// Gap between the omnibar and a popover card.
pub const POPOVER_GAP_DIP: i32 = 8;
/// Inset used when clamping a modal inside the parent window.
pub const MODAL_WINDOW_INSET_DIP: i32 = 12;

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

pub fn primary_ink_rgb(dark: bool) -> (u8, u8, u8) {
    if dark {
        INK_PRIMARY_DARK_RGB
    } else {
        INK_PRIMARY_LIGHT_RGB
    }
}

pub fn secondary_ink_rgb(dark: bool) -> (u8, u8, u8) {
    if dark {
        INK_SECONDARY_DARK_RGB
    } else {
        INK_SECONDARY_LIGHT_RGB
    }
}

pub fn omnibar_fill_rgb(dark: bool) -> (u8, u8, u8) {
    if dark {
        OMNIBAR_FILL_DARK_RGB
    } else {
        OMNIBAR_FILL_LIGHT_RGB
    }
}

pub fn modal_fill_rgb(dark: bool) -> (u8, u8, u8) {
    if dark {
        MODAL_FILL_DARK_RGB
    } else {
        MODAL_FILL_LIGHT_RGB
    }
}

pub fn light_glass_tint_in_range(alpha: f32) -> bool {
    (LIGHT_GLASS_TINT_MIN..=LIGHT_GLASS_TINT_MAX).contains(&alpha)
}

/// Opaque atmospheric fallback is allowed only when DWM is not compositing.
pub fn opaque_fallback_allowed(dwm_composition: bool) -> bool {
    !dwm_composition
}

fn srgb_channel_to_linear(channel: u8) -> f32 {
    let s = channel as f32 / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG relative luminance for an sRGB triple.
pub fn relative_luminance(rgb: (u8, u8, u8)) -> f32 {
    0.2126 * srgb_channel_to_linear(rgb.0)
        + 0.7152 * srgb_channel_to_linear(rgb.1)
        + 0.0722 * srgb_channel_to_linear(rgb.2)
}

/// WCAG contrast ratio between two sRGB colors.
pub fn contrast_ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f32 {
    let l1 = relative_luminance(a);
    let l2 = relative_luminance(b);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

/// Clamp `inner` so it stays fully inside `outer`, shrinking if needed.
pub fn clamp_rect_inside(inner: ContentRect, outer: ContentRect) -> ContentRect {
    let max_w = outer.width.max(0);
    let max_h = outer.height.max(0);
    let width = inner.width.clamp(0, max_w);
    let height = inner.height.clamp(0, max_h);
    let max_x = outer.right() - width;
    let max_y = outer.bottom() - height;
    ContentRect {
        x: inner.x.clamp(outer.x, max_x.max(outer.x)),
        y: inner.y.clamp(outer.y, max_y.max(outer.y)),
        width,
        height,
    }
}

fn inset_rect(rect: ContentRect, inset: i32) -> ContentRect {
    ContentRect {
        x: rect.x + inset,
        y: rect.y + inset,
        width: (rect.width - inset * 2).max(0),
        height: (rect.height - inset * 2).max(0),
    }
}

/// Center the Settings card inside the parent browser window.
pub fn settings_modal_rect(parent: ContentRect) -> ContentRect {
    let bounds = inset_rect(parent, MODAL_WINDOW_INSET_DIP);
    let width = SETTINGS_WIDTH_DIP.min(bounds.width.max(0));
    let height = SETTINGS_HEIGHT_DIP.min(bounds.height.max(0));
    clamp_rect_inside(
        ContentRect {
            x: bounds.x + (bounds.width - width) / 2,
            y: bounds.y + (bounds.height - height) / 2,
            width,
            height,
        },
        bounds,
    )
}

/// Place a popover below the omnibar and keep it inside the parent window.
pub fn popover_below_omnibar(
    parent: ContentRect,
    omnibar: ContentRect,
    width: i32,
    height: i32,
) -> ContentRect {
    let bounds = inset_rect(parent, MODAL_WINDOW_INSET_DIP);
    let width = width.min(bounds.width.max(0)).max(0);
    let height = height.min(bounds.height.max(0)).max(0);
    clamp_rect_inside(
        ContentRect {
            x: omnibar.x,
            y: omnibar.bottom() + POPOVER_GAP_DIP,
            width,
            height,
        },
        bounds,
    )
}

pub fn ask_gork_popover_rect(parent: ContentRect, chrome: ChromeLayout) -> ContentRect {
    let metrics = WindowMetrics {
        width_dip: parent.width,
        height_dip: parent.height,
    };
    let mut omnibar = chrome.omnibar_rect(metrics);
    omnibar.x += parent.x;
    omnibar.y += parent.y;
    let mut rect = popover_below_omnibar(parent, omnibar, ASK_GORK_WIDTH_DIP, ASK_GORK_HEIGHT_DIP);
    // Anchor beside the 214 DIP fused sidebar.
    if chrome.sidebar_width() > 0 {
        let anchor = parent.x + crate::layout::ASK_GORK_ANCHOR_X_DIP;
        rect.x = anchor.min(parent.right() - rect.width - MODAL_WINDOW_INSET_DIP);
        rect.x = rect.x.max(parent.x + MODAL_WINDOW_INSET_DIP);
    }
    rect
}

pub fn passwords_popover_rect(
    parent: ContentRect,
    chrome: ChromeLayout,
    height: i32,
) -> ContentRect {
    let metrics = WindowMetrics {
        width_dip: parent.width,
        height_dip: parent.height,
    };
    let mut omnibar = chrome.omnibar_rect(metrics);
    omnibar.x += parent.x;
    omnibar.y += parent.y;
    popover_below_omnibar(parent, omnibar, PASSWORDS_WIDTH_DIP, height)
}

/// Split view keeps both pane views on-screen and awake.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitPaneVisibility {
    pub left_visible: bool,
    pub right_visible: bool,
    pub left_sleeping: bool,
    pub right_sleeping: bool,
}

pub fn split_pane_visibility(split_active: bool) -> SplitPaneVisibility {
    if split_active {
        SplitPaneVisibility {
            left_visible: true,
            right_visible: true,
            left_sleeping: false,
            right_sleeping: false,
        }
    } else {
        SplitPaneVisibility {
            left_visible: true,
            right_visible: false,
            left_sleeping: false,
            right_sleeping: true,
        }
    }
}

/// Axis-aligned rects intersect with positive area.
pub fn rects_intersect(a: ContentRect, b: ContentRect) -> bool {
    a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y
}

/// DIP / client-pixel layout for Settings action buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsModalButtonRects {
    pub about: ContentRect,
    pub refresh: ContentRect,
    pub import_csv: ContentRect,
    pub clear_passwords: ContentRect,
    pub save: ContentRect,
}

/// Place Settings push buttons so Save never overlaps Clear Saved Passwords.
pub fn settings_modal_button_rects(width: i32, height: i32) -> SettingsModalButtonRects {
    let width = width.max(1);
    let height = height.max(1);
    let save_w = 116;
    let save_h = 32;
    let save = ContentRect {
        x: (width - 16 - save_w).max(16),
        y: (height - 16 - save_h).max(16),
        width: save_w,
        height: save_h,
    };
    let row_h = 28;
    let row_y = (save.y - 12 - row_h).max(16);
    let pad = 16;
    let gap = 12;
    let import_w = SETTINGS_IMPORT_CSV_WIDTH_DIP.min((width - pad * 2 - gap - 80).max(80));
    let clear_x = pad + import_w + gap;
    let clear_w = (width - pad - clear_x).max(80);
    let import_csv = ContentRect {
        x: pad,
        y: row_y,
        width: import_w,
        height: row_h,
    };
    let clear_passwords = ContentRect {
        x: clear_x,
        y: row_y,
        width: clear_w,
        height: row_h,
    };
    SettingsModalButtonRects {
        about: ContentRect {
            x: 16,
            y: 256,
            width: 180,
            height: 28,
        },
        refresh: ContentRect {
            x: 16,
            y: 396,
            width: 180,
            height: 28,
        },
        import_csv,
        clear_passwords,
        save,
    }
}

pub fn settings_modal_buttons_overlap(rects: SettingsModalButtonRects) -> bool {
    let buttons = [
        rects.about,
        rects.refresh,
        rects.import_csv,
        rects.clear_passwords,
        rects.save,
    ];
    for (i, left) in buttons.iter().enumerate() {
        for right in buttons.iter().skip(i + 1) {
            if rects_intersect(*left, *right) {
                return true;
            }
        }
    }
    false
}

pub fn split_layout_is_usable(content: ContentRect, ratio: f32) -> bool {
    let layout = split_layout(content, ratio);
    layout.left.width > 0
        && layout.left.height > 0
        && layout.right.width > 0
        && layout.right.height > 0
        && layout.left.right() <= layout.divider.x
        && layout.divider.right() <= layout.right.x
        && layout.left.x >= content.x
        && layout.right.right() <= content.right()
}
