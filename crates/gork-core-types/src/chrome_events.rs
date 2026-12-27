use crate::layout::ChromeLayout;
use crate::tab_sleep::{TabSleepEvent, TabSleepPolicy, TabSleepState};
use crate::tabs::{BrowserSession, TabId};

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

/// Tabs whose native views stay focused/awake while the main window is active.
/// Split view keeps both visible panes awake; a single-tab layout keeps the active tab.
pub fn awake_visible_tabs(session: &BrowserSession) -> Vec<TabId> {
    session.visible_tab_ids()
}

/// Sleep event for a tab given current window activity and the awake visible set.
pub fn sleep_event_for_tab(tab: TabId, awake: &[TabId], window_active: bool) -> TabSleepEvent {
    if window_active && awake.contains(&tab) {
        TabSleepEvent::Focused
    } else {
        TabSleepEvent::Blurred
    }
}

/// Apply one idle tick to a tab that is currently visible and marked focused.
pub fn tick_visible_awake_tab(
    policy: TabSleepPolicy,
    state: TabSleepState,
    elapsed: std::time::Duration,
) -> TabSleepState {
    let focused = policy.transition(state, TabSleepEvent::Focused);
    policy.transition(focused, TabSleepEvent::Tick { elapsed })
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
