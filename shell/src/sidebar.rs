use gork_core_types::layout::{rect_contains, WindowMetrics, SIDEBAR_FOOTER_DIP};
use gork_core_types::sidebar::{hit_test_sidebar, SidebarHit};
use gork_core_types::{BrowserSession, TabId};

use crate::chrome::{action_slot_centers, HoverTarget};
use crate::layout::px_to_dip;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarClick {
    Folder(u64),
    Tab(TabId),
    TabClose(TabId),
    Essential(usize),
    WorkspaceCycle,
    AskGork,
    Back,
    Forward,
    Reload,
    SidebarToggle,
    Split,
    Menu,
    NewTab,
    Settings,
    Feedback,
    Omnibar,
}

pub fn hover_target_px(
    session: &BrowserSession,
    x_px: i32,
    y_px: i32,
    dpi: u32,
    metrics: WindowMetrics,
) -> HoverTarget {
    let x = px_to_dip(x_px, dpi);
    let y = px_to_dip(y_px, dpi);
    hover_target(session, x, y, metrics)
}

pub fn hover_target(
    session: &BrowserSession,
    x: i32,
    y: i32,
    metrics: WindowMetrics,
) -> HoverTarget {
    let chrome = session.chrome;
    let buttons = chrome.caption_button_rects(metrics);
    if rect_contains(buttons[0], x, y) {
        return HoverTarget::CaptionMin;
    }
    if rect_contains(buttons[1], x, y) {
        return HoverTarget::CaptionMax;
    }
    if rect_contains(buttons[2], x, y) {
        return HoverTarget::CaptionClose;
    }
    if let Some(split) = &session.split {
        let panes = gork_core_types::split_layout(chrome.web_content_rect(metrics), split.ratio);
        if rect_contains(panes.divider, x, y) {
            return HoverTarget::SplitDivider;
        }
    }
    let sidebar = chrome.sidebar_card_rect(metrics);
    if sidebar.width <= 0 || x > sidebar.right() {
        return HoverTarget::None;
    }
    if chrome.sidebar == gork_core_types::layout::SidebarMode::Rail {
        return HoverTarget::None;
    }
    let pill = chrome.action_pill_rect(metrics);
    if rect_contains(pill, x, y) {
        let slots = action_slot_centers(pill);
        let mut best = 0usize;
        let mut best_d = i32::MAX;
        for (i, (cx, cy)) in slots.iter().enumerate() {
            let d = (x - cx).abs() + (y - cy).abs();
            if d < best_d {
                best_d = d;
                best = i;
            }
        }
        return match best {
            0 => HoverTarget::Back,
            1 => HoverTarget::Forward,
            2 => HoverTarget::Reload,
            3 => HoverTarget::SidebarToggle,
            4 => HoverTarget::Split,
            _ => HoverTarget::Menu,
        };
    }
    if rect_contains(chrome.omnibar_rect(metrics), x, y) {
        return HoverTarget::Omnibar;
    }
    for i in 0..6 {
        if rect_contains(chrome.essential_tile_rect(i), x, y) {
            return HoverTarget::Essential(i);
        }
    }
    let rows = gork_core_types::sidebar_rows(session);
    for (index, row) in rows.iter().enumerate() {
        let rect = chrome.sidebar_row_rect(index, true, row.indent_dip());
        if rect_contains(rect, x, y) {
            if x >= rect.right() - 26 {
                return HoverTarget::TabClose(index);
            }
            return HoverTarget::Tab(index);
        }
    }
    if rect_contains(chrome.new_tab_row_rect(rows.len(), true), x, y) {
        return HoverTarget::NewTab;
    }
    let footer = chrome.footer_rect(metrics);
    if y >= footer.y {
        if x <= footer.x + 46 {
            return HoverTarget::Settings;
        }
        if x <= footer.x + 82 {
            return HoverTarget::AskGork;
        }
        if x >= footer.right() - 46 {
            return HoverTarget::Feedback;
        }
        return HoverTarget::Workspace;
    }
    HoverTarget::None
}

/// Pixel-space sidebar hit test, including folder headers and indented tabs.
pub fn hit_test_sidebar_px(
    session: &BrowserSession,
    x_px: i32,
    y_px: i32,
    dpi: u32,
    client_bottom_px: i32,
) -> Option<SidebarClick> {
    let metrics = WindowMetrics {
        width_dip: 1120,
        height_dip: px_to_dip(client_bottom_px, dpi).max(1),
    };
    let x = px_to_dip(x_px, dpi);
    let y = px_to_dip(y_px, dpi);
    match hover_target(session, x, y, metrics) {
        HoverTarget::Back => Some(SidebarClick::Back),
        HoverTarget::Forward => Some(SidebarClick::Forward),
        HoverTarget::Reload => Some(SidebarClick::Reload),
        HoverTarget::SidebarToggle => Some(SidebarClick::SidebarToggle),
        HoverTarget::Split => Some(SidebarClick::Split),
        HoverTarget::Menu => Some(SidebarClick::Menu),
        HoverTarget::Omnibar => Some(SidebarClick::Omnibar),
        HoverTarget::Essential(i) => Some(SidebarClick::Essential(i)),
        HoverTarget::TabClose(index) => session
            .tabs
            .get(index)
            .map(|t| SidebarClick::TabClose(t.id))
            .or_else(|| tab_from_row(session, index).map(SidebarClick::TabClose)),
        HoverTarget::Tab(index) => tab_from_row(session, index).map(SidebarClick::Tab),
        HoverTarget::NewTab => Some(SidebarClick::NewTab),
        HoverTarget::Settings => Some(SidebarClick::Settings),
        HoverTarget::AskGork => Some(SidebarClick::AskGork),
        HoverTarget::Feedback => Some(SidebarClick::Feedback),
        HoverTarget::Workspace => Some(SidebarClick::WorkspaceCycle),
        HoverTarget::None
        | HoverTarget::CaptionMin
        | HoverTarget::CaptionMax
        | HoverTarget::CaptionClose
        | HoverTarget::SplitDivider => {
            if let Some(hit) = hit_test_sidebar(session, x, y) {
                return Some(match hit {
                    SidebarHit::Folder(id) => SidebarClick::Folder(id),
                    SidebarHit::Tab(id) => SidebarClick::Tab(id),
                });
            }
            let _ = SIDEBAR_FOOTER_DIP;
            None
        }
    }
}

fn tab_from_row(session: &BrowserSession, index: usize) -> Option<TabId> {
    match gork_core_types::sidebar_rows(session).get(index) {
        Some(gork_core_types::SidebarRow::Tab { tab_id, .. }) => Some(*tab_id),
        Some(gork_core_types::SidebarRow::Folder { .. }) | None => None,
    }
}
