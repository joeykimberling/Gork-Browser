use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, DrawTextW, EndPaint, DT_LEFT, DT_NOPREFIX, DT_WORDBREAK, PAINTSTRUCT,
};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowLongPtrW,
    RegisterClassW, SetWindowLongPtrW, ShowWindow, CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, SW_SHOW,
    WA_INACTIVE, WM_ACTIVATE, WM_CLOSE, WM_DESTROY, WM_KEYDOWN, WM_KILLFOCUS, WM_NCDESTROY,
    WM_PAINT, WNDCLASSW, WS_POPUP, WS_VISIBLE,
};

use crate::icon::apply_window_icons;

const CLASS: windows::core::PCWSTR = w!("GorkShieldPopover");

pub struct ShieldPopover {
    pub hwnd: HWND,
}

struct ShieldState {
    pub mode: i32,
    pub blocked: u32,
    pub domains: String,
    pub host: String,
}

impl ShieldPopover {
    pub fn open(
        parent: HWND,
        mode: i32,
        blocked: u32,
        domains: String,
        host: String,
    ) -> Option<Self> {
        unsafe {
            register();
            let hwnd = CreateWindowExW(
                Default::default(),
                CLASS,
                w!("Shield"),
                WS_POPUP | WS_VISIBLE,
                240,
                160,
                320,
                220,
                parent,
                None,
                None,
                None,
            )
            .ok()?;
            apply_window_icons(hwnd);
            let _ = SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                Box::into_raw(Box::new(ShieldState {
                    mode,
                    blocked,
                    domains,
                    host,
                })) as isize,
            );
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
        WM_PAINT => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ShieldState;
            let mut paint = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut paint);
            if !ptr.is_null() {
                let state = &*ptr;
                let mode = match state.mode {
                    0 => "Off",
                    2 => "Aggressive",
                    _ => "Standard",
                };
                let domains = if state.domains.trim().is_empty() {
                    "No blocked domains yet".to_string()
                } else {
                    state.domains.replace('\n', "\r\n")
                };
                let text = format!(
                    "Shield {mode} · {} blocked\r\n{}\r\n{}",
                    state.blocked, state.host, domains
                );
                let mut wide: Vec<u16> = text.encode_utf16().collect();
                let mut rect = RECT::default();
                let _ = GetClientRect(hwnd, &mut rect);
                rect.left += 16;
                rect.top += 16;
                rect.right -= 16;
                rect.bottom -= 16;
                let _ = DrawTextW(
                    hdc,
                    &mut wide,
                    &mut rect,
                    DT_LEFT | DT_WORDBREAK | DT_NOPREFIX,
                );
            }
            let _ = EndPaint(hwnd, &paint);
            LRESULT(0)
        }
        WM_KEYDOWN if wparam.0 as u16 == VK_ESCAPE.0 => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_ACTIVATE if (wparam.0 as u32 & 0xFFFF) == WA_INACTIVE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_KILLFOCUS => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => LRESULT(0),
        WM_NCDESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ShieldState;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
                let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
