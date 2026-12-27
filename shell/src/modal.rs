use gork_core_types::layout::{ChromeLayout, ContentRect};
use gork_core_types::{
    ask_gork_popover_rect, clamp_rect_inside, passwords_popover_rect, settings_modal_rect,
};
use windows::Win32::Foundation::{COLORREF, HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    CreatePen, CreateRoundRectRgn, CreateSolidBrush, DeleteObject, FillRect, RoundRect,
    SelectObject, SetWindowRgn, HDC, PS_SOLID,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetParent, SetWindowPos, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WINDOWPOS,
};

use crate::theme::Theme;
use crate::titlebar::{apply_modal_chrome, scale};
use crate::winutil::{place_popup, untheme_tree, window_rect};

pub fn apply_glass_window(hwnd: HWND, _theme: &Theme) {
    apply_modal_chrome(hwnd);
    unsafe {
        untheme_tree(hwnd);
        clip_round(hwnd, 14);
    }
}

fn unscale(px: i32, dpi: u32) -> i32 {
    ((px as i64 * 96) / dpi.max(1) as i64) as i32
}

unsafe fn parent_screen_and_dip(parent: HWND) -> (u32, ContentRect, ContentRect) {
    let dpi = GetDpiForWindow(parent);
    let screen = window_rect(parent);
    let dip = ContentRect {
        x: 0,
        y: 0,
        width: unscale(screen.width, dpi).max(1),
        height: unscale(screen.height, dpi).max(1),
    };
    (dpi, screen, dip)
}

fn to_screen(screen_parent: ContentRect, local_dip: ContentRect, dpi: u32) -> ContentRect {
    ContentRect {
        x: screen_parent.x + scale(local_dip.x, dpi),
        y: screen_parent.y + scale(local_dip.y, dpi),
        width: scale(local_dip.width, dpi).max(1),
        height: scale(local_dip.height, dpi).max(1),
    }
}

pub unsafe fn place_settings_modal(hwnd: HWND, parent: HWND) {
    let (dpi, screen, dip) = parent_screen_and_dip(parent);
    place_popup(hwnd, to_screen(screen, settings_modal_rect(dip), dpi));
}

pub unsafe fn place_ask_gork_popover(hwnd: HWND, parent: HWND, chrome: ChromeLayout) {
    let (dpi, screen, dip) = parent_screen_and_dip(parent);
    place_popup(
        hwnd,
        to_screen(screen, ask_gork_popover_rect(dip, chrome), dpi),
    );
}

pub unsafe fn place_passwords_popover(
    hwnd: HWND,
    parent: HWND,
    chrome: ChromeLayout,
    height_dip: i32,
) {
    let (dpi, screen, dip) = parent_screen_and_dip(parent);
    place_popup(
        hwnd,
        to_screen(screen, passwords_popover_rect(dip, chrome, height_dip), dpi),
    );
}

pub unsafe fn clamp_popup_to_parent(hwnd: HWND, pos: *mut WINDOWPOS) {
    if pos.is_null() {
        return;
    }
    let parent = GetParent(hwnd).unwrap_or_default();
    if parent.0.is_null() {
        return;
    }
    let bounds = window_rect(parent);
    let inset = scale(
        gork_core_types::MODAL_WINDOW_INSET_DIP,
        GetDpiForWindow(parent),
    );
    let outer = ContentRect {
        x: bounds.x + inset,
        y: bounds.y + inset,
        width: (bounds.width - inset * 2).max(1),
        height: (bounds.height - inset * 2).max(1),
    };
    let live = window_rect(hwnd);
    let no_move = ((*pos).flags.0 & SWP_NOMOVE.0) != 0;
    let no_size = ((*pos).flags.0 & SWP_NOSIZE.0) != 0;
    let current = ContentRect {
        x: if no_move { live.x } else { (*pos).x },
        y: if no_move { live.y } else { (*pos).y },
        width: if no_size { live.width } else { (*pos).cx },
        height: if no_size { live.height } else { (*pos).cy },
    };
    let clamped = clamp_rect_inside(current, outer);
    if !no_move {
        (*pos).x = clamped.x;
        (*pos).y = clamped.y;
    }
    if !no_size {
        (*pos).cx = clamped.width.max(1);
        (*pos).cy = clamped.height.max(1);
    }
}

pub fn glass_fill(theme: &Theme) -> COLORREF {
    let (r, g, b) = gork_core_types::modal_fill_rgb(theme.dark);
    crate::theme::rgb(r, g, b)
}

pub fn glass_text(theme: &Theme) -> COLORREF {
    theme.primary_ink()
}

pub fn glass_secondary_text(theme: &Theme) -> COLORREF {
    theme.secondary_ink()
}

#[allow(dead_code)]
pub fn glass_edit_fill(theme: &Theme) -> COLORREF {
    if theme.dark {
        crate::theme::rgb(0x2A, 0x2C, 0x34)
    } else {
        crate::theme::rgb(0xFF, 0xFF, 0xFF)
    }
}

pub fn glass_border(theme: &Theme) -> COLORREF {
    let (r, g, b) = if theme.dark {
        gork_core_types::MODAL_BORDER_DARK_RGB
    } else {
        gork_core_types::MODAL_BORDER_LIGHT_RGB
    };
    crate::theme::rgb(r, g, b)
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
