//! Liquid Glass omnibox autocomplete dropdown. Local suggestions only.

use gork_core_types::{AutocompleteKind, AutocompleteSuggestion};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect, SetBkMode,
    SetTextColor, DT_LEFT, DT_SINGLELINE, DT_VCENTER, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowLongPtrW,
    RegisterClassW, SetWindowLongPtrW, SetWindowPos, ShowWindow, CS_HREDRAW, CS_VREDRAW,
    GWLP_USERDATA, HMENU, HWND_TOP, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WM_LBUTTONDOWN,
    WM_MOUSEMOVE, WM_NCDESTROY, WM_PAINT, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};

const CLASS: windows::core::PCWSTR = w!("GorkOmniboxAutocomplete");
const ROW_H: i32 = 28;
pub const WM_AUTOCOMPLETE_PICK: u32 = 0x8051;

pub struct AutocompleteOverlay {
    pub hwnd: HWND,
}

struct OverlayState {
    items: Vec<AutocompleteSuggestion>,
    selected: usize,
}

impl AutocompleteOverlay {
    pub fn create(owner: HWND) -> Option<Self> {
        unsafe {
            register();
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                CLASS,
                w!("Suggestions"),
                WS_POPUP,
                0,
                0,
                280,
                40,
                owner,
                HMENU::default(),
                None,
                None,
            )
            .ok()?;
            let pref = DWM_WINDOW_CORNER_PREFERENCE(DWMWCP_ROUND.0);
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &pref as *const _ as *const _,
                std::mem::size_of_val(&pref) as u32,
            );
            let _ = SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                Box::into_raw(Box::new(OverlayState {
                    items: Vec::new(),
                    selected: 0,
                })) as isize,
            );
            Some(Self { hwnd })
        }
    }

    pub fn set_items(&self, items: Vec<AutocompleteSuggestion>, selected: usize) {
        unsafe {
            let ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *mut OverlayState;
            if !ptr.is_null() {
                (*ptr).items = items;
                (*ptr).selected = selected;
            }
        }
    }

    pub fn show_below(&self, owner: HWND, x: i32, y: i32, width: i32, rows: usize) {
        if rows == 0 {
            self.hide();
            return;
        }
        unsafe {
            let mut origin = windows::Win32::Foundation::POINT { x, y };
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(owner, &mut origin);
            let height = (rows as i32 * ROW_H + 8).min(8 * ROW_H + 8);
            let _ = SetWindowPos(
                self.hwnd,
                HWND_TOP,
                origin.x,
                origin.y,
                width.max(180),
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(self.hwnd, None, true);
        }
    }

    pub fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    pub fn close(&self) {
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

unsafe fn register() {
    let class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(proc),
        hInstance: windows::Win32::System::LibraryLoader::GetModuleHandleW(None)
            .unwrap_or_default()
            .into(),
        lpszClassName: CLASS,
        ..Default::default()
    };
    let _ = RegisterClassW(&class);
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let owner = windows::Win32::UI::WindowsAndMessaging::GetWindow(
        hwnd,
        windows::Win32::UI::WindowsAndMessaging::GW_OWNER,
    )
    .unwrap_or_default();
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut client = RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            let brush = CreateSolidBrush(windows::Win32::Foundation::COLORREF(0x00F4F6FA));
            let _ = FillRect(hdc, &client, brush);
            let _ = DeleteObject(brush);
            let _ = SetBkMode(hdc, TRANSPARENT);
            let _ = SetTextColor(hdc, windows::Win32::Foundation::COLORREF(0x001A1A1A));
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut OverlayState;
            if !ptr.is_null() {
                for (i, item) in (*ptr).items.iter().enumerate() {
                    let mut row = RECT {
                        left: 8,
                        top: 4 + i as i32 * ROW_H,
                        right: client.right - 8,
                        bottom: 4 + (i as i32 + 1) * ROW_H,
                    };
                    if i == (*ptr).selected {
                        let hi = CreateSolidBrush(windows::Win32::Foundation::COLORREF(0x00E4F8EC));
                        let _ = FillRect(hdc, &row, hi);
                        let _ = DeleteObject(hi);
                    }
                    let prefix = match item.kind {
                        AutocompleteKind::OpenTab => "Tab",
                        AutocompleteKind::Bookmark => "★",
                        AutocompleteKind::History => "↺",
                        AutocompleteKind::Search => "Kagi",
                        AutocompleteKind::Navigate => "Go",
                    };
                    let label = format!("{prefix}  {}", item.title);
                    let mut wide: Vec<u16> =
                        label.encode_utf16().chain(std::iter::once(0)).collect();
                    let _ = DrawTextW(
                        hdc,
                        &mut wide,
                        &mut row,
                        DT_LEFT | DT_SINGLELINE | DT_VCENTER,
                    );
                }
            }
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_LBUTTONDOWN | WM_MOUSEMOVE => {
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let index = ((y - 4) / ROW_H).max(0) as usize;
            if !owner.0.is_null() {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    owner,
                    WM_AUTOCOMPLETE_PICK,
                    WPARAM(index),
                    LPARAM(if msg == WM_LBUTTONDOWN { 1 } else { 0 }),
                );
            }
            LRESULT(0)
        }
        WM_NCDESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut OverlayState;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
                let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
