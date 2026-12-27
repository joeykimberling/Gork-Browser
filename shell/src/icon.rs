use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, WM_SETICON,
};

const IDI_APP: usize = 1;

pub fn load_icon(cx: i32, cy: i32) -> windows::Win32::UI::WindowsAndMessaging::HICON {
    unsafe {
        let instance = windows::Win32::Foundation::HINSTANCE(
            windows::Win32::System::LibraryLoader::GetModuleHandleW(None)
                .unwrap_or_default()
                .0,
        );
        let handle = LoadImageW(
            instance,
            PCWSTR(IDI_APP as *const u16),
            IMAGE_ICON,
            cx,
            cy,
            LR_DEFAULTCOLOR,
        )
        .unwrap_or_default();
        windows::Win32::UI::WindowsAndMessaging::HICON(handle.0)
    }
}

pub fn apply_window_icons(hwnd: HWND) {
    unsafe {
        let small = load_icon(16, 16);
        let big = load_icon(32, 32);
        if !small.0.is_null() {
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                WPARAM(ICON_SMALL as usize),
                LPARAM(small.0 as isize),
            );
        }
        if !big.0.is_null() {
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                WPARAM(ICON_BIG as usize),
                LPARAM(big.0 as isize),
            );
        }
    }
}

pub fn draw_brand_mark(hdc: windows::Win32::Graphics::Gdi::HDC, x: i32, y: i32, size: i32) {
    unsafe {
        let icon = load_icon(size, size);
        if !icon.0.is_null() {
            let _ = windows::Win32::UI::WindowsAndMessaging::DrawIconEx(
                hdc,
                x,
                y,
                icon,
                size,
                size,
                0,
                None,
                windows::Win32::UI::WindowsAndMessaging::DI_NORMAL,
            );
        }
    }
}
