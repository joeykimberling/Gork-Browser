use windows::core::w;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{InvalidateRect, HDC};
use windows::Win32::UI::Controls::SetWindowTheme;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, MoveWindow,
    SetWindowTextW, HMENU, WINDOW_STYLE, WS_CHILD, WS_VISIBLE,
};

use gork_core_types::layout::ContentRect;

pub fn ctrl_id(id: i32) -> HMENU {
    HMENU(id as isize as *mut core::ffi::c_void)
}

pub fn child_style(extra: u32) -> WINDOW_STYLE {
    WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | extra)
}

pub fn read_hwnd_text(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        let mut buf = vec![0u16; (len + 1) as usize];
        let read = GetWindowTextW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..read as usize])
    }
}

pub fn set_hwnd_text(hwnd: HWND, text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let _ = SetWindowTextW(hwnd, windows::core::PCWSTR(wide.as_ptr()));
    }
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Disable visual styles so `WM_CTLCOLOR*` text/background colors are honored.
pub unsafe fn untheme_control(hwnd: HWND) {
    if !hwnd.0.is_null() {
        let _ = SetWindowTheme(hwnd, w!(""), w!(""));
    }
}

unsafe extern "system" fn untheme_child(hwnd: HWND, _lparam: LPARAM) -> BOOL {
    untheme_control(hwnd);
    BOOL(1)
}

pub unsafe fn untheme_tree(hwnd: HWND) {
    untheme_control(hwnd);
    let _ = EnumChildWindows(hwnd, Some(untheme_child), LPARAM(0));
}

pub unsafe fn window_rect(hwnd: HWND) -> ContentRect {
    let mut rect = RECT::default();
    let _ = GetWindowRect(hwnd, &mut rect);
    ContentRect {
        x: rect.left,
        y: rect.top,
        width: (rect.right - rect.left).max(0),
        height: (rect.bottom - rect.top).max(0),
    }
}

pub unsafe fn place_popup(hwnd: HWND, rect: ContentRect) {
    let _ = MoveWindow(
        hwnd,
        rect.x,
        rect.y,
        rect.width.max(1),
        rect.height.max(1),
        true,
    );
    let _ = InvalidateRect(hwnd, None, true);
}

#[allow(dead_code)]
pub unsafe fn apply_ctlcolor(
    hdc: HDC,
    text: windows::Win32::Foundation::COLORREF,
    fill: windows::Win32::Foundation::COLORREF,
    opaque: bool,
) {
    let _ = windows::Win32::Graphics::Gdi::SetTextColor(hdc, text);
    let _ = windows::Win32::Graphics::Gdi::SetBkColor(hdc, fill);
    let _ = windows::Win32::Graphics::Gdi::SetBkMode(
        hdc,
        if opaque {
            windows::Win32::Graphics::Gdi::OPAQUE
        } else {
            windows::Win32::Graphics::Gdi::TRANSPARENT
        },
    );
}
