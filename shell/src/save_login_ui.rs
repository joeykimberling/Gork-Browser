use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, DeleteObject, DrawTextW, EndPaint, SelectObject, SetBkMode,
    SetTextColor, DT_LEFT, DT_SINGLELINE, DT_VCENTER, HDC, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowLongPtrW,
    GetWindowRect, RegisterClassW, SetForegroundWindow, SetWindowLongPtrW, CS_HREDRAW, CS_VREDRAW,
    GWLP_USERDATA, HMENU, WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDOWN, WM_PAINT, WNDCLASSW,
    WS_CLIPCHILDREN, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
};

use crate::icon::apply_window_icons;
use crate::modal::{apply_glass_window, glass_text, paint_glass_card};
use crate::theme::Theme;
use crate::titlebar::scale;

const CLASS: windows::core::PCWSTR = w!("GorkSaveLoginPopup");
const WIDTH_DIP: i32 = 320;
const HEIGHT_DIP: i32 = 148;

pub const WM_SAVE_LOGIN_SAVE: u32 = 0x8060;
pub const WM_SAVE_LOGIN_NEVER: u32 = 0x8061;
pub const WM_SAVE_LOGIN_DISMISS: u32 = 0x8062;

pub struct SaveLoginPopup {
    pub hwnd: HWND,
}

struct PopupState {
    parent: HWND,
    origin: String,
    username: String,
    update: bool,
}

impl SaveLoginPopup {
    pub fn open(parent: HWND, origin: &str, username: &str, update: bool) -> Option<Self> {
        unsafe {
            register();
            let dpi = GetDpiForWindow(parent);
            let width = scale(WIDTH_DIP, dpi);
            let height = scale(HEIGHT_DIP, dpi);
            let mut parent_rect = RECT::default();
            let _ = GetWindowRect(parent, &mut parent_rect);
            let x = parent_rect.right - width - scale(24, dpi);
            let y = parent_rect.top + scale(72, dpi);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                CLASS,
                w!("Save login to Vault?"),
                WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN,
                x,
                y,
                width,
                height,
                parent,
                HMENU::default(),
                None,
                None,
            )
            .ok()?;
            apply_window_icons(hwnd);
            apply_glass_window(
                hwnd,
                &Theme::system(70, gork_core_types::settings::GlassBackdrop::Acrylic),
            );
            let _ = SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                Box::into_raw(Box::new(PopupState {
                    parent,
                    origin: origin.to_string(),
                    username: username.to_string(),
                    update,
                })) as isize,
            );
            let _ = SetForegroundWindow(hwnd);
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

unsafe fn post_parent(hwnd: HWND, msg: u32) {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupState;
    if !ptr.is_null() {
        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
            (*ptr).parent,
            msg,
            WPARAM(0),
            LPARAM(0),
        );
    }
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut client = RECT::default();
    let _ = GetClientRect(hwnd, &mut client);
    let dpi = GetDpiForWindow(hwnd);
    let theme = Theme::system(70, gork_core_types::settings::GlassBackdrop::Acrylic);
    paint_glass_card(hdc, hwnd, &theme);
    let _ = SetBkMode(hdc, TRANSPARENT);
    let font = CreateFontW(
        scale(13, dpi),
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        w!("Segoe UI Variable Text"),
    );
    let old = SelectObject(hdc, font);
    let _ = SetTextColor(hdc, glass_text(&theme));
    if let Some(state) = popup_state(hwnd) {
        let title = if state.update {
            "Update password in Vault?"
        } else {
            "Save login to Vault?"
        };
        draw_line(hdc, title, 12, 10, client.right, 32, dpi);
        draw_line(hdc, &state.origin, 12, 34, client.right, 54, dpi);
        draw_line(
            hdc,
            &format!("{}   ••••••••", state.username),
            12,
            54,
            client.right,
            74,
            dpi,
        );
        draw_line(
            hdc,
            if state.update {
                "Update     Never for this site     Dismiss"
            } else {
                "Save     Never for this site     Dismiss"
            },
            12,
            100,
            client.right,
            128,
            dpi,
        );
    }
    let _ = SelectObject(hdc, old);
    let _ = DeleteObject(font);
    let _ = EndPaint(hwnd, &ps);
}

unsafe fn draw_line(hdc: HDC, text: &str, x: i32, y: i32, right: i32, bottom: i32, dpi: u32) {
    let mut rect = RECT {
        left: scale(x, dpi),
        top: scale(y, dpi),
        right: right - scale(12, dpi),
        bottom: scale(bottom, dpi),
    };
    let mut wide = crate::winutil::wide(text);
    if wide.last() == Some(&0) {
        wide.pop();
    }
    let _ = DrawTextW(
        hdc,
        &mut wide,
        &mut rect,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
}

unsafe fn popup_state(hwnd: HWND) -> Option<&'static mut PopupState> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupState;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let y = ((lparam.0 as u32 >> 16) & 0xFFFF) as i16 as i32;
            let x = (lparam.0 as u32 & 0xFFFF) as i16 as i32;
            let dpi = GetDpiForWindow(hwnd);
            if y >= scale(96, dpi) {
                if x < scale(90, dpi) {
                    post_parent(hwnd, WM_SAVE_LOGIN_SAVE);
                } else if x < scale(230, dpi) {
                    post_parent(hwnd, WM_SAVE_LOGIN_NEVER);
                } else {
                    post_parent(hwnd, WM_SAVE_LOGIN_DISMISS);
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN if wparam.0 as u16 == VK_ESCAPE.0 => {
            post_parent(hwnd, WM_SAVE_LOGIN_DISMISS);
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_CLOSE => {
            post_parent(hwnd, WM_SAVE_LOGIN_DISMISS);
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => LRESULT(0),
        windows::Win32::UI::WindowsAndMessaging::WM_NCDESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupState;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
                let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
