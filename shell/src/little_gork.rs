//! Little Gork lightweight windows: URL bar, Promote to Main Window, Close.

use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, PostMessageW,
    RegisterClassW, SetWindowLongPtrW, ShowWindow, CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, HMENU,
    SW_SHOW, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_NCDESTROY, WNDCLASSW, WS_CHILD,
    WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

use crate::icon::apply_window_icons;
use crate::winutil::ctrl_id;

const CLASS: windows::core::PCWSTR = w!("GorkLittleGorkWindow");
const ID_PROMOTE: i32 = 7101;
const ID_CLOSE: i32 = 7102;
const ID_URL: i32 = 7103;

pub const WM_LITTLE_GORK_PROMOTE: u32 = 0x8073;
pub const WM_LITTLE_GORK_CLOSED: u32 = 0x8074;

pub struct LittleGorkWindow {
    #[allow(dead_code)]
    pub hwnd: HWND,
}

struct LittleState {
    parent: HWND,
    url: String,
    container_id: String,
    private_mode: bool,
}

impl LittleGorkWindow {
    pub fn open(parent: HWND, url: &str, container_id: &str, private_mode: bool) -> Option<Self> {
        unsafe {
            register();
            let hwnd = CreateWindowExW(
                Default::default(),
                CLASS,
                w!("Little Gork"),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                120,
                120,
                720,
                520,
                parent,
                HMENU::default(),
                None,
                None,
            )
            .ok()?;
            apply_window_icons(hwnd);
            let state = Box::into_raw(Box::new(LittleState {
                parent,
                url: url.to_string(),
                container_id: container_id.to_string(),
                private_mode,
            }));
            let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);
            let _ = CreateWindowExW(
                Default::default(),
                w!("EDIT"),
                windows::core::PCWSTR::from_raw(wide(url).as_ptr()),
                WS_CHILD | WS_VISIBLE,
                8,
                8,
                480,
                24,
                hwnd,
                ctrl_id(ID_URL),
                None,
                None,
            );
            let _ = CreateWindowExW(
                Default::default(),
                w!("BUTTON"),
                w!("Promote to Main Window"),
                WS_CHILD | WS_VISIBLE,
                496,
                8,
                160,
                24,
                hwnd,
                ctrl_id(ID_PROMOTE),
                None,
                None,
            );
            let _ = CreateWindowExW(
                Default::default(),
                w!("BUTTON"),
                w!("Close"),
                WS_CHILD | WS_VISIBLE,
                662,
                8,
                48,
                24,
                hwnd,
                ctrl_id(ID_CLOSE),
                None,
                None,
            );
            let _ = ShowWindow(hwnd, SW_SHOW);
            Some(Self { hwnd })
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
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
        WM_COMMAND => {
            let id = (wparam.0 as u32) & 0xffff;
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut LittleState;
            if ptr.is_null() {
                return LRESULT(0);
            }
            let state = &*ptr;
            if id == ID_PROMOTE as u32 {
                let payload = Box::new(PromotePayload {
                    url: state.url.clone(),
                    container_id: state.container_id.clone(),
                    private_mode: state.private_mode,
                });
                let raw = Box::into_raw(payload);
                if PostMessageW(
                    state.parent,
                    WM_LITTLE_GORK_PROMOTE,
                    WPARAM(0),
                    LPARAM(raw as isize),
                )
                .is_err()
                {
                    drop(Box::from_raw(raw));
                }
                let _ = DestroyWindow(hwnd);
            } else if id == ID_CLOSE as u32 {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut LittleState;
            if !ptr.is_null() {
                let parent = (*ptr).parent;
                if windows::Win32::UI::WindowsAndMessaging::IsWindow(parent).as_bool() {
                    let _ = PostMessageW(parent, WM_LITTLE_GORK_CLOSED, WPARAM(0), LPARAM(0));
                }
            }
            LRESULT(0)
        }
        WM_NCDESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut LittleState;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
                let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub struct PromotePayload {
    pub url: String,
    pub container_id: String,
    pub private_mode: bool,
}
