use windows::core::w;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_COLOR_F, D2D1_GRADIENT_STOP, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1RenderTarget, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_REGULAR, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP,
};

use crate::theme::Theme;

pub fn rgba(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

pub fn rgb_u8(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
}

pub fn colorref(c: windows::Win32::Foundation::COLORREF, a: f32) -> D2D1_COLOR_F {
    rgb_u8(
        (c.0 & 0xFF) as u8,
        ((c.0 >> 8) & 0xFF) as u8,
        ((c.0 >> 16) & 0xFF) as u8,
        a,
    )
}

pub fn rect(l: f32, t: f32, r: f32, b: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: l,
        top: t,
        right: r,
        bottom: b,
    }
}

pub fn rounded(l: f32, t: f32, r: f32, b: f32, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: rect(l, t, r, b),
        radiusX: radius,
        radiusY: radius,
    }
}

pub unsafe fn fill_round(
    target: &ID2D1RenderTarget,
    shape: D2D1_ROUNDED_RECT,
    color: D2D1_COLOR_F,
) {
    if let Ok(brush) = target.CreateSolidColorBrush(&color, None) {
        target.FillRoundedRectangle(&shape, &brush);
    }
}

pub unsafe fn stroke_round(
    target: &ID2D1RenderTarget,
    shape: D2D1_ROUNDED_RECT,
    color: D2D1_COLOR_F,
    width: f32,
) {
    if let Ok(brush) = target.CreateSolidColorBrush(&color, None) {
        target.DrawRoundedRectangle(&shape, &brush, width, None);
    }
}

pub unsafe fn specular_rim(target: &ID2D1RenderTarget, shape: D2D1_ROUNDED_RECT, theme: &Theme) {
    // Directional liquid-glass rim, lightAngle -120°.
    let top = if theme.dark { 0.38 } else { 0.78 };
    let bottom = 0.10;
    let angle = gork_core_types::SPECULAR_LIGHT_ANGLE_DEG.to_radians();
    let cx = (shape.rect.left + shape.rect.right) * 0.5;
    let cy = (shape.rect.top + shape.rect.bottom) * 0.5;
    let dx = angle.cos() * (shape.rect.right - shape.rect.left) * 0.5;
    let dy = angle.sin() * (shape.rect.bottom - shape.rect.top) * 0.5;
    let stops = [
        D2D1_GRADIENT_STOP {
            position: 0.0,
            color: rgb_u8(255, 255, 255, top),
        },
        D2D1_GRADIENT_STOP {
            position: 1.0,
            color: if theme.dark {
                rgb_u8(255, 255, 255, bottom)
            } else {
                rgb_u8(0, 0, 0, bottom)
            },
        },
    ];
    if let Ok(collection) =
        target.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
    {
        let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: D2D_POINT_2F {
                x: cx + dx,
                y: cy + dy,
            },
            endPoint: D2D_POINT_2F {
                x: cx - dx,
                y: cy - dy,
            },
        };
        if let Ok(brush) = target.CreateLinearGradientBrush(&props, None, &collection) {
            target.DrawRoundedRectangle(&shape, &brush, 1.75, None);
        }
    }
    stroke_round(target, shape, colorref(theme.specular, top), 1.5);
    let inner = rounded(
        shape.rect.left + 0.8,
        shape.rect.top + 0.8,
        shape.rect.right - 0.5,
        shape.rect.bottom - 0.5,
        (shape.radiusX - 0.8).max(1.0),
    );
    stroke_round(target, inner, colorref(theme.specular, bottom), 1.0);
}

pub unsafe fn luminous_rim(target: &ID2D1RenderTarget, shape: D2D1_ROUNDED_RECT, theme: &Theme) {
    specular_rim(target, shape, theme);
    if let Ok(brush) = target.CreateSolidColorBrush(
        &colorref(theme.specular, if theme.dark { 0.55 } else { 0.96 }),
        None,
    ) {
        target.DrawLine(
            D2D_POINT_2F {
                x: shape.rect.left + shape.radiusX,
                y: shape.rect.top + 0.6,
            },
            D2D_POINT_2F {
                x: shape.rect.right - shape.radiusX,
                y: shape.rect.top + 0.6,
            },
            &brush,
            1.0,
            None,
        );
        target.DrawLine(
            D2D_POINT_2F {
                x: shape.rect.left + 0.6,
                y: shape.rect.top + shape.radiusY,
            },
            D2D_POINT_2F {
                x: shape.rect.left + 0.6,
                y: shape.rect.bottom - shape.radiusY,
            },
            &brush,
            1.0,
            None,
        );
    }
    if let Ok(brush) = target.CreateSolidColorBrush(
        &colorref(theme.specular, if theme.dark { 0.18 } else { 0.38 }),
        None,
    ) {
        target.DrawLine(
            D2D_POINT_2F {
                x: shape.rect.left + shape.radiusX,
                y: shape.rect.bottom - 0.6,
            },
            D2D_POINT_2F {
                x: shape.rect.right - shape.radiusX,
                y: shape.rect.bottom - 0.6,
            },
            &brush,
            1.0,
            None,
        );
    }
}

pub unsafe fn floating_shadow(target: &ID2D1RenderTarget, shape: D2D1_ROUNDED_RECT, theme: &Theme) {
    for (spread, alpha) in [(7.0, 0.04), (4.0, 0.06), (2.0, 0.08)] {
        let shadow = rounded(
            shape.rect.left + spread * 0.15,
            shape.rect.top + spread,
            shape.rect.right + spread * 0.15,
            shape.rect.bottom + spread,
            shape.radiusX,
        );
        let color = if theme.dark {
            rgb_u8(0, 0, 0, alpha + 0.06)
        } else {
            rgb_u8(0x1A, 0x1D, 0x24, alpha)
        };
        fill_round(target, shadow, color);
    }
}

#[derive(Clone, Copy)]
pub enum TypeWeight {
    Regular,
    Medium,
    Semibold,
}

impl TypeWeight {
    fn dwrite(self) -> DWRITE_FONT_WEIGHT {
        match self {
            Self::Regular => DWRITE_FONT_WEIGHT_REGULAR,
            Self::Medium => DWRITE_FONT_WEIGHT_MEDIUM,
            Self::Semibold => DWRITE_FONT_WEIGHT_SEMI_BOLD,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn draw_text(
    dwrite: &IDWriteFactory,
    target: &ID2D1RenderTarget,
    text: &str,
    layout: D2D_RECT_F,
    color: D2D1_COLOR_F,
    size: f32,
    weight: TypeWeight,
    center: bool,
) -> windows::core::Result<()> {
    let format = create_format(dwrite, size, weight)?;
    if center {
        format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
    } else {
        format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
    }
    format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
    let brush = target.CreateSolidColorBrush(&color, None)?;
    let wide: Vec<u16> = text.encode_utf16().collect();
    target.DrawText(
        &wide,
        &format,
        &layout,
        &brush,
        D2D1_DRAW_TEXT_OPTIONS_NONE,
        DWRITE_MEASURING_MODE_NATURAL,
    );
    Ok(())
}

/// Paint a single unwrapped line and ellipsize overflow. Used by the unfocused omnibar URL.
#[allow(clippy::too_many_arguments)]
pub unsafe fn draw_text_single_line(
    dwrite: &IDWriteFactory,
    target: &ID2D1RenderTarget,
    text: &str,
    layout: D2D_RECT_F,
    color: D2D1_COLOR_F,
    size: f32,
    weight: TypeWeight,
    center: bool,
) -> windows::core::Result<()> {
    let _ = gork_core_types::OMNIBAR_URL_NO_WRAP;
    let _ = gork_core_types::OMNIBAR_URL_ELLIPSIS_TRIM;
    let format = create_format(dwrite, size, weight)?;
    format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
    if center {
        format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
    } else {
        format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
    }
    format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
    let brush = target.CreateSolidColorBrush(&color, None)?;
    let wide: Vec<u16> = text.encode_utf16().collect();
    let width = (layout.right - layout.left).max(1.0);
    let height = (layout.bottom - layout.top).max(1.0);
    let text_layout = dwrite.CreateTextLayout(&wide, &format, width, height)?;
    text_layout.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
    let trimming = DWRITE_TRIMMING {
        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
        delimiter: 0,
        delimiterCount: 0,
    };
    let sign = dwrite.CreateEllipsisTrimmingSign(&format)?;
    text_layout.SetTrimming(&trimming, &sign)?;
    target.DrawTextLayout(
        windows::Win32::Graphics::Direct2D::Common::D2D_POINT_2F {
            x: layout.left,
            y: layout.top,
        },
        &text_layout,
        &brush,
        D2D1_DRAW_TEXT_OPTIONS_NONE,
    );
    Ok(())
}

unsafe fn create_format(
    dwrite: &IDWriteFactory,
    size: f32,
    weight: TypeWeight,
) -> windows::core::Result<windows::Win32::Graphics::DirectWrite::IDWriteTextFormat> {
    let families = [
        w!("Segoe UI Variable Text"),
        w!("Segoe UI Variable Display"),
        w!("Segoe UI Variable"),
        w!("Segoe UI"),
    ];
    let mut last = None;
    for family in families {
        match dwrite.CreateTextFormat(
            family,
            None,
            weight.dwrite(),
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("en-us"),
        ) {
            Ok(format) => return Ok(format),
            Err(err) => last = Some(err),
        }
    }
    Err(last.unwrap_or_else(windows::core::Error::empty))
}
