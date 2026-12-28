use gork_core_types::layout::{rect_contains, WindowMetrics};
use gork_core_types::sidebar::{hit_test_liquid_sidebar, LiquidSidebarHit};
use gork_core_types::{BrowserSession, TabId};

use crate::chrome::HoverTarget;
use crate::layout::px_to_dip;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarClick {
    Folder(u64),
    LiveFolder(u64),
    LiveItem { folder_id: u64, item_index: usize },
    Tab(TabId),
    TabClose(TabId),
    Essential(usize),
    WorkspaceCycle,
    WorkspaceMenu,
    AskGork,
    Back,
    Forward,
    Reload,
    SidebarToggle,
    Split,
    Menu,
    NewTab,
    Settings,
    Shield,
    Feedback,
    Omnibar,
}

pub fn hover_target_px(
    session: &BrowserSession,
    x_px: i32,
    y_px: i32,
    dpi: u32,
    metrics: WindowMetrics,
    tab_scroll: i32,
) -> HoverTarget {
    let x = px_to_dip(x_px, dpi);
    let y = px_to_dip(y_px, dpi);
    hover_target(session, x, y, metrics, tab_scroll)
}

pub fn hover_target(
    session: &BrowserSession,
    x: i32,
    y: i32,
    metrics: WindowMetrics,
    tab_scroll: i32,
) -> HoverTarget {
    let chrome = session.chrome;
    let buttons = chrome.caption_button_rects(metrics);
    if rect_contains(buttons[0], x, y) {
        return HoverTarget::CaptionClose;
    }
    if rect_contains(buttons[1], x, y) {
        return HoverTarget::CaptionMin;
    }
    if rect_contains(buttons[2], x, y) {
        return HoverTarget::CaptionMax;
    }
    if let Some(split) = &session.split {
        let panes = gork_core_types::split_layout(chrome.web_content_rect(metrics), split.ratio);
        if rect_contains(panes.divider, x, y) {
            return HoverTarget::SplitDivider;
        }
    }
    match hit_test_liquid_sidebar(session, x, y, metrics, tab_scroll) {
        Some(LiquidSidebarHit::Back) => HoverTarget::Back,
        Some(LiquidSidebarHit::Forward) => HoverTarget::Forward,
        Some(LiquidSidebarHit::Reload) => HoverTarget::Reload,
        Some(LiquidSidebarHit::SidebarToggle) => HoverTarget::SidebarToggle,
        Some(LiquidSidebarHit::Split) => HoverTarget::Split,
        Some(LiquidSidebarHit::Menu) => HoverTarget::Menu,
        Some(LiquidSidebarHit::Omnibar) => HoverTarget::Omnibar,
        Some(LiquidSidebarHit::Essential(i)) => HoverTarget::Essential(i),
        Some(LiquidSidebarHit::Tab { index, .. }) => HoverTarget::Tab(index),
        Some(LiquidSidebarHit::TabClose { index, .. }) => HoverTarget::TabClose(index),
        Some(LiquidSidebarHit::NewTab) => HoverTarget::NewTab,
        Some(LiquidSidebarHit::Settings) => HoverTarget::Settings,
        Some(LiquidSidebarHit::AskGork) => HoverTarget::AskGork,
        Some(LiquidSidebarHit::Shield) => HoverTarget::Shield,
        Some(LiquidSidebarHit::Feedback) => HoverTarget::Feedback,
        Some(LiquidSidebarHit::Workspace | LiquidSidebarHit::WorkspaceLabel) => {
            HoverTarget::Workspace
        }
        Some(
            LiquidSidebarHit::Folder(_)
            | LiquidSidebarHit::LiveFolder(_)
            | LiquidSidebarHit::LiveItem { .. },
        )
        | None => HoverTarget::None,
    }
}

/// Pixel-space sidebar hit test, including folder headers and indented tabs.
pub fn hit_test_sidebar_px(
    session: &BrowserSession,
    x_px: i32,
    y_px: i32,
    dpi: u32,
    metrics: WindowMetrics,
    tab_scroll: i32,
) -> Option<SidebarClick> {
    let x = px_to_dip(x_px, dpi);
    let y = px_to_dip(y_px, dpi);
    match hit_test_liquid_sidebar(session, x, y, metrics, tab_scroll) {
        Some(LiquidSidebarHit::Back) => Some(SidebarClick::Back),
        Some(LiquidSidebarHit::Forward) => Some(SidebarClick::Forward),
        Some(LiquidSidebarHit::Reload) => Some(SidebarClick::Reload),
        Some(LiquidSidebarHit::SidebarToggle) => Some(SidebarClick::SidebarToggle),
        Some(LiquidSidebarHit::Split) => Some(SidebarClick::Split),
        Some(LiquidSidebarHit::Menu) => Some(SidebarClick::Menu),
        Some(LiquidSidebarHit::Omnibar) => Some(SidebarClick::Omnibar),
        Some(LiquidSidebarHit::Essential(i)) => Some(SidebarClick::Essential(i)),
        Some(LiquidSidebarHit::Folder(id)) => Some(SidebarClick::Folder(id)),
        Some(LiquidSidebarHit::LiveFolder(id)) => Some(SidebarClick::LiveFolder(id)),
        Some(LiquidSidebarHit::LiveItem {
            folder_id,
            item_index,
        }) => Some(SidebarClick::LiveItem {
            folder_id,
            item_index,
        }),
        Some(LiquidSidebarHit::Tab { id, .. }) => Some(SidebarClick::Tab(id)),
        Some(LiquidSidebarHit::TabClose { id, .. }) => Some(SidebarClick::TabClose(id)),
        Some(LiquidSidebarHit::NewTab) => Some(SidebarClick::NewTab),
        Some(LiquidSidebarHit::Settings) => Some(SidebarClick::Settings),
        Some(LiquidSidebarHit::AskGork) => Some(SidebarClick::AskGork),
        Some(LiquidSidebarHit::Shield) => Some(SidebarClick::Shield),
        Some(LiquidSidebarHit::Feedback) => Some(SidebarClick::Feedback),
        Some(LiquidSidebarHit::Workspace) => Some(SidebarClick::WorkspaceCycle),
        Some(LiquidSidebarHit::WorkspaceLabel) => Some(SidebarClick::WorkspaceMenu),
        None => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaPlayerClick {
    PlayPause,
    Mute,
    Jump,
    Pip,
}

pub fn hit_test_media_player(
    session: &BrowserSession,
    x_px: i32,
    y_px: i32,
    dpi: u32,
    metrics: WindowMetrics,
) -> Option<MediaPlayerClick> {
    session.media_tab?;
    let x = px_to_dip(x_px, dpi);
    let y = px_to_dip(y_px, dpi);
    let player = session.chrome.media_player_rect(metrics, true);
    if !rect_contains(player, x, y) {
        return None;
    }
    let buttons = session.chrome.media_player_buttons(metrics, true);
    if rect_contains(buttons[0], x, y) {
        return Some(MediaPlayerClick::PlayPause);
    }
    if rect_contains(buttons[1], x, y) {
        return Some(MediaPlayerClick::Mute);
    }
    if rect_contains(buttons[2], x, y) {
        return Some(MediaPlayerClick::Jump);
    }
    if rect_contains(buttons[3], x, y) {
        return Some(MediaPlayerClick::Pip);
    }
    Some(MediaPlayerClick::Jump)
}
