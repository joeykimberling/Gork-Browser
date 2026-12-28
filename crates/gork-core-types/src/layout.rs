/// Locked DESIGN_SPEC v4.0 Zen + Liquid Glass geometry, in DIP.
pub const TITLEBAR_HEIGHT_DIP: i32 = 0;
pub const CAPTION_STRIP_HEIGHT_DIP: i32 = 24;
pub const HORIZONTAL_HEADER_DIP: i32 = 38;
pub const HORIZONTAL_TAB_ROW_DIP: i32 = 32;
pub const HORIZONTAL_TOOLBAR_DIP: i32 = 36;
pub const SIDEBAR_EXPANDED_DIP: i32 = 214;
pub const SIDEBAR_RAIL_DIP: i32 = 48;
pub const SIDEBAR_HIDDEN_DIP: i32 = 0;
pub const SIDEBAR_MIN_DIP: i32 = 184;
pub const SIDEBAR_MAX_DIP: i32 = 260;
pub const SIDEBAR_PAD_DIP: i32 = 10;
pub const SIDEBAR_CONTENT_WIDTH_DIP: i32 = 194;
pub const SIDEBAR_BRAND_HEIGHT_DIP: i32 = 32;
pub const SIDEBAR_CAPTION_TOP_DIP: i32 = 8;
pub const SIDEBAR_CAPTION_ROW_DIP: i32 = 24;
pub const SIDEBAR_BRAND_TOP_PAD_DIP: i32 = 38;
pub const SIDEBAR_NAV_ROW_DIP: i32 = 32;
pub const SIDEBAR_NAV_TOP_GAP_DIP: i32 = 0;
pub const SIDEBAR_NAV_HIT_DIP: i32 = 26;
pub const SIDEBAR_NAV_HOVER_RADIUS_DIP: i32 = 6;
pub const SIDEBAR_OMNIBAR_HEIGHT_DIP: i32 = 32;
pub const SIDEBAR_OMNIBAR_TOP_GAP_DIP: i32 = 6;
pub const SIDEBAR_OMNIBAR_PAD_DIP: i32 = 10;
pub const SIDEBAR_ESSENTIALS_TOP_GAP_DIP: i32 = 8;
pub const SIDEBAR_WORKSPACE_TOP_GAP_DIP: i32 = 14;
pub const SIDEBAR_WORKSPACE_LABEL_DIP: i32 = 14;
pub const SIDEBAR_WORKSPACE_BOTTOM_DIP: i32 = 8;
pub const SIDEBAR_FOOTER_DIP: i32 = 36;
pub const SIDEBAR_TAB_ROW_DIP: i32 = 30;
pub const SIDEBAR_TAB_ACTIVE_DIP: i32 = 32;
pub const SIDEBAR_TAB_GAP_DIP: i32 = 4;
pub const SIDEBAR_TAB_RADIUS_DIP: i32 = 6;
pub const SIDEBAR_NEW_TAB_DIP: i32 = 30;
pub const SIDEBAR_NEW_TAB_GAP_DIP: i32 = 6;
pub const SIDEBAR_SPLITTER_DIP: i32 = 8;
pub const SIDEBAR_HAIRLINE_MARGIN_DIP: i32 = 8;
pub const ESSENTIAL_TILE_W_DIP: i32 = 60;
pub const ESSENTIAL_TILE_H_DIP: i32 = 40;
pub const ESSENTIAL_GAP_DIP: i32 = 6;
pub const ESSENTIAL_RADIUS_DIP: i32 = 8;
pub const FLOATING_OMNIBAR_WIDTH_DIP: i32 = 540;
/// Razor-thin 4 DIP bezel around the webpage and sidebar gutter.
pub const ZEN_ELEMENT_SEPARATION_DIP: i32 = 4;
pub const GLASS_RIM_DIP: i32 = ZEN_ELEMENT_SEPARATION_DIP;
pub const GLASS_GUTTER_DIP: i32 = ZEN_ELEMENT_SEPARATION_DIP;
pub const CARD_RADIUS_DIP: i32 = 8;
pub const VIEWPORT_RADIUS_DIP: i32 = 8;
pub const VIEWPORT_CLIP_RADIUS_DIP: i32 = 8;
/// Phase 6 kills the 36 DIP grey viewport header; WebKit starts at the 4 DIP bezel.
pub const VIEWPORT_HEADER_DIP: i32 = 0;
pub const CAPTION_CAPSULE_WIDTH_DIP: i32 = 74;
pub const CAPTION_CAPSULE_HEIGHT_DIP: i32 = 24;
pub const CAPTION_CAPSULE_RADIUS_DIP: i32 = 12;
pub const CAPTION_CAPSULE_INSET_DIP: i32 = 10;
pub const ASK_GORK_ANCHOR_X_DIP: i32 = 226;
pub const ZEN_VIEWPORT_SHADOW_ALPHA: f32 = 0.24;
pub const MIN_WINDOW_WIDTH_DIP: i32 = 800;
pub const MIN_WINDOW_HEIGHT_DIP: i32 = 600;
pub const DEFAULT_WINDOW_WIDTH_DIP: i32 = 1120;
pub const DEFAULT_WINDOW_HEIGHT_DIP: i32 = 720;
pub const OMNIBAR_HEIGHT_DIP: i32 = 32;
pub const OMNIBAR_MIN_WIDTH_DIP: i32 = 280;
pub const OMNIBAR_MAX_WIDTH_DIP: i32 = 680;
pub const CAPTION_BUTTON_WIDTH_DIP: i32 = 22;
pub const CAPTION_BUTTON_HEIGHT_DIP: i32 = 22;
pub const CAPTION_BUTTON_GAP_DIP: i32 = 4;
pub const CAPTION_RIGHT_INSET_DIP: i32 = 12;
pub const HAIRLINE_DIP: i32 = 1;
pub const COMPACT_HOVER_EDGE_DIP: i32 = 4;
pub const SPLIT_DIVIDER_DIP: i32 = 6;
pub const SPLIT_RATIO_MIN: f32 = 0.2;
pub const SPLIT_RATIO_MAX: f32 = 0.8;
pub const SPLIT_PANE_MIN_DIP: i32 = 160;
pub const GLANCE_WIDTH_RATIO: f32 = 0.85;
pub const GLANCE_HEIGHT_RATIO: f32 = 0.85;
pub const GLANCE_HEADER_DIP: i32 = 36;
pub const GLANCE_CARD_RADIUS_DIP: i32 = 14;
pub const SIDEBAR_FOLDER_INDENT_DIP: i32 = 14;
pub const ACTION_PILL_RADIUS_DIP: i32 = 10;
pub const OMNIBAR_PILL_RADIUS_DIP: i32 = 8;
pub const SETTINGS_WIDTH_DIP: i32 = 460;
pub const ASK_GORK_WIDTH_DIP: i32 = 380;
pub const PASSWORDS_WIDTH_DIP: i32 = 360;
pub const FEEDBACK_WIDTH_DIP: i32 = 480;
pub const MODAL_RADIUS_DIP: i32 = 14;
pub const MODAL_PAD_DIP: i32 = 16;
pub const MODAL_SECTION_GAP_DIP: i32 = 12;

/// Gork Emerald, default custom workspace dot (`#10CE6A`).
pub const GORK_EMERALD_RGB: (u8, u8, u8) = (0x10, 0xCE, 0x6A);
/// Brighter emerald used for hover / luminous accents (`#2EE885`).
pub const GORK_EMERALD_BRIGHT_RGB: (u8, u8, u8) = (0x2E, 0xE8, 0x85);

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

impl ContentRect {
    pub fn right(self) -> i32 {
        self.x + self.width
    }

    pub fn bottom(self) -> i32 {
        self.y + self.height
    }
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
        GLASS_RIM_DIP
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

    pub fn sidebar_card_rect(self, window: WindowMetrics) -> ContentRect {
        let width = self.sidebar_width();
        if width <= 0 {
            return ContentRect {
                x: 0,
                y: 0,
                width: 0,
                height: window.height_dip.max(0),
            };
        }
        // Fused into the single frosted window: no outer card inset or grey frame.
        ContentRect {
            x: 0,
            y: 0,
            width,
            height: window.height_dip.max(0),
        }
    }

    pub fn viewport_card_rect(self, window: WindowMetrics) -> ContentRect {
        let rim = self.glass_rim_dip();
        let sidebar = self.sidebar_card_rect(window);
        let gutter = if sidebar.width > 0 {
            GLASS_GUTTER_DIP
        } else {
            rim
        };
        let x = if sidebar.width > 0 {
            sidebar.right() + gutter
        } else {
            rim
        };
        let y = rim + self.header_height_dip();
        ContentRect {
            x,
            y,
            width: (window.width_dip - x - rim).max(0),
            height: (window.height_dip - y - rim).max(0),
        }
    }

    /// WebKit2 child HWND fills the 4 DIP rounded viewport; no grey header inset.
    pub fn web_content_rect(self, window: WindowMetrics) -> ContentRect {
        self.viewport_card_rect(window)
    }

    pub fn caption_capsule_rect(self, window: WindowMetrics) -> ContentRect {
        let buttons = self.caption_button_rects(window);
        ContentRect {
            x: buttons[0].x,
            y: buttons[0].y,
            width: (buttons[2].right() - buttons[0].x).max(CAPTION_CAPSULE_WIDTH_DIP),
            height: (buttons[2].bottom() - buttons[0].y).max(CAPTION_CAPSULE_HEIGHT_DIP),
        }
    }

    /// Zen order: Close, Minimize, Maximize/Fullscreen in the sidebar top-left.
    pub fn caption_button_rects(self, _window: WindowMetrics) -> [ContentRect; 3] {
        let w = CAPTION_BUTTON_WIDTH_DIP;
        let h = CAPTION_BUTTON_HEIGHT_DIP;
        if self.tab_layout == TabLayout::Vertical && self.sidebar == SidebarMode::Rail {
            let x = 13;
            let y0 = SIDEBAR_CAPTION_TOP_DIP;
            return [
                ContentRect {
                    x,
                    y: y0,
                    width: w,
                    height: h,
                },
                ContentRect {
                    x,
                    y: y0 + h + 2,
                    width: w,
                    height: h,
                },
                ContentRect {
                    x,
                    y: y0 + (h + 2) * 2,
                    width: w,
                    height: h,
                },
            ];
        }
        let x0 = if self.sidebar_width() > 0 {
            SIDEBAR_PAD_DIP
        } else {
            8
        };
        let y = SIDEBAR_CAPTION_TOP_DIP;
        [
            ContentRect {
                x: x0,
                y,
                width: w,
                height: h,
            },
            ContentRect {
                x: x0 + w + CAPTION_BUTTON_GAP_DIP,
                y,
                width: w,
                height: h,
            },
            ContentRect {
                x: x0 + (w + CAPTION_BUTTON_GAP_DIP) * 2,
                y,
                width: w,
                height: h,
            },
        ]
    }

    fn sidebar_inner_x(self) -> i32 {
        SIDEBAR_PAD_DIP
    }

    fn sidebar_inner_width(self) -> i32 {
        (self.sidebar_width() - SIDEBAR_PAD_DIP * 2).max(24)
    }

    pub fn brand_header_rect(self, window: WindowMetrics) -> ContentRect {
        let card = self.sidebar_card_rect(window);
        ContentRect {
            x: card.x + SIDEBAR_PAD_DIP,
            y: SIDEBAR_BRAND_TOP_PAD_DIP,
            width: (card.width - SIDEBAR_PAD_DIP * 2).max(0),
            height: SIDEBAR_NAV_ROW_DIP,
        }
    }

    pub fn action_pill_rect(self, window: WindowMetrics) -> ContentRect {
        self.brand_header_rect(window)
    }

    pub fn omnibar_rect(self, window: WindowMetrics) -> ContentRect {
        match self.tab_layout {
            TabLayout::Vertical => {
                let pill = self.action_pill_rect(window);
                ContentRect {
                    x: pill.x,
                    y: pill.bottom() + SIDEBAR_OMNIBAR_TOP_GAP_DIP,
                    width: pill.width.max(24),
                    height: SIDEBAR_OMNIBAR_HEIGHT_DIP,
                }
            }
            TabLayout::Horizontal => {
                let caption = CAPTION_BUTTON_WIDTH_DIP * 3 + CAPTION_RIGHT_INSET_DIP;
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
        SIDEBAR_BRAND_TOP_PAD_DIP
            + SIDEBAR_NAV_ROW_DIP
            + SIDEBAR_OMNIBAR_TOP_GAP_DIP
            + SIDEBAR_OMNIBAR_HEIGHT_DIP
            + SIDEBAR_ESSENTIALS_TOP_GAP_DIP
    }

    /// Full 3×2 Essentials grid, aligned with the painted tiles.
    pub fn essentials_grid_rect(self) -> ContentRect {
        let tiles_w = ESSENTIAL_TILE_W_DIP * 3 + ESSENTIAL_GAP_DIP * 2;
        let inner = self.sidebar_inner_width();
        let x = self.sidebar_inner_x() + ((inner - tiles_w) / 2).max(0);
        ContentRect {
            x,
            y: self.essentials_origin_y(),
            width: tiles_w,
            height: ESSENTIAL_TILE_H_DIP * 2 + ESSENTIAL_GAP_DIP,
        }
    }

    pub fn essential_tile_rect(self, index: usize) -> ContentRect {
        let grid = self.essentials_grid_rect();
        let col = (index % 3) as i32;
        let row = (index / 3) as i32;
        ContentRect {
            x: grid.x + col * (ESSENTIAL_TILE_W_DIP + ESSENTIAL_GAP_DIP),
            y: grid.y + row * (ESSENTIAL_TILE_H_DIP + ESSENTIAL_GAP_DIP),
            width: ESSENTIAL_TILE_W_DIP,
            height: ESSENTIAL_TILE_H_DIP,
        }
    }

    pub fn workspace_label_rect(self, has_essentials: bool) -> ContentRect {
        let mut y = self.essentials_origin_y();
        if has_essentials {
            y += ESSENTIAL_TILE_H_DIP * 2 + ESSENTIAL_GAP_DIP;
        }
        y += SIDEBAR_WORKSPACE_TOP_GAP_DIP;
        ContentRect {
            x: self.sidebar_inner_x(),
            y,
            width: self.sidebar_inner_width(),
            height: SIDEBAR_WORKSPACE_LABEL_DIP,
        }
    }

    pub fn vertical_tab_row_rect(self, index: usize, has_essentials: bool) -> ContentRect {
        let y = self.vertical_tab_strip_y(has_essentials)
            + (index as i32) * (SIDEBAR_TAB_ROW_DIP + SIDEBAR_TAB_GAP_DIP);
        ContentRect {
            x: self.sidebar_inner_x(),
            y,
            width: self.sidebar_inner_width(),
            height: SIDEBAR_TAB_ROW_DIP,
        }
    }

    /// Y origin of the vertical tab strip, below the 3×2 Essentials grid and workspace header.
    pub fn vertical_tab_strip_y(self, has_essentials: bool) -> i32 {
        self.workspace_label_rect(has_essentials).bottom() + SIDEBAR_WORKSPACE_BOTTOM_DIP
    }

    pub fn new_tab_row_rect(self, tab_count: usize, has_essentials: bool) -> ContentRect {
        let last = if tab_count == 0 {
            self.vertical_tab_strip_y(has_essentials)
        } else {
            self.vertical_tab_row_rect(tab_count - 1, has_essentials)
                .bottom()
        };
        ContentRect {
            x: self.sidebar_inner_x(),
            y: last + SIDEBAR_NEW_TAB_GAP_DIP,
            width: self.sidebar_inner_width(),
            height: SIDEBAR_NEW_TAB_DIP,
        }
    }

    pub fn media_player_rect(self, window: WindowMetrics, visible: bool) -> ContentRect {
        if !visible {
            return ContentRect {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            };
        }
        let footer = self.footer_rect(window);
        ContentRect {
            x: footer.x + SIDEBAR_PAD_DIP,
            y: (footer.y - 56).max(0),
            width: (footer.width - SIDEBAR_PAD_DIP * 2).max(0),
            height: 52,
        }
    }

    pub fn media_player_buttons(self, window: WindowMetrics, visible: bool) -> [ContentRect; 4] {
        let player = self.media_player_rect(window, visible);
        let btn = 22;
        let y = player.y + 26;
        let start = player.right() - btn * 4 - 8;
        [
            ContentRect {
                x: start,
                y,
                width: btn,
                height: btn,
            },
            ContentRect {
                x: start + btn,
                y,
                width: btn,
                height: btn,
            },
            ContentRect {
                x: start + btn * 2,
                y,
                width: btn,
                height: btn,
            },
            ContentRect {
                x: start + btn * 3,
                y,
                width: btn,
                height: btn,
            },
        ]
    }

    pub fn footer_rect(self, window: WindowMetrics) -> ContentRect {
        let card = self.sidebar_card_rect(window);
        ContentRect {
            x: card.x,
            y: (card.bottom() - SIDEBAR_FOOTER_DIP - self.glass_rim_dip()).max(0),
            width: card.width,
            height: SIDEBAR_FOOTER_DIP,
        }
    }

    pub fn sidebar_row_rect(
        self,
        index: usize,
        has_essentials: bool,
        indent_dip: i32,
    ) -> ContentRect {
        let mut row = self.vertical_tab_row_rect(index, has_essentials);
        let indent = indent_dip.max(0);
        row.x += indent;
        row.width = (row.width - indent).max(24);
        row
    }
}

/// Clamp a split ratio into the usable pane range.
pub fn clamp_split_ratio(ratio: f32) -> f32 {
    if !ratio.is_finite() {
        0.5
    } else {
        ratio.clamp(SPLIT_RATIO_MIN, SPLIT_RATIO_MAX)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitLayout {
    pub left: ContentRect,
    pub divider: ContentRect,
    pub right: ContentRect,
}

/// Side-by-side panes inside the web content rect, with a crisp vertical divider.
pub fn split_layout(content: ContentRect, ratio: f32) -> SplitLayout {
    let multi = multi_split_layout(
        content,
        crate::tabs::SplitLayoutKind::Vertical,
        2,
        ratio,
        0.5,
    );
    SplitLayout {
        left: multi.panes[0],
        divider: multi
            .dividers
            .first()
            .map(|d| d.rect)
            .unwrap_or(ContentRect {
                x: content.x,
                y: content.y,
                width: 0,
                height: content.height,
            }),
        right: multi.panes[1],
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitDivider {
    pub rect: ContentRect,
    pub vertical: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MultiSplitLayout {
    pub panes: [ContentRect; 4],
    pub pane_count: usize,
    pub dividers: [SplitDivider; 4],
    pub divider_count: usize,
}

impl MultiSplitLayout {
    pub fn divider_slice(&self) -> &[SplitDivider] {
        &self.dividers[..self.divider_count]
    }
}

fn empty_rect() -> ContentRect {
    ContentRect {
        x: 0,
        y: 0,
        width: 0,
        height: 0,
    }
}

fn clamp_pane_span(total: i32, divider: i32, ratio: f32) -> (i32, i32) {
    let usable = (total - divider).max(0);
    if usable <= 0 {
        return (0, 0);
    }
    let min = SPLIT_PANE_MIN_DIP.min(usable / 2).max(0);
    let mut first = ((usable as f32) * clamp_split_ratio(ratio)).round() as i32;
    first = first.clamp(min, (usable - min).max(min));
    (first, usable - first)
}

/// Lay out 1–4 Split View panes with draggable dividers.
pub fn multi_split_layout(
    content: ContentRect,
    kind: crate::tabs::SplitLayoutKind,
    pane_count: usize,
    ratio_x: f32,
    ratio_y: f32,
) -> MultiSplitLayout {
    let count = pane_count.clamp(1, 4);
    let mut panes = [empty_rect(); 4];
    let mut dividers = [SplitDivider {
        rect: empty_rect(),
        vertical: true,
    }; 4];
    let mut divider_count = 0usize;
    let divider = SPLIT_DIVIDER_DIP;

    match kind {
        crate::tabs::SplitLayoutKind::Horizontal if count >= 2 => {
            let (top_h, bot_h) = clamp_pane_span(content.height, divider, ratio_y);
            panes[0] = ContentRect {
                x: content.x,
                y: content.y,
                width: content.width,
                height: top_h,
            };
            dividers[0] = SplitDivider {
                rect: ContentRect {
                    x: content.x,
                    y: content.y + top_h,
                    width: content.width,
                    height: divider.min(content.height.max(0)),
                },
                vertical: false,
            };
            divider_count = 1;
            panes[1] = ContentRect {
                x: content.x,
                y: content.y + top_h + divider,
                width: content.width,
                height: bot_h,
            };
        }
        crate::tabs::SplitLayoutKind::Grid if count >= 3 => {
            let (left_w, right_w) = clamp_pane_span(content.width, divider, ratio_x);
            let (top_h, bot_h) = clamp_pane_span(content.height, divider, ratio_y);
            dividers[0] = SplitDivider {
                rect: ContentRect {
                    x: content.x + left_w,
                    y: content.y,
                    width: divider.min(content.width.max(0)),
                    height: content.height,
                },
                vertical: true,
            };
            dividers[1] = SplitDivider {
                rect: ContentRect {
                    x: content.x,
                    y: content.y + top_h,
                    width: content.width,
                    height: divider.min(content.height.max(0)),
                },
                vertical: false,
            };
            divider_count = 2;
            panes[0] = ContentRect {
                x: content.x,
                y: content.y,
                width: left_w,
                height: top_h,
            };
            panes[1] = ContentRect {
                x: content.x + left_w + divider,
                y: content.y,
                width: right_w,
                height: top_h,
            };
            if count == 3 {
                panes[2] = ContentRect {
                    x: content.x,
                    y: content.y + top_h + divider,
                    width: content.width,
                    height: bot_h,
                };
            } else {
                panes[2] = ContentRect {
                    x: content.x,
                    y: content.y + top_h + divider,
                    width: left_w,
                    height: bot_h,
                };
                panes[3] = ContentRect {
                    x: content.x + left_w + divider,
                    y: content.y + top_h + divider,
                    width: right_w,
                    height: bot_h,
                };
            }
        }
        _ => {
            if count == 1 {
                panes[0] = content;
            } else {
                let (left_w, right_w) = clamp_pane_span(content.width, divider, ratio_x);
                panes[0] = ContentRect {
                    x: content.x,
                    y: content.y,
                    width: left_w,
                    height: content.height,
                };
                dividers[0] = SplitDivider {
                    rect: ContentRect {
                        x: content.x + left_w,
                        y: content.y,
                        width: divider.min(content.width.max(0)),
                        height: content.height,
                    },
                    vertical: true,
                };
                divider_count = 1;
                panes[1] = ContentRect {
                    x: content.x + left_w + divider,
                    y: content.y,
                    width: right_w,
                    height: content.height,
                };
            }
        }
    }

    MultiSplitLayout {
        panes,
        pane_count: count,
        dividers,
        divider_count,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlanceLayout {
    pub card: ContentRect,
    pub header: ContentRect,
    pub body: ContentRect,
    pub expand_button: ContentRect,
    pub split_button: ContentRect,
    pub close_button: ContentRect,
}

/// Centered Liquid Glass Glance card covering ~80% × 82% of the viewport.
pub fn glance_layout(viewport: ContentRect) -> GlanceLayout {
    let width = ((viewport.width as f32) * GLANCE_WIDTH_RATIO).round() as i32;
    let height = ((viewport.height as f32) * GLANCE_HEIGHT_RATIO).round() as i32;
    let width = width.clamp(0, viewport.width.max(0));
    let height = height.clamp(0, viewport.height.max(0));
    let card = ContentRect {
        x: viewport.x + (viewport.width - width) / 2,
        y: viewport.y + (viewport.height - height) / 2,
        width,
        height,
    };
    let header_h = GLANCE_HEADER_DIP.min(card.height.max(0));
    let header = ContentRect {
        x: card.x,
        y: card.y,
        width: card.width,
        height: header_h,
    };
    let body = ContentRect {
        x: card.x + 8,
        y: card.y + header_h,
        width: (card.width - 16).max(0),
        height: (card.height - header_h - 8).max(0),
    };
    let close_button = ContentRect {
        x: card.x + card.width - 32,
        y: card.y + 6,
        width: 24,
        height: 24,
    };
    let split_button = ContentRect {
        x: close_button.x - 148,
        y: card.y + 6,
        width: 140,
        height: 24,
    };
    let expand_button = ContentRect {
        x: split_button.x - 108,
        y: card.y + 6,
        width: 100,
        height: 24,
    };
    GlanceLayout {
        card,
        header,
        body,
        expand_button,
        split_button,
        close_button,
    }
}

pub fn rect_contains(rect: ContentRect, x: i32, y: i32) -> bool {
    x >= rect.x && x <= rect.x + rect.width && y >= rect.y && y <= rect.y + rect.height
}

/// Default Essentials shown in the 3×2 glass grid on a fresh profile.
pub const DEFAULT_ESSENTIALS: [(&str, &str); 6] = [
    ("https://discord.com/app", "Discord"),
    ("https://kagi.com", "Kagi"),
    ("https://github.com", "GitHub"),
    ("https://www.reddit.com", "Reddit"),
    ("https://x.com", "X"),
    ("https://www.youtube.com", "YouTube"),
];
