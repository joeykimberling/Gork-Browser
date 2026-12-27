use gork_core_types::layout::SIDEBAR_FOOTER_DIP;
use gork_core_types::sidebar::{hit_test_sidebar, SidebarHit};
use gork_core_types::{BrowserSession, TabId};

use crate::layout::px_to_dip;
use crate::titlebar::scale;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarClick {
    Folder(u64),
    Tab(TabId),
    Essential(usize),
    WorkspaceCycle,
    AskGork,
    Passwords,
}

/// Pixel-space sidebar hit test, including folder headers and indented tabs.
pub fn hit_test_sidebar_px(
    session: &BrowserSession,
    x_px: i32,
    y_px: i32,
    dpi: u32,
    client_bottom_px: i32,
) -> Option<SidebarClick> {
    let sidebar = scale(session.chrome.sidebar_width(), dpi);
    if x_px > sidebar {
        return None;
    }
    if !session.essentials.is_empty() {
        for i in 0..session.essentials.len().min(6) {
            let tile = session.chrome.essential_tile_rect(i);
            let left = scale(tile.x, dpi);
            let top = scale(tile.y, dpi);
            if x_px >= left
                && x_px <= left + scale(tile.width, dpi)
                && y_px >= top
                && y_px <= top + scale(tile.height, dpi)
            {
                return Some(SidebarClick::Essential(i));
            }
        }
    }
    let x = px_to_dip(x_px, dpi);
    let y = px_to_dip(y_px, dpi);
    if let Some(hit) = hit_test_sidebar(session, x, y) {
        return Some(match hit {
            SidebarHit::Folder(id) => SidebarClick::Folder(id),
            SidebarHit::Tab(id) => SidebarClick::Tab(id),
        });
    }
    let footer_y = client_bottom_px - scale(SIDEBAR_FOOTER_DIP, dpi);
    let ask_top = footer_y - scale(28, dpi);
    let passwords_top = ask_top - scale(24, dpi);
    if y_px >= passwords_top
        && y_px < ask_top
        && x_px >= scale(8, dpi)
        && x_px <= sidebar - scale(8, dpi)
    {
        return Some(SidebarClick::Passwords);
    }
    if y_px >= ask_top
        && y_px < footer_y
        && x_px >= scale(8, dpi)
        && x_px <= sidebar - scale(8, dpi)
    {
        return Some(SidebarClick::AskGork);
    }
    if y_px >= footer_y {
        let dots_left = sidebar / 2 - scale(16, dpi);
        if x_px >= dots_left && x_px <= dots_left + scale(32, dpi) {
            return Some(SidebarClick::WorkspaceCycle);
        }
    }
    None
}
