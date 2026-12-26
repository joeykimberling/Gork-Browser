/// Locked DESIGN_SPEC v2.1 geometry, in DIP.
pub const TITLEBAR_HEIGHT_DIP: i32 = 44;
pub const HORIZONTAL_TAB_ROW_DIP: i32 = 36;
pub const HORIZONTAL_TOOLBAR_DIP: i32 = 42;
pub const SIDEBAR_EXPANDED_DIP: i32 = 220;
pub const SIDEBAR_RAIL_DIP: i32 = 48;
pub const SIDEBAR_HIDDEN_DIP: i32 = 0;
pub const SIDEBAR_MIN_DIP: i32 = 180;
pub const SIDEBAR_MAX_DIP: i32 = 320;
pub const MIN_WINDOW_WIDTH_DIP: i32 = 800;
pub const MIN_WINDOW_HEIGHT_DIP: i32 = 600;
pub const DEFAULT_WINDOW_WIDTH_DIP: i32 = 1080;
pub const DEFAULT_WINDOW_HEIGHT_DIP: i32 = 720;
pub const OMNIBAR_HEIGHT_DIP: i32 = 34;
pub const OMNIBAR_MIN_WIDTH_DIP: i32 = 280;
pub const OMNIBAR_MAX_WIDTH_DIP: i32 = 680;
pub const CAPTION_BUTTON_WIDTH_DIP: i32 = 46;
pub const CAPTION_BUTTON_HEIGHT_DIP: i32 = 32;
pub const HAIRLINE_DIP: i32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TabLayout {
    #[default]
    Vertical,
    Horizontal,
}

impl TabLayout {
    pub fn toggle(self) -> Self {
        match self {
            Self::Vertical => Self::Horizontal,
            Self::Horizontal => Self::Vertical,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SidebarMode {
    #[default]
    Expanded,
    Rail,
    Hidden,
}

impl SidebarMode {
    pub fn width_dip(self, expanded_width: i32) -> i32 {
        match self {
            Self::Expanded => expanded_width.clamp(SIDEBAR_MIN_DIP, SIDEBAR_MAX_DIP),
            Self::Rail => SIDEBAR_RAIL_DIP,
            Self::Hidden => SIDEBAR_HIDDEN_DIP,
        }
    }

    /// `Ctrl+B` toggles Expanded ↔ Hidden. Rail is left unchanged by this shortcut
    /// unless the sidebar is hidden, in which case it restores Expanded.
    pub fn toggle_hidden(self) -> Self {
        match self {
            Self::Hidden => Self::Expanded,
            Self::Expanded | Self::Rail => Self::Hidden,
        }
    }

    pub fn toggle_rail(self) -> Self {
        match self {
            Self::Expanded => Self::Rail,
            Self::Rail | Self::Hidden => Self::Expanded,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowMetrics {
    pub width_dip: i32,
    pub height_dip: i32,
}

impl Default for WindowMetrics {
    fn default() -> Self {
        Self {
            width_dip: DEFAULT_WINDOW_WIDTH_DIP,
            height_dip: DEFAULT_WINDOW_HEIGHT_DIP,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContentRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChromeLayout {
    pub tab_layout: TabLayout,
    pub sidebar: SidebarMode,
    pub sidebar_width_dip: i32,
}

impl Default for ChromeLayout {
    fn default() -> Self {
        Self {
            tab_layout: TabLayout::Vertical,
            sidebar: SidebarMode::Expanded,
            sidebar_width_dip: SIDEBAR_EXPANDED_DIP,
        }
    }
}

impl ChromeLayout {
    pub fn header_height_dip(self) -> i32 {
        match self.tab_layout {
            TabLayout::Vertical => TITLEBAR_HEIGHT_DIP,
            TabLayout::Horizontal => HORIZONTAL_TAB_ROW_DIP + HORIZONTAL_TOOLBAR_DIP,
        }
    }

    pub fn sidebar_width(self) -> i32 {
        match self.tab_layout {
            TabLayout::Horizontal => 0,
            TabLayout::Vertical => self.sidebar.width_dip(self.sidebar_width_dip),
        }
    }

    pub fn web_content_rect(self, window: WindowMetrics) -> ContentRect {
        let x = self.sidebar_width();
        let y = self.header_height_dip();
        ContentRect {
            x,
            y,
            width: (window.width_dip - x).max(0),
            height: (window.height_dip - y).max(0),
        }
    }

    pub fn omnibar_rect(self, window: WindowMetrics) -> ContentRect {
        let header_y = match self.tab_layout {
            TabLayout::Vertical => 0,
            TabLayout::Horizontal => HORIZONTAL_TAB_ROW_DIP,
        };
        let header_h = match self.tab_layout {
            TabLayout::Vertical => TITLEBAR_HEIGHT_DIP,
            TabLayout::Horizontal => HORIZONTAL_TOOLBAR_DIP,
        };
        let available = window.width_dip - self.sidebar_width() - 240;
        let width = available.clamp(OMNIBAR_MIN_WIDTH_DIP, OMNIBAR_MAX_WIDTH_DIP);
        let x = self.sidebar_width() + ((window.width_dip - self.sidebar_width()) - width) / 2;
        let y = header_y + (header_h - OMNIBAR_HEIGHT_DIP) / 2;
        ContentRect {
            x,
            y,
            width,
            height: OMNIBAR_HEIGHT_DIP,
        }
    }
}
