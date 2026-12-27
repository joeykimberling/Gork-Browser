//! Owner-drawn rounded pill buttons for Ask Gork and Settings.
//!
//! `SetWindowTheme("", "")` drops visual styles, so classic `BUTTON` controls
//! fall back to Win95 gray bevels. `BS_OWNERDRAW` + `WM_DRAWITEM` restores
//! modern 8px pills while keeping `WM_COMMAND`, tab order, and UIA ids.

use gork_core_types::uia::control_id;
use gork_core_types::{
    PILL_BUTTON_PRIMARY_FILL_RGB, PILL_BUTTON_PRIMARY_PRESSED_RGB, PILL_BUTTON_PRIMARY_TEXT_RGB,
    PILL_BUTTON_RADIUS_DIP, PILL_BUTTON_SECONDARY_BORDER_RGB, PILL_BUTTON_SECONDARY_FILL_RGB,
    PILL_BUTTON_SECONDARY_TEXT_RGB, SETTINGS_SAVE_BUTTON_ID,
};
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, FillRect, GetStockObject,
    RoundRect, SelectObject, SetBkMode, SetTextColor, DT_CENTER, DT_END_ELLIPSIS, DT_SINGLELINE,
    DT_VCENTER, FW_BOLD, FW_NORMAL, NULL_BRUSH, PS_SOLID, TRANSPARENT,
};
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_DISABLED, ODS_FOCUS, ODS_SELECTED};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, WS_TABSTOP};

use crate::theme::rgb;

/// `BS_OWNERDRAW` — classic push-button look is replaced by `WM_DRAWITEM`.
#[allow(dead_code)]
pub const BS_OWNERDRAW: u32 = 0x0000_000B;

#[allow(dead_code)]
pub fn ownerdraw_push_style() -> u32 {
    WS_TABSTOP.0 | BS_OWNERDRAW
}

#[allow(dead_code)]
pub fn is_primary_button(id: i32) -> bool {
    matches!(
        id,
        control_id::ASK_GORK_SIGN_IN
            | control_id::ASK_GORK_SUBMIT
            | control_id::ASK_GORK_CONFIRM_SIGN_IN
            | SETTINGS_SAVE_BUTTON_ID
    )
}

#[allow(dead_code)]
pub unsafe fn draw_pill_button(draw: &DRAWITEMSTRUCT, card_fill: COLORREF) {
    let hdc = draw.hDC;
    let rect = draw.rcItem;
    let id = draw.CtlID as i32;
    let primary = is_primary_button(id);
    let pressed = (draw.itemState.0 & ODS_SELECTED.0) != 0;
    let focused = (draw.itemState.0 & ODS_FOCUS.0) != 0;
    let disabled = (draw.itemState.0 & ODS_DISABLED.0) != 0;

    let bg = CreateSolidBrush(card_fill);
    let _ = FillRect(hdc, &rect, bg);
    let _ = DeleteObject(bg);

    let fill_rgb = if primary {
        if pressed {
            PILL_BUTTON_PRIMARY_PRESSED_RGB
        } else {
            PILL_BUTTON_PRIMARY_FILL_RGB
        }
    } else if pressed {
        (0xF1, 0xF5, 0xF9)
    } else {
        PILL_BUTTON_SECONDARY_FILL_RGB
    };
    let border_rgb = if primary {
        fill_rgb
    } else {
        PILL_BUTTON_SECONDARY_BORDER_RGB
    };
    let text_rgb = if disabled {
        (0x94, 0xA3, 0xB8)
    } else if primary {
        PILL_BUTTON_PRIMARY_TEXT_RGB
    } else {
        PILL_BUTTON_SECONDARY_TEXT_RGB
    };

    let brush = CreateSolidBrush(rgb(fill_rgb.0, fill_rgb.1, fill_rgb.2));
    let pen = CreatePen(PS_SOLID, 1, rgb(border_rgb.0, border_rgb.1, border_rgb.2));
    let old_brush = SelectObject(hdc, brush);
    let old_pen = SelectObject(hdc, pen);
    let radius = PILL_BUTTON_RADIUS_DIP * 2;
    let _ = RoundRect(
        hdc,
        rect.left,
        rect.top,
        rect.right,
        rect.bottom,
        radius,
        radius,
    );
    let _ = SelectObject(hdc, old_brush);
    let _ = SelectObject(hdc, old_pen);
    let _ = DeleteObject(brush);
    let _ = DeleteObject(pen);

    if focused {
        let focus_pen = CreatePen(PS_SOLID, 1, rgb(0x10, 0xB9, 0x81));
        let old = SelectObject(hdc, focus_pen);
        let hollow = SelectObject(hdc, GetStockObject(NULL_BRUSH));
        let _ = RoundRect(
            hdc,
            rect.left + 2,
            rect.top + 2,
            rect.right - 2,
            rect.bottom - 2,
            radius,
            radius,
        );
        let _ = SelectObject(hdc, hollow);
        let _ = SelectObject(hdc, old);
        let _ = DeleteObject(focus_pen);
    }

    let mut label = [0u16; 128];
    let len = GetWindowTextW(draw.hwndItem, &mut label);
    if len > 0 {
        let font = CreateFontW(
            -15,
            0,
            0,
            0,
            if primary {
                FW_BOLD.0 as i32
            } else {
                FW_NORMAL.0 as i32
            },
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            windows::core::w!("Segoe UI"),
        );
        let old_font = if font.0.is_null() {
            None
        } else {
            Some(SelectObject(hdc, font))
        };
        let _ = SetBkMode(hdc, TRANSPARENT);
        let _ = SetTextColor(hdc, rgb(text_rgb.0, text_rgb.1, text_rgb.2));
        let mut text_rect = RECT {
            left: rect.left + 8,
            top: rect.top,
            right: rect.right - 8,
            bottom: rect.bottom,
        };
        let _ = DrawTextW(
            hdc,
            &mut label[..len as usize],
            &mut text_rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        if let Some(old_font) = old_font {
            let _ = SelectObject(hdc, old_font);
            let _ = DeleteObject(font);
        }
    }
}
