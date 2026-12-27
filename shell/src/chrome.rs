use gork_core_types::layout::{
    TabLayout, WindowMetrics, CAPTION_BUTTON_WIDTH_DIP, CAPTION_STRIP_HEIGHT_DIP,
    ESSENTIAL_GAP_DIP, ESSENTIAL_TILE_H_DIP, ESSENTIAL_TILE_W_DIP, GLASS_RIM_DIP,
    SIDEBAR_FOOTER_DIP, SIDEBAR_NAV_ROW_DIP, SIDEBAR_OMNIBAR_HEIGHT_DIP, SIDEBAR_TAB_ROW_DIP,
    VIEWPORT_RADIUS_DIP,
};
use gork_core_types::{domain_emphasis, BrowserSession};
use windows::core::w;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget, D2D1_DRAW_TEXT_OPTIONS_NONE,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_HWND_RENDER_TARGET_PROPERTIES,
    D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_REGULAR, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

use crate::theme::Theme;
use crate::titlebar::scale;

pub struct ChromePainter {
    d2d: ID2D1Factory,
    dwrite: IDWriteFactory,
    target: Option<ID2D1HwndRenderTarget>,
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
            })
        }
    }

    pub fn discard(&mut self) {
        self.target = None;
    }

    pub fn paint(
        &mut self,
        hwnd: HWND,
        session: &BrowserSession,
        theme: &Theme,
        omnibar_text: &str,
        omnibar_focused: bool,
    ) -> windows::core::Result<()> {
        unsafe {
            let mut client = RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            let target = self.ensure_target(hwnd, client)?;
            target.BeginDraw();
            let frost = theme.frost_alpha();
            target.Clear(Some(&color_a(theme.window, frost)));

            let dpi = GetDpiForWindow(hwnd);
            let metrics = WindowMetrics {
                width_dip: unscale(client.right, dpi),
                height_dip: unscale(client.bottom, dpi),
            };
            let sidebar_w = scale(session.chrome.sidebar_width(), dpi);
            let rim = scale(session.chrome.glass_rim_dip(), dpi);

            self.draw_specular_rim(&target, client, theme)?;

            if session.chrome.tab_layout == TabLayout::Vertical && sidebar_w > 0 {
                self.paint_sidebar(
                    &target,
                    session,
                    theme,
                    omnibar_text,
                    omnibar_focused,
                    sidebar_w,
                    client.bottom,
                    dpi,
                )?;
            }

            if session.chrome.tab_layout == TabLayout::Horizontal {
                self.paint_horizontal(&target, session, theme, omnibar_text, dpi, client)?;
            }

            let content = session.chrome.web_content_rect(metrics);
            let card = rounded(
                scale(content.x, dpi) as f32,
                scale(content.y, dpi) as f32,
                scale(content.x + content.width, dpi) as f32,
                scale(content.y + content.height, dpi) as f32,
                scale(VIEWPORT_RADIUS_DIP, dpi) as f32,
            );
            if let Ok(brush) = target.CreateSolidColorBrush(&color_a(theme.hairline, 0.9), None) {
                target.DrawRoundedRectangle(&card, &brush, 1.0, None);
            }

            self.paint_caption(&target, theme, client.right, dpi)?;
            let _ = rim;
            target.EndDraw(None, None)?;
            Ok(())
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn paint_sidebar(
        &self,
        target: &ID2D1HwndRenderTarget,
        session: &BrowserSession,
        theme: &Theme,
        omnibar_text: &str,
        omnibar_focused: bool,
        sidebar_w: i32,
        height: i32,
        dpi: u32,
    ) -> windows::core::Result<()> {
        let sidebar = rect(0.0, 0.0, sidebar_w as f32, height as f32);
        if let Ok(brush) =
            target.CreateSolidColorBrush(&color_a(theme.window, theme.frost_alpha()), None)
        {
            target.FillRectangle(&sidebar, &brush);
        }

        self.draw_text(
            target,
            "◧   ←  →  ↻",
            rect(
                8.0,
                0.0,
                sidebar_w as f32 - 8.0,
                scale(SIDEBAR_NAV_ROW_DIP, dpi) as f32,
            ),
            theme,
            13.0,
        )?;

        let omni = session.chrome.omnibar_rect(WindowMetrics {
            width_dip: unscale(sidebar_w, dpi).max(1),
            height_dip: unscale(height, dpi),
        });
        let omni_px = rounded(
            scale(omni.x, dpi) as f32,
            scale(omni.y, dpi) as f32,
            scale(omni.x + omni.width, dpi) as f32,
            scale(omni.y + omni.height, dpi) as f32,
            8.0,
        );
        if let Ok(brush) = target.CreateSolidColorBrush(&color_a(theme.omnibar, 0.72), None) {
            target.FillRoundedRectangle(&omni_px, &brush);
        }
        if omnibar_focused {
            if let Ok(brush) = target.CreateSolidColorBrush(&color(theme.accent), None) {
                target.DrawRoundedRectangle(&omni_px, &brush, 2.0, None);
            }
        }
        let display = if omnibar_focused {
            omnibar_text.to_string()
        } else {
            let (host, rest) = domain_emphasis(omnibar_text);
            format!("{host}{rest}")
        };
        self.draw_text(
            target,
            &display,
            rect(
                omni_px.rect.left + 8.0,
                omni_px.rect.top,
                omni_px.rect.right,
                omni_px.rect.bottom,
            ),
            theme,
            13.0,
        )?;

        let mut y = scale(
            SIDEBAR_NAV_ROW_DIP + 6 + SIDEBAR_OMNIBAR_HEIGHT_DIP + 8,
            dpi,
        ) as f32;
        if !session.essentials.is_empty() {
            for (i, essential) in session.essentials.iter().take(6).enumerate() {
                let col = (i % 3) as i32;
                let row = (i / 3) as i32;
                let x = scale(8 + col * (ESSENTIAL_TILE_W_DIP + ESSENTIAL_GAP_DIP), dpi) as f32;
                let ty = y + scale(row * (ESSENTIAL_TILE_H_DIP + ESSENTIAL_GAP_DIP), dpi) as f32;
                let tile = rounded(
                    x,
                    ty,
                    x + scale(ESSENTIAL_TILE_W_DIP, dpi) as f32,
                    ty + scale(ESSENTIAL_TILE_H_DIP, dpi) as f32,
                    8.0,
                );
                if let Ok(brush) = target.CreateSolidColorBrush(&color_a(theme.omnibar, 0.55), None)
                {
                    target.FillRoundedRectangle(&tile, &brush);
                }
                self.draw_text(
                    target,
                    &essential.title,
                    rect(
                        tile.rect.left,
                        tile.rect.top,
                        tile.rect.right,
                        tile.rect.bottom,
                    ),
                    theme,
                    11.0,
                )?;
            }
            y += scale(ESSENTIAL_TILE_H_DIP * 2 + ESSENTIAL_GAP_DIP + 8, dpi) as f32;
        }

        let (r, g, b) = session.workspace_color();
        self.draw_text(
            target,
            &format!("● {}", session.workspace_name()),
            rect(10.0, y, sidebar_w as f32 - 10.0, y + scale(28, dpi) as f32),
            theme,
            12.0,
        )?;
        let _ = (r, g, b);
        y += scale(30, dpi) as f32;

        for tab in &session.tabs {
            let active = session.active == Some(tab.id);
            let row = rounded(
                8.0,
                y,
                sidebar_w as f32 - 8.0,
                y + scale(SIDEBAR_TAB_ROW_DIP, dpi) as f32,
                8.0,
            );
            if active {
                if let Ok(brush) =
                    target.CreateSolidColorBrush(&color_a(theme.active_tab, 0.85), None)
                {
                    target.FillRoundedRectangle(&row, &brush);
                }
            }
            self.draw_text(
                target,
                &tab.title,
                rect(
                    row.rect.left + 8.0,
                    row.rect.top,
                    row.rect.right,
                    row.rect.bottom,
                ),
                theme,
                13.0,
            )?;
            y += scale(SIDEBAR_TAB_ROW_DIP + 2, dpi) as f32;
        }

        self.draw_text(
            target,
            "+ New Tab",
            rect(12.0, y, sidebar_w as f32 - 12.0, y + scale(30, dpi) as f32),
            theme,
            13.0,
        )?;

        let footer_top = (height - scale(SIDEBAR_FOOTER_DIP, dpi)) as f32;
        self.draw_text(
            target,
            "⚙    •    🐞",
            rect(10.0, footer_top, sidebar_w as f32 - 10.0, height as f32),
            theme,
            13.0,
        )?;
        Ok(())
    }

    unsafe fn paint_horizontal(
        &self,
        target: &ID2D1HwndRenderTarget,
        session: &BrowserSession,
        theme: &Theme,
        omnibar_text: &str,
        dpi: u32,
        client: RECT,
    ) -> windows::core::Result<()> {
        let header_h = scale(session.chrome.header_height_dip(), dpi);
        if let Ok(brush) =
            target.CreateSolidColorBrush(&color_a(theme.window, theme.frost_alpha()), None)
        {
            target.FillRectangle(
                &rect(0.0, 0.0, client.right as f32, header_h as f32),
                &brush,
            );
        }
        let mut x = 8.0;
        for tab in &session.tabs {
            let w = 140.0;
            let row = rect(x, 4.0, x + w, header_h as f32 - 4.0);
            if session.active == Some(tab.id) {
                if let Ok(brush) = target.CreateSolidColorBrush(&color(theme.active_tab), None) {
                    target.FillRectangle(&row, &brush);
                }
            }
            self.draw_text(target, &tab.title, row, theme, 13.0)?;
            x += w + 4.0;
        }
        let omnibar = session.chrome.omnibar_rect(WindowMetrics {
            width_dip: unscale(client.right, dpi),
            height_dip: unscale(client.bottom, dpi),
        });
        let omni_px = rect(
            scale(omnibar.x, dpi) as f32,
            scale(omnibar.y, dpi) as f32,
            scale(omnibar.x + omnibar.width, dpi) as f32,
            scale(omnibar.y + omnibar.height, dpi) as f32,
        );
        if let Ok(brush) = target.CreateSolidColorBrush(&color(theme.omnibar), None) {
            target.FillRectangle(&omni_px, &brush);
        }
        self.draw_text(target, omnibar_text, omni_px, theme, 13.0)?;
        Ok(())
    }

    unsafe fn paint_caption(
        &self,
        target: &ID2D1HwndRenderTarget,
        theme: &Theme,
        width: i32,
        dpi: u32,
    ) -> windows::core::Result<()> {
        let caption_w = scale(CAPTION_BUTTON_WIDTH_DIP, dpi);
        let caption_h = scale(CAPTION_STRIP_HEIGHT_DIP, dpi) as f32;
        let labels = ["─", "□", "×"];
        for (i, label) in labels.iter().enumerate() {
            let right = width - caption_w * (2 - i as i32);
            let left = right - caption_w;
            self.draw_text(
                target,
                label,
                rect(left as f32, 0.0, right as f32, caption_h),
                theme,
                12.0,
            )?;
        }
        Ok(())
    }

    unsafe fn draw_specular_rim(
        &self,
        target: &ID2D1HwndRenderTarget,
        client: RECT,
        theme: &Theme,
    ) -> windows::core::Result<()> {
        let alpha = if theme.dark { 0.16 } else { 0.65 };
        if let Ok(brush) = target.CreateSolidColorBrush(&color_a(theme.specular, alpha), None) {
            target.DrawLine(
                windows::Win32::Graphics::Direct2D::Common::D2D_POINT_2F { x: 0.0, y: 0.5 },
                windows::Win32::Graphics::Direct2D::Common::D2D_POINT_2F {
                    x: client.right as f32,
                    y: 0.5,
                },
                &brush,
                1.0,
                None,
            );
        }
        let _ = GLASS_RIM_DIP;
        Ok(())
    }

    unsafe fn ensure_target(
        &mut self,
        hwnd: HWND,
        client: RECT,
    ) -> windows::core::Result<ID2D1HwndRenderTarget> {
        if let Some(target) = &self.target {
            return Ok(target.clone());
        }
        let props = D2D1_RENDER_TARGET_PROPERTIES::default();
        let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd,
            pixelSize: windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U {
                width: client.right.max(1) as u32,
                height: client.bottom.max(1) as u32,
            },
            presentOptions: D2D1_PRESENT_OPTIONS_NONE,
        };
        let target = self.d2d.CreateHwndRenderTarget(&props, &hwnd_props)?;
        self.target = Some(target.clone());
        Ok(target)
    }

    unsafe fn draw_text(
        &self,
        target: &ID2D1HwndRenderTarget,
        text: &str,
        rect: D2D_RECT_F,
        theme: &Theme,
        size: f32,
    ) -> windows::core::Result<()> {
        let format = self.dwrite.CreateTextFormat(
            w!("Segoe UI Variable"),
            None,
            DWRITE_FONT_WEIGHT_REGULAR,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("en-us"),
        )?;
        format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
        format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        let brush = target.CreateSolidColorBrush(&color(theme.text), None)?;
        let wide: Vec<u16> = text.encode_utf16().collect();
        target.DrawText(
            &wide,
            &format,
            &rect,
            &brush,
            D2D1_DRAW_TEXT_OPTIONS_NONE,
            DWRITE_MEASURING_MODE_NATURAL,
        );
        Ok(())
    }
}

fn color(c: windows::Win32::Foundation::COLORREF) -> D2D1_COLOR_F {
    color_a(c, 1.0)
}

fn color_a(c: windows::Win32::Foundation::COLORREF, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: (c.0 & 0xFF) as f32 / 255.0,
        g: ((c.0 >> 8) & 0xFF) as f32 / 255.0,
        b: ((c.0 >> 16) & 0xFF) as f32 / 255.0,
        a,
    }
}

fn rect(l: f32, t: f32, r: f32, b: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: l,
        top: t,
        right: r,
        bottom: b,
    }
}

fn rounded(l: f32, t: f32, r: f32, b: f32, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: rect(l, t, r, b),
        radiusX: radius,
        radiusY: radius,
    }
}

fn unscale(px: i32, dpi: u32) -> i32 {
    ((px as i64 * 96) / dpi.max(1) as i64) as i32
}
