//! Lightweight Liquid Glass workspace rename prompt.

use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_RETURN};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW,
    GetWindowRect, RegisterClassW, SetForegroundWindow, SetWindowLongPtrW, ShowWindow, CS_HREDRAW,
    CS_VREDRAW, ES_AUTOHSCROLL, GWLP_USERDATA, GWLP_WNDPROC, HMENU, SW_SHOW, WINDOW_EX_STYLE,
    WM_DESTROY, WM_KEYDOWN, WNDCLASSW, WNDPROC, WS_BORDER, WS_EX_TOOLWINDOW, WS_POPUP, WS_TABSTOP,
    WS_VISIBLE,
};

use crate::icon::apply_window_icons;
use crate::titlebar::{apply_modal_chrome, scale};
use crate::winutil::{read_hwnd_text, set_hwnd_text};

const CLASS: windows::core::PCWSTR = w!("GorkWorkspaceRename");
const ID_INPUT: i32 = 1501;
pub const WM_WORKSPACE_RENAME: u32 = 0x8054;
pub const WM_WORKSPACE_RENAME_CLOSED: u32 = 0x8055;

pub struct WorkspaceRename {
    pub hwnd: HWND,
}

struct RenameState {
    parent: HWND,
    edit_proc: isize,
}

impl WorkspaceRename {
    pub fn open(parent: HWND, current: &str) -> Option<Self> {
        unsafe {
            register();
            let dpi = GetDpiForWindow(parent);
            let width = scale(320, dpi);
            let height = scale(72, dpi);
            let mut parent_rect = RECT::default();
            let _ = GetWindowRect(parent, &mut parent_rect);
            let x = parent_rect.left + ((parent_rect.right - parent_rect.left) - width) / 2;
            let y = parent_rect.top + scale(80, dpi);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                CLASS,
                w!("Rename workspace"),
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
            apply_modal_chrome(hwnd);
            let _ = SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                Box::into_raw(Box::new(RenameState {
                    parent,
                    edit_proc: 0,
                })) as isize,
            );
            let input = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("EDIT"),
                w!(""),
                crate::winutil::child_style((WS_BORDER | WS_TABSTOP).0 | ES_AUTOHSCROLL as u32),
                scale(12, dpi),
                scale(18, dpi),
                width - scale(24, dpi),
                scale(32, dpi),
                hwnd,
                crate::winutil::ctrl_id(ID_INPUT),
                None,
                None,
            )
            .ok()?;
            set_hwnd_text(input, current);
            let prev = SetWindowLongPtrW(input, GWLP_WNDPROC, edit_proc as *const () as isize);
            if let Some(state) = rename_state(hwnd) {
                state.edit_proc = prev;
            }
            let _ = SetForegroundWindow(hwnd);
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(input);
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

unsafe fn rename_state(hwnd: HWND) -> Option<&'static mut RenameState> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut RenameState;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}

unsafe extern "system" fn edit_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let parent = windows::Win32::UI::WindowsAndMessaging::GetParent(hwnd).unwrap_or_default();
    if msg == WM_KEYDOWN {
        if wparam.0 as u16 == VK_ESCAPE.0 {
            let _ = DestroyWindow(parent);
            return LRESULT(0);
        }
        if wparam.0 as u16 == VK_RETURN.0 {
            commit(parent);
            return LRESULT(0);
        }
    }
    let prev = rename_state(parent)
        .map(|state| state.edit_proc)
        .unwrap_or(0);
    if prev != 0 {
        let proc: WNDPROC = std::mem::transmute(prev);
        CallWindowProcW(proc, hwnd, msg, wparam, lparam)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_KEYDOWN => {
            if wparam.0 as u16 == VK_ESCAPE.0 {
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            if wparam.0 as u16 == VK_RETURN.0 {
                commit(hwnd);
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut RenameState;
            if !ptr.is_null() {
                let parent = (*ptr).parent;
                drop(Box::from_raw(ptr));
                let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    parent,
                    WM_WORKSPACE_RENAME_CLOSED,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn commit(hwnd: HWND) {
    let input =
        windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, ID_INPUT).unwrap_or_default();
    let text = read_hwnd_text(input);
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut RenameState;
    if ptr.is_null() {
        return;
    }
    let parent = (*ptr).parent;
    let boxed = Box::into_raw(Box::new(text));
    let _ = windows::Win32::UI::WindowsAndMessaging::SendMessageW(
        parent,
        WM_WORKSPACE_RENAME,
        WPARAM(0),
        LPARAM(boxed as isize),
    );
    let _ = DestroyWindow(hwnd);
}
