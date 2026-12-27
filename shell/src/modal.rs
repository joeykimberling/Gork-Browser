use windows::Win32::Foundation::{COLORREF, HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    CreatePen, CreateRoundRectRgn, CreateSolidBrush, DeleteObject, FillRect, RoundRect,
    SelectObject, SetWindowRgn, HDC, PS_SOLID,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, SetWindowPos, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
};

use crate::theme::Theme;
use crate::titlebar::{apply_backdrop, apply_round_corners};

pub fn apply_glass_window(hwnd: HWND, theme: &Theme) {
    apply_backdrop(hwnd, theme.dark, theme.backdrop);
    apply_round_corners(hwnd);
    unsafe {
        clip_round(hwnd, 14);
    }
}

pub fn glass_fill(theme: &Theme) -> COLORREF {
    if theme.dark {
        COLORREF(0x00221C1A)
    } else {
        COLORREF(0x00FBF7F4)
    }
}

pub fn glass_text(theme: &Theme) -> COLORREF {
    theme.text
}

pub fn glass_edit_fill(theme: &Theme) -> COLORREF {
    if theme.dark {
        COLORREF(0x00342C2A)
    } else {
        COLORREF(0x00FFFFFF)
    }
}

pub fn glass_border(theme: &Theme) -> COLORREF {
    if theme.dark {
        COLORREF(0x004A433E)
    } else {
        COLORREF(0x00D0C8C0)
    }
}

pub unsafe fn paint_glass_card(hdc: HDC, hwnd: HWND, theme: &Theme) {
    let mut client = RECT::default();
    let _ = GetClientRect(hwnd, &mut client);
    let brush = CreateSolidBrush(glass_fill(theme));
    let _ = FillRect(hdc, &client, brush);
    let _ = DeleteObject(brush);
    let pen = CreatePen(PS_SOLID, 1, glass_border(theme));
    let old_pen = SelectObject(hdc, pen);
    let old_brush = SelectObject(hdc, CreateSolidBrush(glass_fill(theme)));
    let _ = RoundRect(
        hdc,
        client.left,
        client.top,
        client.right,
        client.bottom,
        28,
        28,
    );
    let brush = SelectObject(hdc, old_brush);
    let _ = DeleteObject(brush);
    let _ = SelectObject(hdc, old_pen);
    let _ = DeleteObject(pen);
}

pub unsafe fn clip_round(hwnd: HWND, radius: i32) {
    let mut client = RECT::default();
    let _ = GetClientRect(hwnd, &mut client);
    let rgn = CreateRoundRectRgn(
        0,
        0,
        client.right + 1,
        client.bottom + 1,
        radius * 2,
        radius * 2,
    );
    if !rgn.0.is_null() && SetWindowRgn(hwnd, rgn, true) == 0 {
        let _ = DeleteObject(rgn);
    }
    let _ = SetWindowPos(
        hwnd,
        HWND::default(),
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
    );
}
