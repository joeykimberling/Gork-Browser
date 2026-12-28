use gork_core_types::layout::{
    glance_layout, split_layout, ChromeLayout, TabLayout, WindowMetrics, ACTION_PILL_RADIUS_DIP,
    CAPTION_BUTTON_HEIGHT_DIP, CAPTION_BUTTON_WIDTH_DIP, CARD_RADIUS_DIP, DEFAULT_ESSENTIALS,
    ESSENTIAL_RADIUS_DIP, GLANCE_CARD_RADIUS_DIP, OMNIBAR_PILL_RADIUS_DIP, SIDEBAR_FOOTER_DIP,
    SIDEBAR_PAD_DIP, SIDEBAR_TAB_ACTIVE_DIP, VIEWPORT_HEADER_DIP,
};
use gork_core_types::sidebar::{sidebar_rows, SidebarRow};
use gork_core_types::{BrowserSession, SplitPane};
use windows::core::Interface;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_POINT_2F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1RenderTarget,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_HWND_RENDER_TARGET_PROPERTIES,
    D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_DEFAULT,
    D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, IsZoomed};

use crate::glass::{
    colorref, draw_text, draw_text_single_line, fill_round, floating_shadow, luminous_rim, rect,
    rgb_u8, rounded, specular_rim, stroke_round, TypeWeight,
};
use crate::theme::{
    Theme, FALLBACK_BOTTOM, FALLBACK_MID, FALLBACK_TOP, LIGHT_FALLBACK_BOTTOM, LIGHT_FALLBACK_MID,
    LIGHT_FALLBACK_TOP,
};
use crate::titlebar::{dwm_composition_enabled, scale};

/// Light compact overlay fill (`rgba(244, 246, 250, 0.92)`). Headless CI uses
/// the same RGB at full opacity so labels stay crisp without DWM Acrylic.
fn floating_sidebar_fill(theme: &Theme, opaque: bool) -> D2D1_COLOR_F {
    let (r, g, b) = if theme.dark {
        gork_core_types::DARK_GLASS_TINT_RGB
    } else {
        gork_core_types::LIGHT_GLASS_TINT_RGB
    };
    let alpha = if opaque { 1.0 } else { 0.92 };
    D2D1_COLOR_F {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: alpha,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HoverTarget {
    #[default]
    None,
    Back,
    Forward,
    Reload,
    SidebarToggle,
    Split,
    Menu,
    Omnibar,
    Essential(usize),
    Tab(usize),
    TabClose(usize),
    NewTab,
    Settings,
    AskGork,
    Shield,
    Workspace,
    Feedback,
    CaptionMin,
    CaptionMax,
    CaptionClose,
    SplitDivider,
}

pub struct ChromePainter {
    d2d: ID2D1Factory,
    dwrite: IDWriteFactory,
    target: Option<ID2D1RenderTarget>,
    hwnd_target: Option<ID2D1HwndRenderTarget>,
    shutdown: bool,
    pub private_window: bool,
}

impl ChromePainter {
    pub fn new() -> windows::core::Result<Self> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            Ok(Self {
                d2d,
                dwrite,
                target: None,
                hwnd_target: None,
                shutdown: false,
                private_window: false,
            })
        }
    }

    pub fn discard(&mut self) {
        self.target = None;
        self.hwnd_target = None;
    }

    /// Paint the Zen sidebar onto the Compact Mode floating overlay HWND.
    #[allow(clippy::too_many_arguments)]
    pub fn paint_floating_sidebar(
        &mut self,
        hwnd: HWND,
        session: &BrowserSession,
        theme: &Theme,
        omnibar_text: &str,
        omnibar_focused: bool,
        hover: HoverTarget,
        tab_scroll: i32,
    ) -> windows::core::Result<()> {
        if self.shutdown {
            return Ok(());
        }
        unsafe {
            let mut client = RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            let target = self.ensure_target(hwnd, client)?;
            target.BeginDraw();
            let opaque = gork_core_types::opaque_fallback_allowed(dwm_composition_enabled());
            // Compact overlay is WS_EX_NOACTIVATE, so DWM Acrylic stays in the
            // inactive grey state. Paint the same frosted fill as the docked
            // sidebar, stronger so text stays readable over page content.
            let frost = floating_sidebar_fill(theme, opaque);
            target.Clear(Some(&frost));
            let dpi = GetDpiForWindow(hwnd);
            let metrics = WindowMetrics {
                width_dip: unscale(client.right, dpi).max(session.chrome.sidebar_width_dip),
                height_dip: unscale(client.bottom, dpi),
            };
            let mut chrome = session.chrome;
            chrome.sidebar = session.compact.previous_sidebar;
            if chrome.sidebar == gork_core_types::layout::SidebarMode::Hidden {
                chrome.sidebar = gork_core_types::layout::SidebarMode::Expanded;
            }
            chrome.compact_overlay = true;
            self.paint_sidebar(
                &target,
                session,
                chrome,
                theme,
                metrics,
                dpi,
                omnibar_text,
                omnibar_focused,
                hover,
                tab_scroll,
            )?;
            self.paint_media_player(&target, session, chrome, theme, metrics, dpi)?;
            self.paint_caption(&target, chrome, theme, metrics, dpi, hover)?;
            target.EndDraw(None, None)?;
            Ok(())
        }
    }

    /// Drop the HWND render target and refuse to recreate it. Call while the
    /// HWND is still valid (`WM_CLOSE` / `WM_DESTROY` / `WM_NCDESTROY`).
    pub fn begin_shutdown(&mut self) {
        self.shutdown = true;
        self.discard();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        hwnd: HWND,
        session: &BrowserSession,
        theme: &Theme,
        omnibar_text: &str,
        omnibar_focused: bool,
        hover: HoverTarget,
        tab_scroll: i32,
    ) -> windows::core::Result<()> {
        if self.shutdown {
            return Ok(());
        }
        unsafe {
            let mut client = RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            let target = self.ensure_target(hwnd, client)?;
            target.BeginDraw();
            self.paint_atmosphere(&target, client, theme)?;

            let dpi = GetDpiForWindow(hwnd);
            let metrics = WindowMetrics {
                width_dip: unscale(client.right, dpi),
                height_dip: unscale(client.bottom, dpi),
            };
            let mut chrome = session.chrome;
            chrome.maximized = IsZoomed(hwnd).as_bool();

            if chrome.tab_layout == TabLayout::Vertical && chrome.sidebar_width() > 0 {
                self.paint_sidebar(
                    &target,
                    session,
                    chrome,
                    theme,
                    metrics,
                    dpi,
                    omnibar_text,
                    omnibar_focused,
                    hover,
                    tab_scroll,
                )?;
            }

            if chrome.tab_layout == TabLayout::Horizontal {
                self.paint_horizontal(&target, session, chrome, theme, metrics, dpi, omnibar_text)?;
            }

            self.paint_viewport_card(&target, session, chrome, theme, metrics, dpi, hover)?;
            self.paint_caption(&target, chrome, theme, metrics, dpi, hover)?;
            target.EndDraw(None, None)?;
            Ok(())
        }
    }

    unsafe fn paint_atmosphere(
        &self,
        target: &ID2D1RenderTarget,
        client: RECT,
        theme: &Theme,
    ) -> windows::core::Result<()> {
        let (top, mid, bot) = if theme.dark {
            (FALLBACK_TOP, FALLBACK_MID, FALLBACK_BOTTOM)
        } else {
            (
                LIGHT_FALLBACK_TOP,
                LIGHT_FALLBACK_MID,
                LIGHT_FALLBACK_BOTTOM,
            )
        };
        // True alpha 0 lets DWM Acrylic and the desktop wallpaper show through.
        target.Clear(Some(&rgb_u8(0, 0, 0, 0.0)));
        if gork_core_types::opaque_fallback_allowed(dwm_composition_enabled()) {
            // Headless / composition-off fallback only. Never paint this wash
            // over an active DWM backdrop — it would block wallpaper bleed.
            if let Ok(brush) = target.CreateSolidColorBrush(&rgb_u8(top.0, top.1, top.2, 1.0), None)
            {
                target.FillRectangle(
                    &rect(0.0, 0.0, client.right as f32, client.bottom as f32 * 0.42),
                    &brush,
                );
            }
            if let Ok(brush) = target.CreateSolidColorBrush(&rgb_u8(bot.0, bot.1, bot.2, 1.0), None)
            {
                target.FillRectangle(
                    &rect(
                        0.0,
                        client.bottom as f32 * 0.42,
                        client.right as f32,
                        client.bottom as f32,
                    ),
                    &brush,
                );
            }
            if theme.dark {
                if let Ok(brush) =
                    target.CreateSolidColorBrush(&rgb_u8(0x10, 0xCE, 0x6A, 0.07), None)
                {
                    target.FillEllipse(
                        &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                            point: D2D_POINT_2F {
                                x: client.right as f32 * 0.78,
                                y: client.bottom as f32 * 0.18,
                            },
                            radiusX: client.right as f32 * 0.28,
                            radiusY: client.bottom as f32 * 0.22,
                        },
                        &brush,
                    );
                }
            }
        }
        let _ = mid;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn paint_sidebar(
        &self,
        target: &ID2D1RenderTarget,
        session: &BrowserSession,
        chrome: ChromeLayout,
        theme: &Theme,
        metrics: WindowMetrics,
        dpi: u32,
        omnibar_text: &str,
        omnibar_focused: bool,
        hover: HoverTarget,
        tab_scroll: i32,
    ) -> windows::core::Result<()> {
        let card = chrome.sidebar_card_rect(metrics);
        let card_px = dip_rounded(card, dpi, CARD_RADIUS_DIP);
        floating_shadow(target, card_px, theme);
        fill_round(target, card_px, theme.glass_fill());
        luminous_rim(target, card_px, theme);

        if chrome.sidebar == gork_core_types::layout::SidebarMode::Rail {
            self.paint_rail(target, chrome, theme, metrics, dpi, hover)?;
            return Ok(());
        }

        self.paint_action_pill(target, chrome, theme, metrics, dpi, hover)?;
        self.paint_omnibar(
            target,
            session,
            chrome,
            theme,
            metrics,
            dpi,
            omnibar_text,
            omnibar_focused,
            hover,
        )?;
        self.paint_essentials(target, session, chrome, theme, dpi, hover)?;
        self.paint_tabs(
            target, session, chrome, theme, metrics, dpi, hover, tab_scroll,
        )?;
        self.paint_media_player(target, session, chrome, theme, metrics, dpi)?;
        self.paint_footer(target, session, chrome, theme, metrics, dpi, hover)?;
        Ok(())
    }

    unsafe fn paint_rail(
        &self,
        target: &ID2D1RenderTarget,
        chrome: ChromeLayout,
        theme: &Theme,
        metrics: WindowMetrics,
        dpi: u32,
        hover: HoverTarget,
    ) -> windows::core::Result<()> {
        let card = chrome.sidebar_card_rect(metrics);
        self.draw_orbital_mark(
            target,
            scale(card.x + 15, dpi) as f32,
            scale(card.y + 78, dpi) as f32,
            scale(18, dpi) as f32,
        );
        for (hit, icon) in gork_core_types::rail_icon_layout(chrome, metrics) {
            let kind = match hit {
                gork_core_types::LiquidSidebarHit::SidebarToggle => HoverTarget::SidebarToggle,
                gork_core_types::LiquidSidebarHit::Back => HoverTarget::Back,
                gork_core_types::LiquidSidebarHit::Forward => HoverTarget::Forward,
                gork_core_types::LiquidSidebarHit::Reload => HoverTarget::Reload,
                gork_core_types::LiquidSidebarHit::NewTab => HoverTarget::NewTab,
                gork_core_types::LiquidSidebarHit::Settings => HoverTarget::Settings,
                gork_core_types::LiquidSidebarHit::AskGork => HoverTarget::AskGork,
                _ => HoverTarget::None,
            };
            let hovered = hover == kind;
            if hovered {
                fill_round(
                    target,
                    rounded(
                        scale(icon.x, dpi) as f32,
                        scale(icon.y, dpi) as f32,
                        scale(icon.right(), dpi) as f32,
                        scale(icon.bottom(), dpi) as f32,
                        scale(8, dpi) as f32,
                    ),
                    rgb_u8(255, 255, 255, theme.pill_hover_alpha()),
                );
            }
            let cx = scale(icon.x + icon.width / 2, dpi) as f32;
            let cy = scale(icon.y + icon.height / 2, dpi) as f32;
            match kind {
                HoverTarget::Back => self.stroke_chevron(target, cx, cy, true, theme),
                HoverTarget::Forward => self.stroke_chevron(target, cx, cy, false, theme),
                HoverTarget::Reload => self.stroke_reload(target, cx, cy, theme),
                HoverTarget::NewTab => self.stroke_plus(target, cx, cy, theme),
                HoverTarget::Settings => self.stroke_gear(target, cx, cy, theme),
                HoverTarget::AskGork => self.stroke_spark(target, cx, cy, theme),
                HoverTarget::SidebarToggle => self.stroke_sidebar(target, cx, cy, theme),
                _ => {}
            }
        }
        let _ = card;
        Ok(())
    }

    #[allow(dead_code)]
    unsafe fn paint_brand(
        &self,
        target: &ID2D1RenderTarget,
        chrome: ChromeLayout,
        theme: &Theme,
        metrics: WindowMetrics,
        dpi: u32,
    ) -> windows::core::Result<()> {
        let brand = chrome.brand_header_rect(metrics);
        let icon = scale(gork_core_types::BRAND_MARK_DIP, dpi) as f32;
        self.draw_orbital_mark(
            target,
            scale(brand.x, dpi) as f32,
            scale(
                brand.y + (brand.height - gork_core_types::BRAND_MARK_DIP) / 2,
                dpi,
            ) as f32,
            icon,
        );
        draw_text(
            &self.dwrite,
            target,
            "Gork Browser",
            rect(
                scale(brand.x + 26, dpi) as f32,
                scale(brand.y, dpi) as f32,
                scale(brand.right(), dpi) as f32,
                scale(brand.bottom(), dpi) as f32,
            ),
            colorref(theme.text, theme.text_alpha()),
            13.0,
            TypeWeight::Semibold,
            false,
        )
    }

    unsafe fn paint_action_pill(
        &self,
        target: &ID2D1RenderTarget,
        chrome: ChromeLayout,
        theme: &Theme,
        metrics: WindowMetrics,
        dpi: u32,
        hover: HoverTarget,
    ) -> windows::core::Result<()> {
        let pill = chrome.action_pill_rect(metrics);
        self.draw_orbital_mark(
            target,
            scale(pill.x, dpi) as f32,
            scale(pill.y + (pill.height - 18) / 2, dpi) as f32,
            scale(18, dpi) as f32,
        );
        let slots = action_slot_centers(pill);
        for (i, (cx, cy)) in slots.iter().enumerate() {
            let kind = match i {
                0 => HoverTarget::Back,
                1 => HoverTarget::Forward,
                2 => HoverTarget::Reload,
                3 => HoverTarget::SidebarToggle,
                4 => HoverTarget::Split,
                _ => HoverTarget::Menu,
            };
            if matches!(kind, HoverTarget::Split | HoverTarget::Menu) {
                continue;
            }
            if hover == kind {
                fill_round(
                    target,
                    rounded(
                        scale(*cx - 13, dpi) as f32,
                        scale(*cy - 13, dpi) as f32,
                        scale(*cx + 13, dpi) as f32,
                        scale(*cy + 13, dpi) as f32,
                        scale(6, dpi) as f32,
                    ),
                    theme.tile_fill(true),
                );
            }
            let px = scale(*cx, dpi) as f32;
            let py = scale(*cy, dpi) as f32;
            match kind {
                HoverTarget::Back => self.stroke_chevron(target, px, py, true, theme),
                HoverTarget::Forward => self.stroke_chevron(target, px, py, false, theme),
                HoverTarget::Reload => self.stroke_reload(target, px, py, theme),
                HoverTarget::SidebarToggle => self.stroke_sidebar(target, px, py, theme),
                HoverTarget::Split | HoverTarget::Menu => {}
                _ => {}
            }
        }
        let _ = ACTION_PILL_RADIUS_DIP;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn paint_omnibar(
        &self,
        target: &ID2D1RenderTarget,
        session: &BrowserSession,
        chrome: ChromeLayout,
        theme: &Theme,
        metrics: WindowMetrics,
        dpi: u32,
        omnibar_text: &str,
        omnibar_focused: bool,
        hover: HoverTarget,
    ) -> windows::core::Result<()> {
        let omni = chrome.omnibar_rect(metrics);
        let shape = dip_rounded(omni, dpi, OMNIBAR_PILL_RADIUS_DIP);
        fill_round(
            target,
            shape,
            theme.tile_fill(hover == HoverTarget::Omnibar || omnibar_focused),
        );
        luminous_rim(target, shape, theme);
        if omnibar_focused {
            stroke_round(target, shape, colorref(theme.accent, 0.85), 1.0);
        }
        self.stroke_search(
            target,
            scale(omni.x + 17, dpi) as f32,
            scale(omni.y + omni.height / 2, dpi) as f32,
            theme,
        );
        if !omnibar_focused {
            let label = if omnibar_text.is_empty() {
                "Search with Kagi or enter address"
            } else {
                omnibar_text
            };
            draw_text_single_line(
                &self.dwrite,
                target,
                label,
                rect(
                    scale(omni.x + 32, dpi) as f32,
                    scale(omni.y, dpi) as f32,
                    scale(omni.right() - 28, dpi) as f32,
                    scale(omni.bottom(), dpi) as f32,
                ),
                colorref(theme.omnibar_text(), theme.text_alpha()),
                12.5,
                TypeWeight::Regular,
                false,
            )?;
        }
        let badge = if self.private_window {
            "Private".to_string()
        } else {
            session
                .active_tab()
                .map(|tab| {
                    gork_core_types::containers::ContainerStore::default()
                        .display_name(&tab.container_id)
                })
                .unwrap_or_else(|| "Personal".into())
        };
        draw_text_single_line(
            &self.dwrite,
            target,
            &badge,
            rect(
                scale(omni.right() - 78, dpi) as f32,
                scale(omni.y, dpi) as f32,
                scale(omni.right() - 22, dpi) as f32,
                scale(omni.bottom(), dpi) as f32,
            ),
            colorref(theme.accent, 0.9),
            10.0,
            TypeWeight::Medium,
            false,
        )?;
        self.stroke_split(
            target,
            scale(omni.right() - 16, dpi) as f32,
            scale(omni.y + omni.height / 2, dpi) as f32,
            theme,
        );
        Ok(())
    }

    unsafe fn paint_essentials(
        &self,
        target: &ID2D1RenderTarget,
        session: &BrowserSession,
        chrome: ChromeLayout,
        theme: &Theme,
        dpi: u32,
        hover: HoverTarget,
    ) -> windows::core::Result<()> {
        for (i, default) in DEFAULT_ESSENTIALS.iter().enumerate() {
            let tile = chrome.essential_tile_rect(i);
            let shape = dip_rounded(tile, dpi, ESSENTIAL_RADIUS_DIP);
            fill_round(
                target,
                shape,
                theme.tile_fill(hover == HoverTarget::Essential(i)),
            );
            specular_rim(target, shape, theme);
            let title = session
                .essentials
                .get(i)
                .map(|e| e.title.as_str())
                .unwrap_or(default.1);
            self.draw_essential_icon(
                target,
                title,
                scale(tile.x + tile.width / 2, dpi) as f32,
                scale(tile.y + tile.height / 2, dpi) as f32,
                scale(gork_core_types::ESSENTIAL_ICON_DIP, dpi) as f32,
                theme,
            );
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn paint_tabs(
        &self,
        target: &ID2D1RenderTarget,
        session: &BrowserSession,
        chrome: ChromeLayout,
        theme: &Theme,
        metrics: WindowMetrics,
        dpi: u32,
        hover: HoverTarget,
        tab_scroll: i32,
    ) -> windows::core::Result<()> {
        let has_essentials = true;
        let label = chrome.workspace_label_rect(has_essentials);
        self.fill_ellipse(
            target,
            scale(label.x + 7, dpi) as f32,
            scale(label.y - tab_scroll + 7, dpi) as f32,
            scale(7, dpi) as f32,
            colorref(theme.accent_bright, 0.96),
        );
        draw_text(
            &self.dwrite,
            target,
            session.workspace_name(),
            rect(
                scale(label.x + 20, dpi) as f32,
                scale(label.y - tab_scroll, dpi) as f32,
                scale(label.right(), dpi) as f32,
                scale(label.bottom() - tab_scroll, dpi) as f32,
            ),
            colorref(theme.secondary, theme.secondary_alpha()),
            12.0,
            TypeWeight::Medium,
            false,
        )?;
        if self.private_window {
            draw_text(
                &self.dwrite,
                target,
                "Private",
                rect(
                    scale(label.right() - 62, dpi) as f32,
                    scale(label.y - tab_scroll, dpi) as f32,
                    scale(label.right(), dpi) as f32,
                    scale(label.bottom() - tab_scroll, dpi) as f32,
                ),
                colorref(theme.accent_bright, 0.96),
                11.0,
                TypeWeight::Medium,
                false,
            )?;
        }

        let footer_top = if session.media_tab.is_some() {
            chrome.media_player_rect(metrics, true).y
        } else {
            chrome.footer_rect(metrics).y
        };
        for (index, row_model) in sidebar_rows(session).into_iter().enumerate() {
            let mut row = chrome.sidebar_row_rect(index, has_essentials, row_model.indent_dip());
            row.y -= tab_scroll;
            if row.bottom() < chrome.vertical_tab_strip_y(true) || row.y > footer_top - 36 {
                continue;
            }
            match row_model {
                SidebarRow::PinnedDivider => {
                    if let Ok(brush) = target.CreateSolidColorBrush(
                        &colorref(theme.hairline, theme.hairline_alpha()),
                        None,
                    ) {
                        target.DrawLine(
                            windows::Win32::Graphics::Direct2D::Common::D2D_POINT_2F {
                                x: scale(row.x + 8, dpi) as f32,
                                y: scale(row.y + row.height / 2, dpi) as f32,
                            },
                            windows::Win32::Graphics::Direct2D::Common::D2D_POINT_2F {
                                x: scale(row.right() - 8, dpi) as f32,
                                y: scale(row.y + row.height / 2, dpi) as f32,
                            },
                            &brush,
                            1.0,
                            None,
                        );
                    }
                }
                SidebarRow::Folder {
                    name,
                    collapsed,
                    tab_count,
                    ..
                } => {
                    fill_round(
                        target,
                        dip_rounded(row, dpi, 8),
                        rgb_u8(255, 255, 255, theme.pill_fill_alpha()),
                    );
                    let chevron = if collapsed { "▸" } else { "▾" };
                    draw_text(
                        &self.dwrite,
                        target,
                        &format!("{chevron}  {name}   {tab_count}"),
                        dip_text_rect(row, dpi, 10.0, 0.0),
                        colorref(theme.text, theme.text_alpha()),
                        13.0,
                        TypeWeight::Medium,
                        false,
                    )?;
                }
                SidebarRow::LiveFolder {
                    name,
                    collapsed,
                    item_count,
                    ..
                } => {
                    fill_round(
                        target,
                        dip_rounded(row, dpi, 8),
                        rgb_u8(255, 255, 255, theme.pill_fill_alpha()),
                    );
                    let chevron = if collapsed { "▸" } else { "▾" };
                    draw_text(
                        &self.dwrite,
                        target,
                        &format!("{chevron}  {name}   {item_count}  ↻"),
                        dip_text_rect(row, dpi, 10.0, 0.0),
                        colorref(theme.text, theme.text_alpha()),
                        13.0,
                        TypeWeight::Medium,
                        false,
                    )?;
                }
                SidebarRow::LiveItem { title, .. } => {
                    draw_text(
                        &self.dwrite,
                        target,
                        &title,
                        dip_text_rect(row, dpi, 18.0, 0.0),
                        colorref(theme.text, theme.text_alpha()),
                        12.0,
                        TypeWeight::Regular,
                        false,
                    )?;
                }
                SidebarRow::Tab { tab_id, pinned, .. } => {
                    let tab = session.tab(tab_id);
                    let title = tab.map(|t| t.title.as_str()).unwrap_or("New Tab");
                    let unloaded = tab.map(|t| t.sleeping).unwrap_or(false);
                    let active = session.active == Some(tab_id);
                    if pinned && !unloaded {
                        draw_text(
                            &self.dwrite,
                            target,
                            "•",
                            rect(
                                scale(row.x + 8, dpi) as f32,
                                scale(row.y, dpi) as f32,
                                scale(row.x + 18, dpi) as f32,
                                scale(row.bottom(), dpi) as f32,
                            ),
                            colorref(theme.accent, 0.9),
                            12.0,
                            TypeWeight::Medium,
                            false,
                        )?;
                    }
                    let hovered = matches!(hover, HoverTarget::Tab(i) | HoverTarget::TabClose(i) if i == index);
                    if active {
                        let mut active_row = row;
                        active_row.height = SIDEBAR_TAB_ACTIVE_DIP;
                        fill_round(
                            target,
                            dip_rounded(active_row, dpi, 8),
                            rgb_u8(255, 255, 255, theme.pill_active_alpha()),
                        );
                        specular_rim(target, dip_rounded(active_row, dpi, 8), theme);
                        fill_round(
                            target,
                            rounded(
                                scale(active_row.x + 6, dpi) as f32,
                                scale(active_row.y + 9, dpi) as f32,
                                scale(active_row.x + 6, dpi) as f32
                                    + gork_core_types::ACTIVE_TAB_ACCENT_W_DIP
                                        * (dpi as f32 / 96.0),
                                scale(active_row.y + 9, dpi) as f32
                                    + gork_core_types::ACTIVE_TAB_ACCENT_H_DIP
                                        * (dpi as f32 / 96.0),
                                1.2,
                            ),
                            colorref(theme.accent, 0.98),
                        );
                    } else if hovered {
                        fill_round(
                            target,
                            dip_rounded(row, dpi, 8),
                            rgb_u8(255, 255, 255, theme.pill_hover_alpha()),
                        );
                    } else {
                        fill_round(
                            target,
                            rounded(
                                scale(row.x + 8, dpi) as f32,
                                scale(row.y + 9, dpi) as f32,
                                scale(row.x + 10, dpi) as f32,
                                scale(row.y + 23, dpi) as f32,
                                1.0,
                            ),
                            rgb_u8(255, 255, 255, 0.38),
                        );
                    }
                    if let Some(tab) = tab {
                        let (r, g, b) = gork_core_types::containers::ContainerStore::default()
                            .color_for(&tab.container_id);
                        self.fill_ellipse(
                            target,
                            scale(row.x + 14, dpi) as f32,
                            scale(row.y + row.height / 2, dpi) as f32,
                            scale(3, dpi) as f32,
                            rgb_u8(r, g, b, 0.95),
                        );
                    }
                    draw_text(
                        &self.dwrite,
                        target,
                        title,
                        dip_text_rect(row, dpi, 20.0, 28.0),
                        colorref(
                            theme.text,
                            if unloaded {
                                theme.text_alpha() * 0.45
                            } else {
                                theme.text_alpha()
                            },
                        ),
                        13.0,
                        if active {
                            TypeWeight::Medium
                        } else {
                            TypeWeight::Regular
                        },
                        false,
                    )?;
                    if unloaded {
                        draw_text(
                            &self.dwrite,
                            target,
                            "◌",
                            rect(
                                scale(row.x + 8, dpi) as f32,
                                scale(row.y, dpi) as f32,
                                scale(row.x + 20, dpi) as f32,
                                scale(row.bottom(), dpi) as f32,
                            ),
                            colorref(theme.secondary, theme.secondary_alpha() * 0.7),
                            11.0,
                            TypeWeight::Regular,
                            false,
                        )?;
                    }
                    if active || hovered {
                        let cx = scale(row.right() - 16, dpi) as f32;
                        let cy = scale(row.y + row.height / 2, dpi) as f32;
                        let ink = colorref(theme.text, theme.text_alpha());
                        self.stroke_line(target, cx - 4.5, cy - 4.5, cx + 4.5, cy + 4.5, ink);
                        self.stroke_line(target, cx + 4.5, cy - 4.5, cx - 4.5, cy + 4.5, ink);
                    } else {
                        draw_text(
                            &self.dwrite,
                            target,
                            "›",
                            rect(
                                scale(row.right() - 26, dpi) as f32,
                                scale(row.y, dpi) as f32,
                                scale(row.right() - 6, dpi) as f32,
                                scale(row.bottom(), dpi) as f32,
                            ),
                            colorref(theme.secondary, theme.secondary_alpha()),
                            13.0,
                            TypeWeight::Regular,
                            true,
                        )?;
                    }
                }
            }
        }

        let mut new_tab = chrome.new_tab_row_rect(sidebar_rows(session).len(), true);
        new_tab.y -= tab_scroll;
        if hover == HoverTarget::NewTab {
            fill_round(
                target,
                dip_rounded(new_tab, dpi, 8),
                rgb_u8(255, 255, 255, theme.pill_hover_alpha()),
            );
        }
        self.stroke_plus(
            target,
            scale(new_tab.x + 14, dpi) as f32,
            scale(new_tab.y + new_tab.height / 2, dpi) as f32,
            theme,
        );
        draw_text(
            &self.dwrite,
            target,
            "New Tab",
            dip_text_rect(new_tab, dpi, 28.0, 0.0),
            colorref(theme.secondary, theme.secondary_alpha()),
            13.0,
            TypeWeight::Regular,
            false,
        )?;
        Ok(())
    }

    unsafe fn paint_media_player(
        &self,
        target: &ID2D1RenderTarget,
        session: &BrowserSession,
        chrome: ChromeLayout,
        theme: &Theme,
        metrics: WindowMetrics,
        dpi: u32,
    ) -> windows::core::Result<()> {
        let Some(tab_id) = session.media_tab else {
            return Ok(());
        };
        let player = chrome.media_player_rect(metrics, true);
        fill_round(target, dip_rounded(player, dpi, 10), theme.glass_fill());
        let tab = session.tab(tab_id);
        let title = tab
            .map(|item| {
                if item.title.is_empty() {
                    item.url.as_str()
                } else {
                    item.title.as_str()
                }
            })
            .unwrap_or("Media");
        draw_text(
            &self.dwrite,
            target,
            title,
            rect(
                scale(player.x + 8, dpi) as f32,
                scale(player.y + 4, dpi) as f32,
                scale(player.right() - 8, dpi) as f32,
                scale(player.y + 24, dpi) as f32,
            ),
            colorref(theme.text, theme.text_alpha()),
            12.0,
            TypeWeight::Medium,
            false,
        )?;
        let labels = [
            if session.media_playing { "⏸" } else { "▶" },
            if session.media_muted { "🔇" } else { "🔊" },
            "↗",
            "PiP",
        ];
        for (index, button) in chrome
            .media_player_buttons(metrics, true)
            .into_iter()
            .enumerate()
        {
            draw_text(
                &self.dwrite,
                target,
                labels[index],
                rect(
                    scale(button.x, dpi) as f32,
                    scale(button.y, dpi) as f32,
                    scale(button.right(), dpi) as f32,
                    scale(button.bottom(), dpi) as f32,
                ),
                colorref(theme.text, theme.text_alpha()),
                11.0,
                TypeWeight::Medium,
                false,
            )?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn paint_footer(
        &self,
        target: &ID2D1RenderTarget,
        session: &BrowserSession,
        chrome: ChromeLayout,
        theme: &Theme,
        metrics: WindowMetrics,
        dpi: u32,
        hover: HoverTarget,
    ) -> windows::core::Result<()> {
        let footer = chrome.footer_rect(metrics);
        let hair = if theme.dark {
            colorref(theme.specular, theme.hairline_alpha())
        } else {
            colorref(theme.hairline, theme.hairline_alpha())
        };
        if let Ok(brush) = target.CreateSolidColorBrush(&hair, None) {
            target.DrawLine(
                D2D_POINT_2F {
                    x: scale(footer.x + SIDEBAR_PAD_DIP, dpi) as f32,
                    y: scale(footer.y, dpi) as f32,
                },
                D2D_POINT_2F {
                    x: scale(footer.right() - SIDEBAR_PAD_DIP, dpi) as f32,
                    y: scale(footer.y, dpi) as f32,
                },
                &brush,
                1.0,
                None,
            );
        }
        let cy = footer.y + footer.height / 2;
        let items = [
            (HoverTarget::Settings, footer.x + 28),
            (HoverTarget::AskGork, footer.x + 64),
            (HoverTarget::Shield, footer.right() - 64),
            (HoverTarget::Feedback, footer.right() - 28),
        ];
        for (kind, x) in items {
            if hover == kind {
                fill_round(
                    target,
                    rounded(
                        scale(x - 14, dpi) as f32,
                        scale(cy - 14, dpi) as f32,
                        scale(x + 14, dpi) as f32,
                        scale(cy + 14, dpi) as f32,
                        scale(8, dpi) as f32,
                    ),
                    rgb_u8(255, 255, 255, theme.pill_hover_alpha()),
                );
            }
            let px = scale(x, dpi) as f32;
            let py = scale(cy, dpi) as f32;
            match kind {
                HoverTarget::Settings => self.stroke_gear(target, px, py, theme),
                HoverTarget::AskGork => self.stroke_spark(target, px, py, theme),
                HoverTarget::Shield => self.stroke_shield(target, px, py, theme),
                HoverTarget::Feedback => self.stroke_tray(target, px, py, theme),
                _ => {}
            }
        }
        let dots_cx = footer.x + footer.width / 2;
        if hover == HoverTarget::Workspace {
            fill_round(
                target,
                rounded(
                    scale(dots_cx - 22, dpi) as f32,
                    scale(cy - 14, dpi) as f32,
                    scale(dots_cx + 22, dpi) as f32,
                    scale(cy + 14, dpi) as f32,
                    scale(8, dpi) as f32,
                ),
                rgb_u8(255, 255, 255, theme.pill_hover_alpha()),
            );
        }
        let count = session.workspaces.len().max(1);
        let active = session.active_workspace;
        let total_w = (count as i32 - 1) * 12;
        let start = dots_cx - total_w / 2;
        for i in 0..count {
            let r = if i == active { 3.5 } else { 3.0 };
            if let Ok(brush) = target.CreateSolidColorBrush(
                &if i == active {
                    colorref(theme.accent, 0.95)
                } else {
                    rgb_u8(255, 255, 255, 0.38)
                },
                None,
            ) {
                target.FillEllipse(
                    &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                        point: D2D_POINT_2F {
                            x: scale(start + i as i32 * 12, dpi) as f32,
                            y: scale(cy, dpi) as f32,
                        },
                        radiusX: r,
                        radiusY: r,
                    },
                    &brush,
                );
            }
        }
        let _ = SIDEBAR_FOOTER_DIP;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn paint_horizontal(
        &self,
        target: &ID2D1RenderTarget,
        session: &BrowserSession,
        chrome: ChromeLayout,
        theme: &Theme,
        metrics: WindowMetrics,
        dpi: u32,
        omnibar_text: &str,
    ) -> windows::core::Result<()> {
        let header_h = scale(chrome.header_height_dip().max(VIEWPORT_HEADER_DIP), dpi);
        fill_round(
            target,
            rounded(
                scale(chrome.glass_rim_dip(), dpi) as f32,
                scale(chrome.glass_rim_dip(), dpi) as f32,
                scale(metrics.width_dip - chrome.glass_rim_dip(), dpi) as f32,
                header_h as f32 + scale(chrome.glass_rim_dip(), dpi) as f32,
                scale(12, dpi) as f32,
            ),
            rgb_u8(255, 255, 255, theme.pill_fill_alpha()),
        );
        let mut x = 12.0;
        for tab in &session.tabs {
            let w = 140.0;
            let row = rect(x, 8.0, x + w, header_h as f32 - 4.0);
            if session.active == Some(tab.id) {
                fill_round(
                    target,
                    rounded(row.left, row.top, row.right, row.bottom, 8.0),
                    rgb_u8(255, 255, 255, theme.pill_active_alpha()),
                );
            }
            draw_text(
                &self.dwrite,
                target,
                &tab.title,
                row,
                colorref(theme.text, theme.text_alpha()),
                13.0,
                TypeWeight::Regular,
                false,
            )?;
            x += w + 4.0;
        }
        let _ = (omnibar_text, dpi);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn paint_viewport_card(
        &self,
        target: &ID2D1RenderTarget,
        session: &BrowserSession,
        chrome: ChromeLayout,
        theme: &Theme,
        metrics: WindowMetrics,
        dpi: u32,
        hover: HoverTarget,
    ) -> windows::core::Result<()> {
        let card = chrome.viewport_card_rect(metrics);
        let shape = dip_rounded(card, dpi, CARD_RADIUS_DIP);
        floating_shadow(target, shape, theme);
        luminous_rim(target, shape, theme);

        let content = chrome.web_content_rect(metrics);
        // HWND render targets keep WebKit2 child HWNDs visible through WS_CLIPCHILDREN.
        // Never punch a DirectComposition hole over those child windows.
        if let Some(split) = &session.split {
            let panes = split_layout(content, split.ratio);
            let divider = panes.divider;
            fill_round(
                target,
                rounded(
                    scale(divider.x + 1, dpi) as f32,
                    scale(divider.y + 8, dpi) as f32,
                    scale(divider.right() - 1, dpi) as f32,
                    scale(divider.bottom() - 8, dpi) as f32,
                    3.0,
                ),
                if hover == HoverTarget::SplitDivider {
                    rgb_u8(255, 255, 255, 0.55)
                } else if theme.dark {
                    rgb_u8(255, 255, 255, 0.28)
                } else {
                    rgb_u8(0x1A, 0x1D, 0x24, 0.16)
                },
            );
            let focused = match split.focus {
                SplitPane::Left => panes.left,
                SplitPane::Right => panes.right,
                SplitPane::Third | SplitPane::Fourth => panes.left,
            };
            if let Ok(brush) = target.CreateSolidColorBrush(&colorref(theme.accent, 0.95), None) {
                target.FillRectangle(
                    &rect(
                        scale(focused.x + 8, dpi) as f32,
                        scale(focused.y, dpi) as f32,
                        scale(focused.right() - 8, dpi) as f32,
                        scale(focused.y, dpi) as f32
                            + gork_core_types::SPLIT_ACTIVE_INDICATOR_DIP as f32,
                    ),
                    &brush,
                );
            }
        }

        if let Some(glance) = &session.glance {
            let layout = glance_layout(content);
            let card = dip_rounded(layout.card, dpi, GLANCE_CARD_RADIUS_DIP);
            fill_round(
                target,
                card,
                rgb_u8(0x1A, 0x1C, 0x22, theme.card_fill_alpha()),
            );
            specular_rim(target, card, theme);
            draw_text(
                &self.dwrite,
                target,
                &glance.title,
                rect(
                    scale(layout.header.x + 10, dpi) as f32,
                    scale(layout.header.y, dpi) as f32,
                    scale(layout.expand_button.x - 8, dpi) as f32,
                    scale(layout.header.bottom(), dpi) as f32,
                ),
                colorref(theme.text, theme.text_alpha()),
                13.0,
                TypeWeight::Medium,
                false,
            )?;
        }
        Ok(())
    }

    unsafe fn paint_caption(
        &self,
        target: &ID2D1RenderTarget,
        chrome: ChromeLayout,
        theme: &Theme,
        metrics: WindowMetrics,
        dpi: u32,
        hover: HoverTarget,
    ) -> windows::core::Result<()> {
        let buttons = chrome.caption_button_rects(metrics);
        let kinds = [
            HoverTarget::CaptionClose,
            HoverTarget::CaptionMin,
            HoverTarget::CaptionMax,
        ];
        for (i, button) in buttons.iter().enumerate() {
            let hovered = hover == kinds[i];
            if hovered {
                let fill = if kinds[i] == HoverTarget::CaptionClose {
                    colorref(theme.close_hover, 0.95)
                } else {
                    theme.tile_fill(true)
                };
                fill_round(target, dip_rounded(*button, dpi, 8), fill);
            }
            let cx = scale(button.x + button.width / 2, dpi) as f32;
            let cy = scale(button.y + button.height / 2, dpi) as f32;
            let ink = if hovered && kinds[i] == HoverTarget::CaptionClose {
                rgb_u8(255, 255, 255, 0.96)
            } else {
                colorref(theme.text, theme.text_alpha())
            };
            match i {
                0 => {
                    self.stroke_line(target, cx - 5.0, cy - 5.0, cx + 5.0, cy + 5.0, ink);
                    self.stroke_line(target, cx + 5.0, cy - 5.0, cx - 5.0, cy + 5.0, ink);
                }
                1 => self.stroke_line(target, cx - 6.0, cy, cx + 6.0, cy, ink),
                _ => self.stroke_rect(target, cx - 5.0, cy - 5.0, cx + 5.0, cy + 5.0, ink),
            }
        }
        let _ = (CAPTION_BUTTON_WIDTH_DIP, CAPTION_BUTTON_HEIGHT_DIP);
        Ok(())
    }

    unsafe fn draw_orbital_mark(&self, target: &ID2D1RenderTarget, x: f32, y: f32, size: f32) {
        let size = size.max(1.0);
        if let Ok(brush) = target.CreateSolidColorBrush(&rgb_u8(0x10, 0xCE, 0x6A, 0.96), None) {
            target.FillEllipse(
                &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                    point: D2D_POINT_2F {
                        x: x + size * 0.50,
                        y: y + size * 0.50,
                    },
                    radiusX: size * 0.46,
                    radiusY: size * 0.46,
                },
                &brush,
            );
        }
        if let Ok(brush) = target.CreateSolidColorBrush(&rgb_u8(0x2E, 0xE8, 0x85, 0.92), None) {
            target.FillEllipse(
                &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                    point: D2D_POINT_2F {
                        x: x + size * 0.50,
                        y: y + size * 0.50,
                    },
                    radiusX: size * 0.22,
                    radiusY: size * 0.22,
                },
                &brush,
            );
        }
        if let Ok(brush) = target.CreateSolidColorBrush(&rgb_u8(0xF8, 0xFA, 0xFC, 0.94), None) {
            target.DrawEllipse(
                &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                    point: D2D_POINT_2F {
                        x: x + size * 0.50,
                        y: y + size * 0.50,
                    },
                    radiusX: size * 0.46,
                    radiusY: size * 0.46,
                },
                &brush,
                1.15,
                None,
            );
        }
    }

    unsafe fn stroke_chevron(
        &self,
        target: &ID2D1RenderTarget,
        cx: f32,
        cy: f32,
        left: bool,
        theme: &Theme,
    ) {
        let ink = colorref(theme.text, theme.text_alpha());
        for (x1, y1, x2, y2) in gork_core_types::chevron_segments(cx, cy, left) {
            self.stroke_line(target, x1, y1, x2, y2, ink);
        }
    }

    unsafe fn stroke_reload(&self, target: &ID2D1RenderTarget, cx: f32, cy: f32, theme: &Theme) {
        if let Ok(brush) =
            target.CreateSolidColorBrush(&colorref(theme.text, theme.text_alpha()), None)
        {
            target.DrawEllipse(
                &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: 6.0,
                    radiusY: 6.0,
                },
                &brush,
                1.5,
                None,
            );
        }
        self.stroke_line(
            target,
            cx + 4.0,
            cy - 6.0,
            cx + 7.0,
            cy - 2.0,
            colorref(theme.text, theme.text_alpha()),
        );
    }

    unsafe fn stroke_sidebar(&self, target: &ID2D1RenderTarget, cx: f32, cy: f32, theme: &Theme) {
        self.stroke_rect(
            target,
            cx - 7.0,
            cy - 6.0,
            cx + 7.0,
            cy + 6.0,
            colorref(theme.text, theme.text_alpha()),
        );
        self.stroke_line(
            target,
            cx - 2.0,
            cy - 6.0,
            cx - 2.0,
            cy + 6.0,
            colorref(theme.text, theme.text_alpha()),
        );
    }

    unsafe fn stroke_split(&self, target: &ID2D1RenderTarget, cx: f32, cy: f32, theme: &Theme) {
        self.stroke_rect(
            target,
            cx - 7.0,
            cy - 6.0,
            cx + 7.0,
            cy + 6.0,
            colorref(theme.text, theme.text_alpha()),
        );
        self.stroke_line(
            target,
            cx,
            cy - 6.0,
            cx,
            cy + 6.0,
            colorref(theme.text, theme.text_alpha()),
        );
    }

    #[allow(dead_code)]
    unsafe fn stroke_menu(&self, target: &ID2D1RenderTarget, cx: f32, cy: f32, theme: &Theme) {
        let ink = colorref(theme.text, theme.text_alpha());
        for dy in [-5.0, 0.0, 5.0] {
            if let Ok(brush) = target.CreateSolidColorBrush(&ink, None) {
                target.FillEllipse(
                    &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                        point: D2D_POINT_2F { x: cx, y: cy + dy },
                        radiusX: 1.4,
                        radiusY: 1.4,
                    },
                    &brush,
                );
            }
        }
    }

    unsafe fn stroke_search(&self, target: &ID2D1RenderTarget, cx: f32, cy: f32, theme: &Theme) {
        let ink = colorref(theme.secondary, theme.secondary_alpha());
        if let Ok(brush) = target.CreateSolidColorBrush(&ink, None) {
            target.DrawEllipse(
                &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                    point: D2D_POINT_2F {
                        x: cx - 1.0,
                        y: cy - 1.0,
                    },
                    radiusX: 5.0,
                    radiusY: 5.0,
                },
                &brush,
                1.5,
                None,
            );
        }
        self.stroke_line(target, cx + 3.0, cy + 3.0, cx + 6.5, cy + 6.5, ink);
    }

    unsafe fn stroke_plus(&self, target: &ID2D1RenderTarget, cx: f32, cy: f32, theme: &Theme) {
        let ink = colorref(theme.text, theme.text_alpha());
        self.stroke_line(target, cx - 5.0, cy, cx + 5.0, cy, ink);
        self.stroke_line(target, cx, cy - 5.0, cx, cy + 5.0, ink);
    }

    unsafe fn stroke_gear(&self, target: &ID2D1RenderTarget, cx: f32, cy: f32, theme: &Theme) {
        let ink = colorref(theme.text, theme.text_alpha());
        if let Ok(brush) = target.CreateSolidColorBrush(&ink, None) {
            target.DrawEllipse(
                &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: 4.4,
                    radiusY: 4.4,
                },
                &brush,
                1.45,
                None,
            );
            target.DrawEllipse(
                &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: 1.8,
                    radiusY: 1.8,
                },
                &brush,
                1.35,
                None,
            );
        }
        for i in 0..8 {
            let angle = (i as f32) * std::f32::consts::FRAC_PI_4;
            let inner = 4.6;
            let outer = 7.1;
            self.stroke_line(
                target,
                cx + angle.cos() * inner,
                cy + angle.sin() * inner,
                cx + angle.cos() * outer,
                cy + angle.sin() * outer,
                ink,
            );
        }
    }

    unsafe fn stroke_spark(&self, target: &ID2D1RenderTarget, cx: f32, cy: f32, theme: &Theme) {
        let ink = colorref(theme.accent_bright, 0.95);
        self.stroke_line(target, cx, cy - 7.0, cx, cy + 7.0, ink);
        self.stroke_line(target, cx - 7.0, cy, cx + 7.0, cy, ink);
        self.stroke_line(target, cx - 4.5, cy - 4.5, cx + 4.5, cy + 4.5, ink);
        self.stroke_line(target, cx + 4.5, cy - 4.5, cx - 4.5, cy + 4.5, ink);
    }

    unsafe fn stroke_shield(&self, target: &ID2D1RenderTarget, cx: f32, cy: f32, theme: &Theme) {
        let ink = colorref(theme.text, theme.text_alpha());
        self.stroke_line(target, cx, cy - 7.0, cx + 6.0, cy - 3.0, ink);
        self.stroke_line(target, cx + 6.0, cy - 3.0, cx + 5.0, cy + 3.0, ink);
        self.stroke_line(target, cx + 5.0, cy + 3.0, cx, cy + 7.0, ink);
        self.stroke_line(target, cx, cy + 7.0, cx - 5.0, cy + 3.0, ink);
        self.stroke_line(target, cx - 5.0, cy + 3.0, cx - 6.0, cy - 3.0, ink);
        self.stroke_line(target, cx - 6.0, cy - 3.0, cx, cy - 7.0, ink);
    }

    unsafe fn stroke_tray(&self, target: &ID2D1RenderTarget, cx: f32, cy: f32, theme: &Theme) {
        let ink = colorref(theme.text, theme.text_alpha());
        self.stroke_line(target, cx, cy - 6.0, cx, cy + 2.0, ink);
        self.stroke_line(target, cx - 4.0, cy - 1.0, cx, cy + 3.0, ink);
        self.stroke_line(target, cx + 4.0, cy - 1.0, cx, cy + 3.0, ink);
        self.stroke_line(target, cx - 6.0, cy + 6.0, cx + 6.0, cy + 6.0, ink);
    }

    unsafe fn draw_essential_icon(
        &self,
        target: &ID2D1RenderTarget,
        title: &str,
        cx: f32,
        cy: f32,
        size: f32,
        theme: &Theme,
    ) {
        let key = title.to_ascii_lowercase();
        let half = size / 2.0;
        if key.contains("discord") {
            fill_round(
                target,
                rounded(cx - half, cy - half, cx + half, cy + half, size * 0.28),
                rgb_u8(0x58, 0x65, 0xF2, 0.96),
            );
            self.fill_ellipse(
                target,
                cx - size * 0.16,
                cy - size * 0.04,
                size * 0.09,
                rgb_u8(255, 255, 255, 0.96),
            );
            self.fill_ellipse(
                target,
                cx + size * 0.16,
                cy - size * 0.04,
                size * 0.09,
                rgb_u8(255, 255, 255, 0.96),
            );
            self.stroke_line(
                target,
                cx - size * 0.18,
                cy + size * 0.16,
                cx + size * 0.18,
                cy + size * 0.16,
                rgb_u8(255, 255, 255, 0.92),
            );
        } else if key.contains("kagi") {
            self.fill_ellipse(target, cx, cy, half, rgb_u8(0xF5, 0xC5, 0x42, 0.96));
            if let Ok(brush) = target.CreateSolidColorBrush(&rgb_u8(0x1A, 0x1D, 0x24, 0.88), None) {
                target.DrawEllipse(
                    &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                        point: D2D_POINT_2F {
                            x: cx - size * 0.06,
                            y: cy - size * 0.06,
                        },
                        radiusX: size * 0.22,
                        radiusY: size * 0.22,
                    },
                    &brush,
                    1.8,
                    None,
                );
            }
            self.stroke_line(
                target,
                cx + size * 0.10,
                cy + size * 0.10,
                cx + size * 0.28,
                cy + size * 0.28,
                rgb_u8(0x1A, 0x1D, 0x24, 0.88),
            );
        } else if key.contains("git") {
            self.fill_ellipse(target, cx, cy, half, rgb_u8(0x24, 0x29, 0x2E, 0.96));
            self.fill_ellipse(
                target,
                cx,
                cy - size * 0.04,
                size * 0.22,
                rgb_u8(0xF6, 0xF8, 0xFA, 0.96),
            );
            self.fill_ellipse(
                target,
                cx - size * 0.08,
                cy - size * 0.06,
                size * 0.045,
                rgb_u8(0x24, 0x29, 0x2E, 0.96),
            );
            self.fill_ellipse(
                target,
                cx + size * 0.08,
                cy - size * 0.06,
                size * 0.045,
                rgb_u8(0x24, 0x29, 0x2E, 0.96),
            );
        } else if key.contains("reddit") {
            self.fill_ellipse(target, cx, cy, half, rgb_u8(0xFF, 0x45, 0x00, 0.96));
            self.fill_ellipse(
                target,
                cx,
                cy + size * 0.04,
                size * 0.26,
                rgb_u8(255, 255, 255, 0.96),
            );
            self.fill_ellipse(
                target,
                cx - size * 0.10,
                cy + size * 0.02,
                size * 0.05,
                rgb_u8(0xFF, 0x45, 0x00, 0.96),
            );
            self.fill_ellipse(
                target,
                cx + size * 0.10,
                cy + size * 0.02,
                size * 0.05,
                rgb_u8(0xFF, 0x45, 0x00, 0.96),
            );
            self.fill_ellipse(
                target,
                cx + size * 0.22,
                cy - size * 0.22,
                size * 0.07,
                rgb_u8(255, 255, 255, 0.96),
            );
        } else if key == "x" || key.contains("twitter") {
            fill_round(
                target,
                rounded(cx - half, cy - half, cx + half, cy + half, size * 0.22),
                rgb_u8(0x0F, 0x14, 0x19, 0.96),
            );
            let ink = rgb_u8(255, 255, 255, 0.96);
            self.stroke_line(
                target,
                cx - size * 0.22,
                cy - size * 0.22,
                cx + size * 0.22,
                cy + size * 0.22,
                ink,
            );
            self.stroke_line(
                target,
                cx + size * 0.22,
                cy - size * 0.22,
                cx - size * 0.22,
                cy + size * 0.22,
                ink,
            );
        } else if key.contains("you") {
            fill_round(
                target,
                rounded(
                    cx - half,
                    cy - half * 0.72,
                    cx + half,
                    cy + half * 0.72,
                    size * 0.22,
                ),
                rgb_u8(0xFF, 0x00, 0x00, 0.96),
            );
            self.stroke_line(
                target,
                cx - size * 0.08,
                cy - size * 0.14,
                cx + size * 0.16,
                cy,
                rgb_u8(255, 255, 255, 0.96),
            );
            self.stroke_line(
                target,
                cx + size * 0.16,
                cy,
                cx - size * 0.08,
                cy + size * 0.14,
                rgb_u8(255, 255, 255, 0.96),
            );
            self.stroke_line(
                target,
                cx - size * 0.08,
                cy + size * 0.14,
                cx - size * 0.08,
                cy - size * 0.14,
                rgb_u8(255, 255, 255, 0.96),
            );
        } else {
            self.fill_ellipse(target, cx, cy, half, colorref(theme.accent, 0.92));
        }
    }

    unsafe fn fill_ellipse(
        &self,
        target: &ID2D1RenderTarget,
        cx: f32,
        cy: f32,
        radius: f32,
        color: D2D1_COLOR_F,
    ) {
        if let Ok(brush) = target.CreateSolidColorBrush(&color, None) {
            target.FillEllipse(
                &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: cx, y: cy },
                    radiusX: radius,
                    radiusY: radius,
                },
                &brush,
            );
        }
    }

    unsafe fn stroke_line(
        &self,
        target: &ID2D1RenderTarget,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: D2D1_COLOR_F,
    ) {
        if let Ok(brush) = target.CreateSolidColorBrush(&color, None) {
            target.DrawLine(
                D2D_POINT_2F { x: x1, y: y1 },
                D2D_POINT_2F { x: x2, y: y2 },
                &brush,
                1.5,
                None,
            );
        }
    }

    unsafe fn stroke_rect(
        &self,
        target: &ID2D1RenderTarget,
        l: f32,
        t: f32,
        r: f32,
        b: f32,
        color: D2D1_COLOR_F,
    ) {
        if let Ok(brush) = target.CreateSolidColorBrush(&color, None) {
            target.DrawRectangle(&rect(l, t, r, b), &brush, 1.25, None);
        }
    }

    unsafe fn ensure_target(
        &mut self,
        hwnd: HWND,
        client: RECT,
    ) -> windows::core::Result<ID2D1RenderTarget> {
        if self.shutdown {
            return Err(windows::core::Error::empty());
        }
        if let Some(hwnd_target) = &self.hwnd_target {
            let size = hwnd_target.GetPixelSize();
            if size.width != client.right.max(1) as u32
                || size.height != client.bottom.max(1) as u32
            {
                let _ =
                    hwnd_target.Resize(&windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U {
                        width: client.right.max(1) as u32,
                        height: client.bottom.max(1) as u32,
                    });
            }
            let target: ID2D1RenderTarget = hwnd_target.cast()?;
            self.target = Some(target.clone());
            return Ok(target);
        }
        // Classic HWND render target: WebKit2 child HWNDs composite cleanly.
        // Never attach IDCompositionTarget or WS_EX_NOREDIRECTIONBITMAP to main_hwnd.
        let _ = gork_core_types::MAIN_WINDOW_HWND_RENDER_TARGET;
        let _ = gork_core_types::MAIN_WINDOW_DCOMP_TARGET;
        let _ = gork_core_types::MAIN_WINDOW_PREMULTIPLIED_ALPHA;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 0.0,
            dpiY: 0.0,
            usage: Default::default(),
            minLevel: Default::default(),
        };
        let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd,
            pixelSize: windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U {
                width: client.right.max(1) as u32,
                height: client.bottom.max(1) as u32,
            },
            presentOptions: D2D1_PRESENT_OPTIONS_NONE,
        };
        let hwnd_target = self.d2d.CreateHwndRenderTarget(&props, &hwnd_props)?;
        let target: ID2D1RenderTarget = hwnd_target.cast()?;
        self.hwnd_target = Some(hwnd_target);
        self.target = Some(target.clone());
        Ok(target)
    }
}

pub fn action_slot_centers(pill: gork_core_types::layout::ContentRect) -> [(i32, i32); 6] {
    gork_core_types::action_slot_centers(pill)
}

fn dip_rounded(
    r: gork_core_types::layout::ContentRect,
    dpi: u32,
    radius: i32,
) -> D2D1_ROUNDED_RECT {
    rounded(
        scale(r.x, dpi) as f32,
        scale(r.y, dpi) as f32,
        scale(r.right(), dpi) as f32,
        scale(r.bottom(), dpi) as f32,
        scale(radius, dpi) as f32,
    )
}

fn dip_text_rect(
    r: gork_core_types::layout::ContentRect,
    dpi: u32,
    pad_left: f32,
    pad_right: f32,
) -> windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F {
    rect(
        scale(r.x, dpi) as f32 + pad_left,
        scale(r.y, dpi) as f32,
        scale(r.right(), dpi) as f32 - pad_right,
        scale(r.bottom(), dpi) as f32,
    )
}

fn unscale(px: i32, dpi: u32) -> i32 {
    ((px as i64 * 96) / dpi.max(1) as i64) as i32
}
