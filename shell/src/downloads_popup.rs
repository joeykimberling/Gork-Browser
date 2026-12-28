use gork_core_types::{
    download_row_action, download_row_at, DownloadRowAction, DownloadState, DownloadStore,
};
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect,
    InvalidateRect, SelectObject, SetBkMode, SetTextColor, DT_END_ELLIPSIS, DT_LEFT, DT_SINGLELINE,
    DT_VCENTER, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowLongPtrW,
    GetWindowRect, RegisterClassW, SetForegroundWindow, SetWindowLongPtrW, ShowWindow, CS_HREDRAW,
    CS_VREDRAW, GWLP_USERDATA, HMENU, SW_SHOW, WM_ACTIVATE, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_PAINT, WM_RBUTTONDOWN, WNDCLASSW, WS_BORDER, WS_EX_TOOLWINDOW, WS_POPUP,
    WS_VISIBLE,
};

use crate::icon::apply_window_icons;
use crate::layout::px_to_dip;
use crate::titlebar::{apply_round_corners, scale};

const CLASS: windows::core::PCWSTR = w!("GorkDownloadsPopup");

pub const WM_DOWNLOADS_CLOSED: u32 = 0x801C;
pub const WM_DOWNLOADS_ACTION: u32 = 0x801D;

#[derive(Debug, Clone)]
pub enum DownloadUiAction {
    Cancel(u64),
    Open(String),
    Reveal(String),
    Remove(u64),
    ClearCompleted,
}

pub struct DownloadsPopup {
    pub hwnd: HWND,
}

struct PopupState {
    parent: HWND,
    store: DownloadStore,
}

impl DownloadsPopup {
    pub fn open(parent: HWND, store: &DownloadStore) -> Option<Self> {
        unsafe {
            register();
            let dpi = GetDpiForWindow(parent);
            let width = scale(420, dpi);
            let height = scale(360, dpi);
            let mut parent_rect = RECT::default();
            let _ = GetWindowRect(parent, &mut parent_rect);
            let x = parent_rect.right - width - scale(16, dpi);
            let y = parent_rect.bottom - height - scale(48, dpi);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                CLASS,
                w!("Downloads"),
                WS_POPUP | WS_VISIBLE | WS_BORDER,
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
            apply_round_corners(hwnd);
            let _ = SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                Box::into_raw(Box::new(PopupState {
                    parent,
                    store: store.clone(),
                })) as isize,
            );
            refresh(hwnd);
            let _ = SetForegroundWindow(hwnd);
            let _ = ShowWindow(hwnd, SW_SHOW);
            Some(Self { hwnd })
        }
    }

    pub fn refresh_store(&self, store: &DownloadStore) {
        unsafe {
            if let Some(state) = popup_state(self.hwnd) {
                state.store = store.clone();
            }
            refresh(self.hwnd);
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

unsafe fn popup_state(hwnd: HWND) -> Option<&'static mut PopupState> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupState;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}

unsafe fn refresh(hwnd: HWND) {
    let _ = InvalidateRect(hwnd, None, true);
}

unsafe fn paint_popup(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut client = RECT::default();
    let _ = GetClientRect(hwnd, &mut client);
    let dpi = GetDpiForWindow(hwnd);
    let bg = CreateSolidBrush(COLORREF(0x002B2B2B));
    let _ = FillRect(hdc, &client, bg);
    let _ = DeleteObject(bg);
    let font = CreateFontW(
        -scale(13, dpi),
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
        0,
        0,
        w!("Segoe UI"),
    );
    let old_font = SelectObject(hdc, font);
    let _ = SetBkMode(hdc, TRANSPARENT);
    let _ = SetTextColor(hdc, COLORREF(0x00F5F5F5));
    if let Some(state) = popup_state(hwnd) {
        if state.store.entries.is_empty() {
            let mut empty: Vec<u16> = "No downloads yet.".encode_utf16().collect();
            let mut rect = RECT {
                left: scale(12, dpi),
                top: scale(12, dpi),
                right: client.right - scale(12, dpi),
                bottom: scale(40, dpi),
            };
            let _ = DrawTextW(
                hdc,
                &mut empty,
                &mut rect,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
        } else {
            for (index, item) in state.store.entries.iter().take(12).enumerate() {
                let top = scale(12 + index as i32 * 32, dpi);
                let status = match item.state {
                    DownloadState::InProgress => "Cancel",
                    DownloadState::Completed => "Open",
                    DownloadState::Failed | DownloadState::Canceled => "Remove",
                };
                let mut label: Vec<u16> = format!("{}  ({status})", item.filename)
                    .encode_utf16()
                    .collect();
                let mut rect = RECT {
                    left: scale(12, dpi),
                    top,
                    right: client.right - scale(12, dpi),
                    bottom: top + scale(32, dpi),
                };
                let _ = DrawTextW(
                    hdc,
                    &mut label,
                    &mut rect,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
            }
        }
    }
    let _ = SelectObject(hdc, old_font);
    let _ = DeleteObject(font);
    let _ = EndPaint(hwnd, &ps);
}

unsafe fn action_for_click(hwnd: HWND, x: i32, y: i32, reveal: bool) -> Option<DownloadUiAction> {
    let state = popup_state(hwnd)?;
    let dpi = GetDpiForWindow(hwnd);
    let mut client = RECT::default();
    let _ = GetClientRect(hwnd, &mut client);
    let row = download_row_at(px_to_dip(y, dpi), state.store.entries.len())?;
    let item = state.store.entries.get(row)?;
    if reveal {
        return (item.state == DownloadState::Completed)
            .then(|| DownloadUiAction::Reveal(item.path.clone()));
    }
    Some(
        match download_row_action(px_to_dip(x, dpi), px_to_dip(client.right, dpi), item.state) {
            DownloadRowAction::Cancel => DownloadUiAction::Cancel(item.id),
            DownloadRowAction::Open => DownloadUiAction::Open(item.path.clone()),
            DownloadRowAction::Reveal => DownloadUiAction::Reveal(item.path.clone()),
            DownloadRowAction::Remove => DownloadUiAction::Remove(item.id),
        },
    )
}

unsafe fn post_action(hwnd: HWND, action: DownloadUiAction) {
    let Some(state) = popup_state(hwnd) else {
        return;
    };
    let parent = state.parent;
    let boxed = Box::into_raw(Box::new(action));
    let _ = windows::Win32::UI::WindowsAndMessaging::SendMessageW(
        parent,
        WM_DOWNLOADS_ACTION,
        WPARAM(0),
        LPARAM(boxed as isize),
    );
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            paint_popup(hwnd);
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if wparam.0 as u16 == VK_ESCAPE.0 {
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            if let Some(action) = action_for_click(hwnd, x, y, false) {
                post_action(hwnd, action);
            } else {
                post_action(hwnd, DownloadUiAction::ClearCompleted);
            }
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            if let Some(action) = action_for_click(hwnd, x, y, true) {
                post_action(hwnd, action);
            }
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) == 0 {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupState;
            if !ptr.is_null() {
                let parent = (*ptr).parent;
                drop(Box::from_raw(ptr));
                let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    parent,
                    WM_DOWNLOADS_CLOSED,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn decode_action(lparam: LPARAM) -> Option<DownloadUiAction> {
    if lparam.0 == 0 {
        return None;
    }
    Some(*unsafe { Box::from_raw(lparam.0 as *mut DownloadUiAction) })
}
