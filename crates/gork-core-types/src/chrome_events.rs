use crate::layout::ChromeLayout;

/// How the shell should treat the active WebKit view after a window activation change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewVisibilityAction {
    /// Another app is in front: blur/idle tracking, keep the page visible.
    KeepVisibleBlur,
    /// Minimized: hide views.
    Hide,
    /// Window is active again: show and focus the active view.
    ShowAndFocus,
}

pub fn on_window_activate(inactive: bool, minimized: bool) -> ViewVisibilityAction {
    if minimized {
        ViewVisibilityAction::Hide
    } else if inactive {
        ViewVisibilityAction::KeepVisibleBlur
    } else {
        ViewVisibilityAction::ShowAndFocus
    }
}

/// `Ctrl+R` reloads from cache; `Ctrl+Shift+R` bypasses cache.
pub fn reload_bypass_cache(shift: bool) -> bool {
    shift
}

/// Hit-test a vertical tab row. Coordinates are in the same DIP space as layout rects.
pub fn tab_index_for_vertical_click(
    layout: ChromeLayout,
    has_essentials: bool,
    tab_count: usize,
    x: i32,
    y: i32,
) -> Option<usize> {
    for index in 0..tab_count {
        let row = layout.vertical_tab_row_rect(index, has_essentials);
        if x >= row.x && x <= row.x + row.width && y >= row.y && y <= row.y + row.height {
            return Some(index);
        }
    }
    None
}
