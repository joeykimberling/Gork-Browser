use std::fs;
use std::path::{Path, PathBuf};

use gork_core_types::uia::{control_id, AutomationId};
use gork_core_types::{build_crash_payload, CrashReportDraft, EnvironmentInfo, SendIntent};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, RegisterClassW,
    SetWindowLongPtrW, ShowWindow, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, CS_HREDRAW, CS_VREDRAW,
    ES_MULTILINE, ES_READONLY, GWLP_USERDATA, HMENU, SW_SHOW, WINDOW_EX_STYLE, WM_COMMAND,
    WM_DESTROY, WM_GETOBJECT, WM_PAINT, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_OVERLAPPED,
    WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

use crate::http::{copy_to_clipboard, post_json};
use crate::icon::{apply_window_icons, draw_brand_mark};
use crate::titlebar::apply_round_corners;
use crate::uia::handle_getobject;
use crate::winutil::{read_hwnd_text, set_hwnd_text};

const CLASS: windows::core::PCWSTR = w!("GorkCrashRecoveryBanner");
const ID_INCLUDE_URL: i32 = 1201;
const ID_NOTE: i32 = 1202;
const ID_PREVIEW: i32 = 1203;
const ID_RESTORE: i32 = 1204;
const ID_FRESH: i32 = 1205;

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

pub struct CrashOpen {
    pub endpoint: Option<String>,
    pub token: String,
    pub qa_mode: bool,
    pub environment: EnvironmentInfo,
    pub last_url: String,
    pub dump_dir: PathBuf,
}

pub fn show_dialog(parent: HWND, open: CrashOpen) -> Option<HWND> {
    unsafe {
        register();
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS,
            w!("Gork Browser closed unexpectedly."),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            180,
            140,
            520,
            560,
            parent,
            crate::winutil::ctrl_id(control_id::CRASH_RECOVERY_BANNER),
            None,
            None,
        )
        .ok()?;
        apply_window_icons(hwnd);
        apply_round_corners(hwnd);
        let timestamp = chrono_like_now();
        let draft = CrashReportDraft {
            timestamp,
            faulting_module: "gork-browser.exe".into(),
            stack_summary: read_dump_summary(&open.dump_dir),
            note: String::new(),
            include_url: false,
            last_active_url: Some(open.last_url.clone()),
            environment: Some(open.environment.clone()),
        };
        let _ = SetWindowLongPtrW(
            hwnd,
            GWLP_USERDATA,
            Box::into_raw(Box::new(CrashState {
                endpoint: open.endpoint,
                token: open.token,
                qa_mode: open.qa_mode,
                draft,
                reviewing: false,
            })) as isize,
        );
        create_children(hwnd);
        let _ = ShowWindow(hwnd, SW_SHOW);
        Some(hwnd)
    }
}

struct CrashState {
    endpoint: Option<String>,
    token: String,
    qa_mode: bool,
    draft: CrashReportDraft,
    reviewing: bool,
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

unsafe fn create_children(hwnd: HWND) {
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        w!("Gork Browser closed unexpectedly."),
        WS_CHILD | WS_VISIBLE,
        48,
        16,
        440,
        22,
        hwnd,
        HMENU::default(),
        None,
        None,
    );
    button(hwnd, ID_RESTORE, "Restore Previous Tabs", 16, 52, 180, true);
    button(hwnd, ID_FRESH, "Start Fresh", 206, 52, 120, false);
    button(
        hwnd,
        control_id::CRASH_REPORT_REVIEW,
        "Review & Send Crash Report…",
        16,
        92,
        240,
        false,
    );
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        w!("Include last active URL"),
        crate::winutil::child_style(WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32),
        16,
        136,
        240,
        22,
        hwnd,
        crate::winutil::ctrl_id(ID_INCLUDE_URL),
        None,
        None,
    );
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("EDIT"),
        w!(""),
        crate::winutil::child_style((WS_BORDER | WS_TABSTOP).0 | ES_MULTILINE as u32),
        16,
        164,
        470,
        60,
        hwnd,
        crate::winutil::ctrl_id(ID_NOTE),
        None,
        None,
    );
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("EDIT"),
        w!(""),
        crate::winutil::child_style(
            (WS_BORDER | WS_TABSTOP).0 | ES_MULTILINE as u32 | ES_READONLY as u32,
        ),
        16,
        232,
        470,
        220,
        hwnd,
        crate::winutil::ctrl_id(ID_PREVIEW),
        None,
        None,
    );
    button(
        hwnd,
        control_id::CRASH_COPY,
        "Copy to Clipboard",
        16,
        464,
        150,
        false,
    );
    button(
        hwnd,
        control_id::CRASH_DISMISS,
        "Don't Send",
        176,
        464,
        110,
        false,
    );
    button(
        hwnd,
        control_id::CRASH_NEVER,
        "Never send",
        296,
        464,
        90,
        false,
    );
    button(
        hwnd,
        control_id::CRASH_SEND,
        "Send to Gork Browser",
        300,
        500,
        186,
        true,
    );
}

unsafe fn button(hwnd: HWND, id: i32, label: &str, x: i32, y: i32, w: i32, def: bool) {
    let wide = crate::winutil::wide(label);
    let extra = if def {
        WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32
    } else {
        WS_TABSTOP.0
    };
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        windows::core::PCWSTR(wide.as_ptr()),
        crate::winutil::child_style(extra),
        x,
        y,
        w,
        28,
        hwnd,
        crate::winutil::ctrl_id(id),
        None,
        None,
    );
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_GETOBJECT => {
            let id = if reviewing(hwnd) {
                AutomationId::CrashReportReviewButton
            } else {
                AutomationId::CrashRecoveryBanner
            };
            if let Some(result) = handle_getobject(
                hwnd,
                wparam,
                lparam,
                AutomationId::CrashRecoveryBanner,
                "Gork Browser closed unexpectedly.",
            ) {
                let _ = id;
                return result;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            draw_brand_mark(hdc, 16, 14, 24);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            match id {
                control_id::CRASH_REPORT_REVIEW => begin_review(hwnd),
                ID_INCLUDE_URL | ID_NOTE => refresh_preview(hwnd),
                control_id::CRASH_COPY => copy_preview(hwnd),
                control_id::CRASH_SEND => send(hwnd),
                control_id::CRASH_DISMISS | ID_RESTORE | ID_FRESH => {
                    let _ = DestroyWindow(hwnd);
                }
                control_id::CRASH_NEVER => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut CrashState;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
                let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn reviewing(hwnd: HWND) -> bool {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut CrashState;
    !ptr.is_null() && (*ptr).reviewing
}

unsafe fn begin_review(hwnd: HWND) {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut CrashState;
    if !ptr.is_null() {
        (*ptr).reviewing = true;
    }
    refresh_preview(hwnd);
}

unsafe fn current_draft(hwnd: HWND) -> Option<CrashReportDraft> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut CrashState;
    if ptr.is_null() {
        return None;
    }
    let mut draft = (*ptr).draft.clone();
    draft.note = read_child(hwnd, ID_NOTE);
    let child = windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, ID_INCLUDE_URL)
        .unwrap_or_default();
    draft.include_url =
        windows::Win32::UI::WindowsAndMessaging::SendMessageW(child, 0x00F0, WPARAM(0), LPARAM(0))
            .0
            == 1;
    Some(draft)
}

unsafe fn refresh_preview(hwnd: HWND) {
    if let Some(draft) = current_draft(hwnd) {
        let json = build_crash_payload(&draft).to_pretty_json();
        if let Ok(preview) = windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, ID_PREVIEW) {
            set_hwnd_text(preview, &json);
        }
    }
}

unsafe fn copy_preview(hwnd: HWND) {
    if let Some(draft) = current_draft(hwnd) {
        let json = build_crash_payload(&draft).to_pretty_json();
        let _ = copy_to_clipboard(hwnd, &json);
    }
}

unsafe fn send(hwnd: HWND) {
    if !SendIntent::user_clicked_send().may_transmit() {
        return;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut CrashState;
    if ptr.is_null() {
        return;
    }
    let Some(draft) = current_draft(hwnd) else {
        return;
    };
    let payload = build_crash_payload(&draft);
    let json = payload.to_pretty_json();
    let state = &*ptr;
    if let Some(endpoint) = state.endpoint.as_deref().filter(|s| !s.is_empty()) {
        let token = if state.token.is_empty() {
            None
        } else {
            Some(state.token.as_str())
        };
        let _ = post_json(endpoint, &json, token);
    } else if !state.qa_mode {
        let _ = windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
            hwnd,
            w!("No feedback webhook URL is configured. Use Copy to Clipboard."),
            w!("Gork Browser"),
            Default::default(),
        );
        return;
    }
    let _ = DestroyWindow(hwnd);
}

unsafe fn read_child(parent: HWND, id: i32) -> String {
    let child = windows::Win32::UI::WindowsAndMessaging::GetDlgItem(parent, id).unwrap_or_default();
    read_hwnd_text(child)
}

fn read_dump_summary(dump_dir: &Path) -> String {
    let path = dump_dir.join("gork-crash.dmp");
    match fs::metadata(&path) {
        Ok(meta) => format!("minidump {} ({} bytes)", path.display(), meta.len()),
        Err(_) => "no local minidump on disk".into(),
    }
}

fn chrono_like_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{secs}")
}
