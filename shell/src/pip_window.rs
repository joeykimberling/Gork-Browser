use windows::core::w;
use windows::Win32::Foundation::RECT;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindow, RegisterClassW,
    ShowWindow, CS_HREDRAW, CS_VREDRAW, GW_CHILD, HMENU, HTCAPTION, SW_SHOW, WM_CLOSE, WM_DESTROY,
    WM_LBUTTONDOWN, WM_NCHITTEST, WM_SIZE, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    WS_THICKFRAME, WS_VISIBLE,
};

use crate::icon::apply_window_icons;
use crate::titlebar::apply_round_corners;

const CLASS: windows::core::PCWSTR = w!("GorkPipWindow");
pub const WM_PIP_CLOSED: u32 = 0x801E;
pub const WM_PIP_RESIZE: u32 = 0x8021;

pub struct PipWindow {
    pub hwnd: HWND,
}

impl PipWindow {
    pub fn open(parent: HWND) -> Option<Self> {
        unsafe {
            register();
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                CLASS,
                w!("Picture-in-Picture"),
                WS_POPUP | WS_VISIBLE | WS_THICKFRAME,
                80,
                80,
                420,
                260,
                parent,
                HMENU::default(),
                None,
                None,
            )
            .ok()?;
            apply_window_icons(hwnd);
            apply_round_corners(hwnd);
            let _ = ShowWindow(hwnd, SW_SHOW);
            Some(Self { hwnd })
        }
    }

    pub fn close(&self) {
        unsafe {
            if !self.hwnd.0.is_null() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

unsafe fn register() {
    let class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wndproc),
        lpszClassName: CLASS,
        ..Default::default()
    };
    let _ = RegisterClassW(&class);
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => {
            let hit = DefWindowProcW(hwnd, msg, wparam, lparam);
            if hit.0 == 1 {
                LRESULT(HTCAPTION as isize)
            } else {
                hit
            }
        }
        WM_LBUTTONDOWN => DefWindowProcW(hwnd, msg, wparam, lparam),
        WM_SIZE => {
            let mut client = RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            if let Ok(child) = GetWindow(hwnd, GW_CHILD) {
                let _ = windows::Win32::UI::WindowsAndMessaging::MoveWindow(
                    child,
                    0,
                    0,
                    client.right.max(1),
                    client.bottom.max(1),
                    true,
                );
            }
            let parent =
                windows::Win32::UI::WindowsAndMessaging::GetParent(hwnd).unwrap_or_default();
            if !parent.0.is_null() {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    parent,
                    WM_PIP_RESIZE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            let parent =
                windows::Win32::UI::WindowsAndMessaging::GetParent(hwnd).unwrap_or_default();
            if !parent.0.is_null() {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    parent,
                    WM_PIP_CLOSED,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
