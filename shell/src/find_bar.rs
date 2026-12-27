//! Floating Liquid Glass Find in Page bar.

use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, SetFocus, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW,
    RegisterClassW, SetWindowLongPtrW, SetWindowPos, ShowWindow, CS_HREDRAW, CS_VREDRAW,
    GWLP_USERDATA, GWLP_WNDPROC, HMENU, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_SHOW, WINDOW_STYLE,
    WM_CHAR, WM_COMMAND, WM_KEYDOWN, WM_NCDESTROY, WNDCLASSW, WNDPROC, WS_CHILD, WS_EX_TOOLWINDOW,
    WS_POPUP, WS_VISIBLE,
};

use crate::winutil::{read_hwnd_text, set_hwnd_text};

const CLASS: windows::core::PCWSTR = w!("GorkFindBar");
const EDIT_ID: i32 = 4101;
const NEXT_ID: i32 = 4102;
const PREV_ID: i32 = 4103;
const CLOSE_ID: i32 = 4104;
const COUNT_ID: i32 = 4105;
const VK_F3: u16 = 0x72;

pub const WM_FIND_NEXT: u32 = 0x8041;
pub const WM_FIND_PREV: u32 = 0x8042;
pub const WM_FIND_CLOSE: u32 = 0x8043;
pub const WM_FIND_QUERY: u32 = 0x8044;

pub struct FindBar {
    pub hwnd: HWND,
    edit: HWND,
    count: HWND,
}

struct FindEditState {
    prev: isize,
    owner: HWND,
}

impl FindBar {
    pub fn open(owner: HWND) -> Option<Self> {
        unsafe {
            register();
            let mut client = RECT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(owner, &mut client);
            let width = 320;
            let height = 40;
            let x = (client.right - width - 12).max(8);
            let y = 12;
            let mut origin = windows::Win32::Foundation::POINT { x, y };
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(owner, &mut origin);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                CLASS,
                w!("Find in Page"),
                WS_POPUP | WS_VISIBLE,
                origin.x,
                origin.y,
                width,
                height,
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
            let edit = CreateWindowExW(
                Default::default(),
                w!("EDIT"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(0x0080),
                8,
                8,
                150,
                24,
                hwnd,
                crate::winutil::ctrl_id(EDIT_ID),
                None,
                None,
            )
            .ok()?;
            let prev = SetWindowLongPtrW(edit, GWLP_WNDPROC, find_edit_proc as *const () as isize);
            let _ = SetWindowLongPtrW(
                edit,
                GWLP_USERDATA,
                Box::into_raw(Box::new(FindEditState { prev, owner })) as isize,
            );
            let count = CreateWindowExW(
                Default::default(),
                w!("STATIC"),
                w!("0 / 0"),
                WS_CHILD | WS_VISIBLE,
                162,
                10,
                52,
                20,
                hwnd,
                crate::winutil::ctrl_id(COUNT_ID),
                None,
                None,
            )
            .unwrap_or_default();
            let _ = CreateWindowExW(
                Default::default(),
                w!("BUTTON"),
                w!("Prev"),
                WS_CHILD | WS_VISIBLE,
                216,
                8,
                32,
                24,
                hwnd,
                crate::winutil::ctrl_id(PREV_ID),
                None,
                None,
            );
            let _ = CreateWindowExW(
                Default::default(),
                w!("BUTTON"),
                w!("Next"),
                WS_CHILD | WS_VISIBLE,
                250,
                8,
                32,
                24,
                hwnd,
                crate::winutil::ctrl_id(NEXT_ID),
                None,
                None,
            );
            let _ = CreateWindowExW(
                Default::default(),
                w!("BUTTON"),
                w!("×"),
                WS_CHILD | WS_VISIBLE,
                286,
                8,
                24,
                24,
                hwnd,
                crate::winutil::ctrl_id(CLOSE_ID),
                None,
                None,
            );
            let _ = SetWindowPos(
                hwnd,
                HWND::default(),
                origin.x,
                origin.y,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetFocus(edit);
            Some(Self { hwnd, edit, count })
        }
    }

    pub fn query(&self) -> String {
        read_hwnd_text(self.edit)
    }

    pub fn set_count(&self, active: u32, total: u32) {
        set_hwnd_text(self.count, &format!("{active} / {total}"));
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
        lpfnWndProc: Some(find_proc),
        hInstance: windows::Win32::System::LibraryLoader::GetModuleHandleW(None)
            .unwrap_or_default()
            .into(),
        lpszClassName: CLASS,
        ..Default::default()
    };
    let _ = RegisterClassW(&class);
}

unsafe fn post_owner(owner: HWND, msg: u32) {
    if !owner.0.is_null() {
        let _ =
            windows::Win32::UI::WindowsAndMessaging::PostMessageW(owner, msg, WPARAM(0), LPARAM(0));
    }
}

unsafe fn handle_find_key(owner: HWND, vk: u16) -> bool {
    let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
    if vk == 0x1B {
        post_owner(owner, WM_FIND_CLOSE);
        return true;
    }
    if vk == 0x0D || vk == VK_F3 {
        post_owner(owner, if shift { WM_FIND_PREV } else { WM_FIND_NEXT });
        return true;
    }
    false
}

unsafe extern "system" fn find_edit_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut FindEditState;
    if msg == WM_KEYDOWN && !state.is_null() && handle_find_key((*state).owner, wparam.0 as u16) {
        return LRESULT(0);
    }
    if msg == WM_CHAR && matches!(wparam.0 as u16, 0x0D | 0x1B) {
        return LRESULT(0);
    }
    if msg == WM_NCDESTROY && !state.is_null() {
        let prev = (*state).prev;
        drop(Box::from_raw(state));
        let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        if prev != 0 {
            let proc: WNDPROC = std::mem::transmute(prev);
            return CallWindowProcW(proc, hwnd, msg, wparam, lparam);
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let prev = if state.is_null() { 0 } else { (*state).prev };
    if prev != 0 {
        let proc: WNDPROC = std::mem::transmute(prev);
        CallWindowProcW(proc, hwnd, msg, wparam, lparam)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

unsafe extern "system" fn find_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let owner = windows::Win32::UI::WindowsAndMessaging::GetWindow(
        hwnd,
        windows::Win32::UI::WindowsAndMessaging::GW_OWNER,
    )
    .unwrap_or_default();
    match msg {
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            let notify = ((wparam.0 >> 16) & 0xFFFF) as u16;
            if id == EDIT_ID && notify == 0x0300 {
                post_owner(owner, WM_FIND_QUERY);
            }
            if id == NEXT_ID {
                post_owner(owner, WM_FIND_NEXT);
            }
            if id == PREV_ID {
                post_owner(owner, WM_FIND_PREV);
            }
            if id == CLOSE_ID {
                post_owner(owner, WM_FIND_CLOSE);
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if handle_find_key(owner, wparam.0 as u16) {
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
