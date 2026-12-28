use gork_core_types::{DownloadState, DownloadStore};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, GetWindowRect,
    RegisterClassW, SetForegroundWindow, SetWindowLongPtrW, ShowWindow, CS_HREDRAW, CS_VREDRAW,
    GWLP_USERDATA, HMENU, SW_SHOW, WM_ACTIVATE, WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_RBUTTONDOWN, WNDCLASSW, WS_BORDER, WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
};

use crate::icon::apply_window_icons;
use crate::titlebar::{apply_round_corners, scale};
use crate::winutil::set_hwnd_text;

const CLASS: windows::core::PCWSTR = w!("GorkDownloadsPopup");
const ID_LIST: i32 = 1601;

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
            let _ = CreateWindowExW(
                windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!(""),
                crate::winutil::child_style(0),
                scale(12, dpi),
                scale(12, dpi),
                width - scale(24, dpi),
                height - scale(24, dpi),
                hwnd,
                crate::winutil::ctrl_id(ID_LIST),
                None,
                None,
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
    let text = if let Some(state) = popup_state(hwnd) {
        if state.store.entries.is_empty() {
            "No downloads yet.".into()
        } else {
            state
                .store
                .entries
                .iter()
                .take(12)
                .map(|item| {
                    let status = match item.state {
                        DownloadState::InProgress => format!("{} bytes", item.received_bytes),
                        DownloadState::Completed => "Completed — click to open".into(),
                        DownloadState::Failed => "Failed".into(),
                        DownloadState::Canceled => "Canceled".into(),
                    };
                    format!("{}  ({status})", item.filename)
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
    } else {
        String::new()
    };
    if let Ok(label) = windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, ID_LIST) {
        set_hwnd_text(label, &text);
    }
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
        WM_KEYDOWN => {
            if wparam.0 as u16 == VK_ESCAPE.0 {
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONDOWN => {
            if let Some(state) = popup_state(hwnd) {
                if let Some(first) = state.store.entries.first() {
                    match first.state {
                        DownloadState::InProgress => {
                            post_action(hwnd, DownloadUiAction::Cancel(first.id))
                        }
                        DownloadState::Completed => {
                            post_action(hwnd, DownloadUiAction::Open(first.path.clone()))
                        }
                        DownloadState::Failed | DownloadState::Canceled => {
                            post_action(hwnd, DownloadUiAction::Remove(first.id))
                        }
                    }
                } else {
                    post_action(hwnd, DownloadUiAction::ClearCompleted);
                }
            }
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            if let Some(state) = popup_state(hwnd) {
                if let Some(first) = state.store.entries.first() {
                    if first.state == DownloadState::Completed {
                        post_action(hwnd, DownloadUiAction::Reveal(first.path.clone()));
                    } else {
                        post_action(hwnd, DownloadUiAction::ClearCompleted);
                    }
                }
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
