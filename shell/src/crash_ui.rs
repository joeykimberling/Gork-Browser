use std::fs;
use std::path::{Path, PathBuf};

use gork_core_types::uia::AutomationId;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, RegisterClassW, ShowWindow, CS_HREDRAW, CS_VREDRAW, SW_SHOW,
    WINDOW_EX_STYLE, WM_GETOBJECT, WNDCLASSW, WS_CHILD, WS_VISIBLE,
};

use crate::uia::handle_getobject;

const CLASS: windows::core::PCWSTR = w!("GorkCrashRecoveryBanner");

pub fn crash_marker_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join("session.crash")
}

pub fn previous_session_crashed(user_data_dir: &Path) -> bool {
    crash_marker_path(user_data_dir).exists()
}

pub fn write_crash_marker(user_data_dir: &Path) {
    let _ = fs::create_dir_all(user_data_dir);
    let _ = fs::write(crash_marker_path(user_data_dir), b"crashed");
}

pub fn clear_crash_marker(user_data_dir: &Path) {
    let _ = fs::remove_file(crash_marker_path(user_data_dir));
}

pub fn show_banner(parent: HWND) -> Option<HWND> {
    unsafe {
        register();
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS,
            w!("Gork Browser closed unexpectedly."),
            WS_CHILD | WS_VISIBLE,
            12,
            52,
            520,
            48,
            parent,
            crate::winutil::ctrl_id(gork_core_types::uia::control_id::CRASH_RECOVERY_BANNER),
            None,
            None,
        )
        .ok()?;
        let _ = ShowWindow(hwnd, SW_SHOW);
        Some(hwnd)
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
    if msg == WM_GETOBJECT {
        if let Some(result) = handle_getobject(
            hwnd,
            wparam,
            lparam,
            AutomationId::CrashRecoveryBanner,
            "Gork Browser closed unexpectedly.",
        ) {
            return result;
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
