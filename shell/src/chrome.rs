use gork_core_types::layout::{TabLayout, TITLEBAR_HEIGHT_DIP};
use gork_core_types::{domain_emphasis, BrowserSession};
use windows::core::w;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget, D2D1_DRAW_TEXT_OPTIONS_NONE,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_HWND_RENDER_TARGET_PROPERTIES,
    D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES,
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
            target.Clear(Some(&color(theme.window)));

            let dpi = GetDpiForWindow(hwnd);
            let header_h = scale(session.chrome.header_height_dip(), dpi);
            let sidebar_w = scale(session.chrome.sidebar_width(), dpi);

            if session.chrome.tab_layout == TabLayout::Vertical && sidebar_w > 0 {
                let sidebar = rect(0.0, 0.0, sidebar_w as f32, client.bottom as f32);
                if let Ok(brush) = target.CreateSolidColorBrush(&color(theme.window), None) {
                    target.FillRectangle(&sidebar, &brush);
                }
                self.draw_text(
                    &target,
                    "Tabs",
                    rect(
                        12.0,
                        0.0,
                        sidebar_w as f32 - 12.0,
                        scale(TITLEBAR_HEIGHT_DIP, dpi) as f32,
                    ),
                    theme,
                    13.0,
                )?;
                let mut y = scale(TITLEBAR_HEIGHT_DIP + 8, dpi) as f32;
                for tab in &session.tabs {
                    let active = session.active == Some(tab.id);
                    let row = rect(8.0, y, sidebar_w as f32 - 8.0, y + scale(34, dpi) as f32);
                    if active {
                        if let Ok(brush) =
                            target.CreateSolidColorBrush(&color(theme.active_tab), None)
                        {
                            target.FillRectangle(&row, &brush);
                        }
                    }
                    self.draw_text(&target, &tab.title, row, theme, 13.0)?;
                    y += scale(36, dpi) as f32;
                }
            }

            if session.chrome.tab_layout == TabLayout::Horizontal {
                let mut x = 8.0;
                for tab in &session.tabs {
                    let w = 140.0;
                    let row = rect(x, 4.0, x + w, scale(32, dpi) as f32);
                    if session.active == Some(tab.id) {
                        if let Ok(brush) =
                            target.CreateSolidColorBrush(&color(theme.active_tab), None)
                        {
                            target.FillRectangle(&row, &brush);
                        }
                    }
                    self.draw_text(&target, &tab.title, row, theme, 13.0)?;
                    x += w + 4.0;
                }
            }

            let omnibar = session
                .chrome
                .omnibar_rect(gork_core_types::layout::WindowMetrics {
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
            if omnibar_focused {
                if let Ok(brush) = target.CreateSolidColorBrush(&color(theme.accent), None) {
                    target.DrawRectangle(&omni_px, &brush, 2.0, None);
                }
            }
            let display = if omnibar_focused {
                omnibar_text.to_string()
            } else {
                let (host, rest) = domain_emphasis(omnibar_text);
                format!("{host}{rest}")
            };
            self.draw_text(&target, &display, omni_px, theme, 14.0)?;

            let hairline_y = header_h as f32;
            if let Ok(brush) = target.CreateSolidColorBrush(&color(theme.hairline), None) {
                target.DrawLine(
                    windows::Win32::Graphics::Direct2D::Common::D2D_POINT_2F {
                        x: 0.0,
                        y: hairline_y,
                    },
                    windows::Win32::Graphics::Direct2D::Common::D2D_POINT_2F {
                        x: client.right as f32,
                        y: hairline_y,
                    },
                    &brush,
                    1.0,
                    None,
                );
            }

            target.EndDraw(None, None)?;
            Ok(())
        }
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
    D2D1_COLOR_F {
        r: (c.0 & 0xFF) as f32 / 255.0,
        g: ((c.0 >> 8) & 0xFF) as f32 / 255.0,
        b: ((c.0 >> 16) & 0xFF) as f32 / 255.0,
        a: 1.0,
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

fn unscale(px: i32, dpi: u32) -> i32 {
    ((px as i64 * 96) / dpi.max(1) as i64) as i32
}
