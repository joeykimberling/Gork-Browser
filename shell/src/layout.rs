use gork_backend_sys::GorkViewRect;
use gork_core_types::layout::{
    glance_layout, multi_split_layout, split_layout, ChromeLayout, ContentRect, GlanceLayout,
    MultiSplitLayout, SplitLayout, WindowMetrics,
};
use gork_core_types::tabs::SplitPair;

use crate::titlebar::scale;

/// Pixel-space view placement for the current chrome, split, and Glance state.
#[derive(Debug, Clone, Copy)]
pub struct ViewPlacement {
    pub content: ContentRect,
    pub split: Option<SplitLayout>,
    pub multi: Option<MultiSplitLayout>,
    pub glance: Option<GlanceLayout>,
}

pub fn compute_view_placement(
    chrome: ChromeLayout,
    metrics: WindowMetrics,
    split: Option<&SplitPair>,
    glance_open: bool,
) -> ViewPlacement {
    let content = chrome.web_content_rect(metrics);
    let multi = split.map(|pair| {
        multi_split_layout(
            content,
            pair.layout,
            pair.pane_count(),
            pair.ratio,
            pair.ratio_y,
        )
    });
    let split = split.map(|pair| split_layout(content, pair.ratio));
    let glance = glance_open.then(|| glance_layout(content));
    ViewPlacement {
        content,
        split,
        multi,
        glance,
    }
}

pub fn content_rect_to_view(rect: ContentRect, dpi: u32) -> GorkViewRect {
    GorkViewRect {
        x: scale(rect.x, dpi),
        y: scale(rect.y, dpi),
        width: scale(rect.width, dpi).max(1),
        height: scale(rect.height, dpi).max(1),
    }
}

pub fn dip_rect_contains_px(rect: ContentRect, x_px: i32, y_px: i32, dpi: u32) -> bool {
    let left = scale(rect.x, dpi);
    let top = scale(rect.y, dpi);
    let right = left + scale(rect.width, dpi);
    let bottom = top + scale(rect.height, dpi);
    x_px >= left && x_px <= right && y_px >= top && y_px <= bottom
}

pub fn split_ratio_from_pointer(content: ContentRect, x_dip: i32) -> f32 {
    if content.width <= 0 {
        return 0.5;
    }
    let relative = (x_dip - content.x) as f32 / content.width as f32;
    gork_core_types::layout::clamp_split_ratio(relative)
}

pub fn px_to_dip(px: i32, dpi: u32) -> i32 {
    ((px as i64 * 96) / dpi.max(1) as i64) as i32
}
