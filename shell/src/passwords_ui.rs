use gork_core_types::passwords::PasswordDropdownState;
use gork_core_types::uia::AutomationId;
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect,
    SelectObject, SetBkMode, SetTextColor, DT_END_ELLIPSIS, DT_LEFT, DT_SINGLELINE, DT_VCENTER,
    PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{SetFocus, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_UP};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowLongPtrW,
    GetWindowRect, RegisterClassW, SetForegroundWindow, SetWindowLongPtrW, CS_HREDRAW, CS_VREDRAW,
    GWLP_USERDATA, HMENU, WINDOWPOS, WM_DESTROY, WM_GETOBJECT, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_PAINT, WM_WINDOWPOSCHANGING, WNDCLASSW, WS_CLIPCHILDREN, WS_EX_TOOLWINDOW, WS_POPUP,
    WS_VISIBLE,
};

use crate::icon::apply_window_icons;
use crate::modal::{
    apply_glass_window, glass_fill, glass_secondary_text, glass_text, paint_glass_card,
    place_passwords_popover,
};
use crate::theme::Theme;
use crate::titlebar::scale;
use crate::uia::handle_getobject;

const CLASS: windows::core::PCWSTR = w!("GorkPasswordsDropdown");
const DROPDOWN_WIDTH_DIP: i32 = 360;
const HEADER_DIP: i32 = 36;
const ROW_DIP: i32 = 44;
const EMPTY_HEIGHT_DIP: i32 = 88;

pub const WM_PASSWORDS_CLOSED: u32 = 0x8012;
pub const WM_PASSWORDS_SELECT: u32 = 0x8013;
pub const WM_PASSWORDS_MOVE: u32 = 0x8014;
pub const WM_PASSWORDS_COPY_TOTP: u32 = 0x8068;
pub const WM_PASSWORDS_AUTOFILL_TOTP: u32 = 0x8069;

pub struct PasswordsDropdown {
    pub hwnd: HWND,
}

struct DropdownState {
    parent: HWND,
    snapshot: PasswordDropdownState,
}

impl PasswordsDropdown {
    pub fn open(
        parent: HWND,
        state: &PasswordDropdownState,
        chrome: gork_core_types::layout::ChromeLayout,
    ) -> Option<Self> {
        unsafe {
            register();
            let dpi = GetDpiForWindow(parent);
            let width = scale(DROPDOWN_WIDTH_DIP, dpi);
            let height = scale(dropdown_height_dip(state), dpi);
            let mut parent_rect = RECT::default();
            let _ = GetWindowRect(parent, &mut parent_rect);
            let x = parent_rect.left + scale(24, dpi);
            let y = parent_rect.top + scale(72, dpi);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                CLASS,
                w!("Passwords"),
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
                Box::into_raw(Box::new(DropdownState {
                    parent,
                    snapshot: state.clone(),
                })) as isize,
            );
            crate::winutil::untheme_tree(hwnd);
            place_passwords_popover(hwnd, parent, chrome, dropdown_height_dip(state));
            let _ = SetForegroundWindow(hwnd);
            let _ = SetFocus(hwnd);
            Some(Self { hwnd })
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn refresh(&self, state: &PasswordDropdownState) {
        unsafe {
            if let Some(dropdown) = dropdown_state(self.hwnd) {
                dropdown.snapshot = state.clone();
            }
            let dpi = GetDpiForWindow(self.hwnd);
            let width = scale(DROPDOWN_WIDTH_DIP, dpi);
            let height = scale(dropdown_height_dip(state), dpi);
            let mut rect = RECT::default();
            let _ = GetWindowRect(self.hwnd, &mut rect);
            let _ = windows::Win32::UI::WindowsAndMessaging::MoveWindow(
                self.hwnd, rect.left, rect.top, width, height, true,
            );
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(self.hwnd, None, true);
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

fn dropdown_height_dip(state: &PasswordDropdownState) -> i32 {
    if state.rows.is_empty() {
        EMPTY_HEIGHT_DIP
    } else {
        HEADER_DIP + (state.rows.len() as i32 * ROW_DIP) + 8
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

unsafe fn dropdown_state(hwnd: HWND) -> Option<&'static mut DropdownState> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DropdownState;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}

unsafe fn post_parent(hwnd: HWND, msg: u32, wparam: usize) {
    if let Some(state) = dropdown_state(hwnd) {
        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
            state.parent,
            msg,
            WPARAM(wparam),
            LPARAM(0),
        );
    }
}

fn row_index_at(y_px: i32, dpi: u32, rows: usize) -> Option<usize> {
    let header = scale(HEADER_DIP, dpi);
    if y_px < header {
        return None;
    }
    let index = ((y_px - header) / scale(ROW_DIP, dpi).max(1)) as usize;
    if index < rows {
        Some(index)
    } else {
        None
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
    let _ = glass_fill(&theme);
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

    if let Some(state) = dropdown_state(hwnd) {
        let mut header = RECT {
            left: scale(12, dpi),
            top: 0,
            right: client.right - scale(12, dpi),
            bottom: scale(HEADER_DIP, dpi),
        };
        let mut title = crate::winutil::wide("Passwords");
        if title.last() == Some(&0) {
            title.pop();
        }
        let _ = DrawTextW(
            hdc,
            &mut title,
            &mut header,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        if state.snapshot.rows.is_empty() {
            let mut empty = RECT {
                left: scale(12, dpi),
                top: scale(HEADER_DIP, dpi),
                right: client.right - scale(12, dpi),
                bottom: client.bottom - scale(8, dpi),
            };
            let mut text = crate::winutil::wide(state.snapshot.empty_message());
            if text.last() == Some(&0) {
                text.pop();
            }
            let _ = DrawTextW(
                hdc,
                &mut text,
                &mut empty,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        } else {
            for (index, row) in state.snapshot.rows.iter().enumerate() {
                let top = scale(HEADER_DIP, dpi) + index as i32 * scale(ROW_DIP, dpi);
                let mut rect = RECT {
                    left: scale(8, dpi),
                    top,
                    right: client.right - scale(8, dpi),
                    bottom: top + scale(ROW_DIP, dpi),
                };
                if index == state.snapshot.selected {
                    let sel = CreateSolidBrush(if theme.dark {
                        COLORREF(0x003A342E)
                    } else {
                        COLORREF(0x00E8F8EF)
                    });
                    let _ = FillRect(hdc, &rect, sel);
                    let _ = DeleteObject(sel);
                    let _ = SetTextColor(hdc, glass_text(&theme));
                } else {
                    let _ = SetTextColor(hdc, glass_secondary_text(&theme));
                }
                let label = if row.totp_code.is_empty() {
                    format!("{}   {}   {}", row.username, row.site_label, row.source)
                } else {
                    format!(
                        "{}   {}   TOTP {} ({}s)  Copy TOTP  Autofill TOTP",
                        row.username, row.site_label, row.totp_code, row.totp_remaining
                    )
                };
                let mut wide = crate::winutil::wide(&label);
                if wide.last() == Some(&0) {
                    wide.pop();
                }
                rect.left += scale(8, dpi);
                let _ = DrawTextW(
                    hdc,
                    &mut wide,
                    &mut rect,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
            }
        }
    }

    SelectObject(hdc, old);
    let _ = DeleteObject(font);
    let _ = EndPaint(hwnd, &ps);
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_GETOBJECT => {
            if let Some(result) = handle_getobject(
                hwnd,
                wparam,
                lparam,
                AutomationId::PasswordsDropdown,
                "Passwords",
            ) {
                return result;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_WINDOWPOSCHANGING => {
            crate::modal::clamp_popup_to_parent(hwnd, lparam.0 as *mut WINDOWPOS);
            LRESULT(0)
        }
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        WM_KEYDOWN => {
            match wparam.0 as u16 {
                vk if vk == VK_ESCAPE.0 => post_parent(hwnd, WM_PASSWORDS_CLOSED, 0),
                vk if vk == VK_RETURN.0 => {
                    let index = dropdown_state(hwnd)
                        .map(|s| s.snapshot.selected)
                        .unwrap_or(0);
                    post_parent(hwnd, WM_PASSWORDS_SELECT, index);
                }
                vk if vk == VK_DOWN.0 => post_parent(hwnd, WM_PASSWORDS_MOVE, 1),
                vk if vk == VK_UP.0 => post_parent(hwnd, WM_PASSWORDS_MOVE, 0),
                _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let dpi = GetDpiForWindow(hwnd);
            if let Some(state) = dropdown_state(hwnd) {
                if let Some(index) = row_index_at(y, dpi, state.snapshot.rows.len()) {
                    let mut client = RECT::default();
                    let _ = GetClientRect(hwnd, &mut client);
                    if !state.snapshot.rows[index].totp_code.is_empty()
                        && x > client.right - scale(150, dpi)
                    {
                        if x > client.right - scale(78, dpi) {
                            post_parent(hwnd, WM_PASSWORDS_AUTOFILL_TOTP, index);
                        } else {
                            post_parent(hwnd, WM_PASSWORDS_COPY_TOTP, index);
                        }
                    } else {
                        post_parent(hwnd, WM_PASSWORDS_SELECT, index);
                    }
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DropdownState;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
                let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
