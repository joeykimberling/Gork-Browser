use windows::Win32::UI::WindowsAndMessaging::{HMENU, WINDOW_STYLE, WS_CHILD, WS_VISIBLE};

pub fn ctrl_id(id: i32) -> HMENU {
    HMENU(id as isize as *mut core::ffi::c_void)
}

pub fn child_style(extra: u32) -> WINDOW_STYLE {
    WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | extra)
}
