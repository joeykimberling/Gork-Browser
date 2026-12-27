/// Locked DESIGN_SPEC v2.4 geometry, in DIP.
pub const TITLEBAR_HEIGHT_DIP: i32 = 0;
pub const CAPTION_STRIP_HEIGHT_DIP: i32 = 28;
pub const HORIZONTAL_HEADER_DIP: i32 = 38;
pub const HORIZONTAL_TAB_ROW_DIP: i32 = 32;
pub const HORIZONTAL_TOOLBAR_DIP: i32 = 36;
pub const SIDEBAR_EXPANDED_DIP: i32 = 216;
pub const SIDEBAR_RAIL_DIP: i32 = 48;
pub const SIDEBAR_HIDDEN_DIP: i32 = 0;
pub const SIDEBAR_MIN_DIP: i32 = 180;
pub const SIDEBAR_MAX_DIP: i32 = 280;
pub const SIDEBAR_NAV_ROW_DIP: i32 = 32;
pub const SIDEBAR_OMNIBAR_HEIGHT_DIP: i32 = 32;
pub const SIDEBAR_FOOTER_DIP: i32 = 34;
pub const SIDEBAR_TAB_ROW_DIP: i32 = 30;
pub const SIDEBAR_SPLITTER_DIP: i32 = 4;
pub const ESSENTIAL_TILE_W_DIP: i32 = 56;
pub const ESSENTIAL_TILE_H_DIP: i32 = 38;
pub const ESSENTIAL_GAP_DIP: i32 = 6;
pub const FLOATING_OMNIBAR_WIDTH_DIP: i32 = 540;
pub const GLASS_RIM_DIP: i32 = 6;
pub const VIEWPORT_RADIUS_DIP: i32 = 10;
pub const MIN_WINDOW_WIDTH_DIP: i32 = 800;
pub const MIN_WINDOW_HEIGHT_DIP: i32 = 600;
pub const DEFAULT_WINDOW_WIDTH_DIP: i32 = 1120;
pub const DEFAULT_WINDOW_HEIGHT_DIP: i32 = 720;
pub const OMNIBAR_HEIGHT_DIP: i32 = 32;
pub const OMNIBAR_MIN_WIDTH_DIP: i32 = 280;
pub const OMNIBAR_MAX_WIDTH_DIP: i32 = 680;
pub const CAPTION_BUTTON_WIDTH_DIP: i32 = 46;
pub const CAPTION_BUTTON_HEIGHT_DIP: i32 = 28;
pub const HAIRLINE_DIP: i32 = 1;
pub const COMPACT_HOVER_EDGE_DIP: i32 = 4;

/// Gork Emerald, default custom workspace dot (`#10CE6A`).
pub const GORK_EMERALD_RGB: (u8, u8, u8) = (0x10, 0xCE, 0x6A);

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

    /// `Ctrl+B` / `Ctrl+Alt+C` toggles Expanded ↔ Hidden. Rail is left unchanged
    /// by this shortcut unless the sidebar is hidden, in which case it restores Expanded.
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
    /// Compact overlay is painted in a separate HWND and must not reflow WebKit.
    pub compact_overlay: bool,
    pub maximized: bool,
}

impl Default for ChromeLayout {
    fn default() -> Self {
        Self {
            tab_layout: TabLayout::Vertical,
            sidebar: SidebarMode::Expanded,
            sidebar_width_dip: SIDEBAR_EXPANDED_DIP,
            compact_overlay: false,
            maximized: false,
        }
    }
}

impl ChromeLayout {
    pub fn glass_rim_dip(self) -> i32 {
        if self.maximized {
            0
        } else {
            GLASS_RIM_DIP
        }
    }

    pub fn header_height_dip(self) -> i32 {
        match self.tab_layout {
            TabLayout::Vertical => 0,
            TabLayout::Horizontal => HORIZONTAL_HEADER_DIP,
        }
    }

    pub fn sidebar_width(self) -> i32 {
        match self.tab_layout {
            TabLayout::Horizontal => 0,
            TabLayout::Vertical => self.sidebar.width_dip(self.sidebar_width_dip),
        }
    }

    pub fn web_content_rect(self, window: WindowMetrics) -> ContentRect {
        let rim = self.glass_rim_dip();
        let sidebar = self.sidebar_width();
        let x = if sidebar > 0 { sidebar } else { rim };
        let y = self.header_height_dip() + rim;
        ContentRect {
            x,
            y,
            width: (window.width_dip - x - rim).max(0),
            height: (window.height_dip - y - rim).max(0),
        }
    }

    pub fn omnibar_rect(self, window: WindowMetrics) -> ContentRect {
        match self.tab_layout {
            TabLayout::Vertical => {
                let sidebar = self.sidebar_width().max(SIDEBAR_RAIL_DIP);
                let width = (sidebar - 16).max(24);
                ContentRect {
                    x: 8,
                    y: SIDEBAR_NAV_ROW_DIP + 6,
                    width,
                    height: SIDEBAR_OMNIBAR_HEIGHT_DIP,
                }
            }
            TabLayout::Horizontal => {
                let caption = CAPTION_BUTTON_WIDTH_DIP * 3;
                let available = (window.width_dip - caption - 240).max(OMNIBAR_MIN_WIDTH_DIP);
                let width = available.clamp(OMNIBAR_MIN_WIDTH_DIP, OMNIBAR_MAX_WIDTH_DIP);
                let x = ((window.width_dip - caption) - width) / 2;
                ContentRect {
                    x: x.max(8),
                    y: (HORIZONTAL_HEADER_DIP - OMNIBAR_HEIGHT_DIP) / 2,
                    width,
                    height: OMNIBAR_HEIGHT_DIP,
                }
            }
        }
    }

    pub fn clamp_sidebar_width(width: i32) -> i32 {
        width.clamp(SIDEBAR_MIN_DIP, SIDEBAR_MAX_DIP)
    }

    pub fn essentials_origin_y(self) -> i32 {
        SIDEBAR_NAV_ROW_DIP + 6 + SIDEBAR_OMNIBAR_HEIGHT_DIP + 8
    }

    /// Full 3×2 Essentials grid, aligned with the painted tiles.
    pub fn essentials_grid_rect(self) -> ContentRect {
        ContentRect {
            x: 8,
            y: self.essentials_origin_y(),
            width: ESSENTIAL_TILE_W_DIP * 3 + ESSENTIAL_GAP_DIP * 2,
            height: ESSENTIAL_TILE_H_DIP * 2 + ESSENTIAL_GAP_DIP,
        }
    }

    pub fn essential_tile_rect(self, index: usize) -> ContentRect {
        let col = (index % 3) as i32;
        let row = (index / 3) as i32;
        let y0 = self.essentials_origin_y();
        ContentRect {
            x: 8 + col * (ESSENTIAL_TILE_W_DIP + ESSENTIAL_GAP_DIP),
            y: y0 + row * (ESSENTIAL_TILE_H_DIP + ESSENTIAL_GAP_DIP),
            width: ESSENTIAL_TILE_W_DIP,
            height: ESSENTIAL_TILE_H_DIP,
        }
    }

    pub fn vertical_tab_row_rect(self, index: usize, has_essentials: bool) -> ContentRect {
        let y =
            self.vertical_tab_strip_y(has_essentials) + (index as i32) * (SIDEBAR_TAB_ROW_DIP + 2);
        ContentRect {
            x: 8,
            y,
            width: (self.sidebar_width() - 16).max(24),
            height: SIDEBAR_TAB_ROW_DIP,
        }
    }

    /// Y origin of the vertical tab strip, below the 3×2 Essentials grid and workspace header.
    pub fn vertical_tab_strip_y(self, has_essentials: bool) -> i32 {
        let mut y = SIDEBAR_NAV_ROW_DIP + 6 + SIDEBAR_OMNIBAR_HEIGHT_DIP + 8;
        if has_essentials {
            y += ESSENTIAL_TILE_H_DIP * 2 + ESSENTIAL_GAP_DIP + 8;
        }
        y + 30
    }
}
