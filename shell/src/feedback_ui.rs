use gork_core_types::uia::{control_id, AutomationId};
use gork_core_types::{
    build_feedback_payload, EnvironmentInfo, FeedbackCategory, FeedbackDraft, SendIntent,
};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowTextLengthW, GetWindowTextW,
    RegisterClassW, SendMessageW, SetWindowTextW, ShowWindow, BS_DEFPUSHBUTTON, CS_HREDRAW,
    CS_VREDRAW, ES_AUTOHSCROLL, ES_MULTILINE, HMENU, SW_SHOW, WINDOW_EX_STYLE, WM_COMMAND,
    WM_DESTROY, WM_GETOBJECT, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_OVERLAPPED,
    WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

use crate::http::post_json;
use crate::uia::handle_getobject;

const CLASS: windows::core::PCWSTR = w!("GorkFeedbackModal");

pub struct FeedbackModal {
    #[allow(dead_code)]
    pub hwnd: HWND,
}

impl FeedbackModal {
    pub fn open(
        parent: HWND,
        current_url: &str,
        endpoint: Option<String>,
        qa_mode: bool,
    ) -> Option<Self> {
        unsafe {
            register();
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS,
                w!("Send to Gork Browser"),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
                200,
                160,
                480,
                520,
                parent,
                HMENU::default(),
                None,
                None,
            )
            .ok()?;
            let _ = SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                Box::into_raw(Box::new(ModalState {
                    current_url: current_url.to_string(),
                    endpoint,
                    qa_mode,
                })) as isize,
            );
            create_children(hwnd);
            let _ = ShowWindow(hwnd, SW_SHOW);
            Some(Self { hwnd })
        }
    }
}

struct ModalState {
    current_url: String,
    endpoint: Option<String>,
    qa_mode: bool,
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
        w!("Nothing is sent until you click Send."),
        WS_CHILD | WS_VISIBLE,
        16,
        16,
        440,
        20,
        hwnd,
        HMENU::default(),
        None,
        None,
    );
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("EDIT"),
        w!(""),
        crate::winutil::child_style((WS_BORDER | WS_TABSTOP).0 | ES_AUTOHSCROLL as u32),
        16,
        48,
        440,
        28,
        hwnd,
        crate::winutil::ctrl_id(control_id::FEEDBACK_MODAL),
        None,
        None,
    );
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("EDIT"),
        w!(""),
        crate::winutil::child_style((WS_BORDER | WS_TABSTOP).0 | ES_MULTILINE as u32),
        16,
        88,
        440,
        120,
        hwnd,
        crate::winutil::ctrl_id(1102),
        None,
        None,
    );
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        w!("Send to Gork Browser"),
        crate::winutil::child_style(WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32),
        260,
        440,
        196,
        32,
        hwnd,
        crate::winutil::ctrl_id(control_id::FEEDBACK_SEND),
        None,
        None,
    );
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_GETOBJECT => {
            if let Some(result) = handle_getobject(
                hwnd,
                wparam,
                lparam,
                AutomationId::FeedbackModal,
                "Send to Gork Browser",
            ) {
                return result;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            if id == control_id::FEEDBACK_SEND {
                send(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ModalState;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn send(hwnd: HWND) {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ModalState;
    if ptr.is_null() {
        return;
    }
    let state = &*ptr;
    if !SendIntent::user_clicked_send().may_transmit() {
        return;
    }
    let summary = read_text(hwnd, control_id::FEEDBACK_MODAL);
    let details = read_text(hwnd, 1102);
    let draft = FeedbackDraft {
        category: FeedbackCategory::Bug,
        summary,
        details,
        include_environment: true,
        environment: Some(EnvironmentInfo {
            app_version: "0.1.0".into(),
            build_sha: option_env!("GORK_BUILD_SHA").unwrap_or("dev").into(),
            windows_version: "Windows".into(),
            webkit_version: "PORT=Win".into(),
        }),
        current_url: Some(state.current_url.clone()),
        ..FeedbackDraft::default()
    };
    let payload = build_feedback_payload(&draft);
    let json = payload.to_pretty_json();
    if let Some(endpoint) = &state.endpoint {
        let _ = post_json(endpoint, &json);
    } else if !state.qa_mode {
        let _ = windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
            hwnd,
            w!("No feedback endpoint is configured. Use Copy to Clipboard."),
            w!("Gork Browser"),
            Default::default(),
        );
    }
    let _ = DestroyWindow(hwnd);
}

unsafe fn read_text(parent: HWND, id: i32) -> String {
    let child = windows::Win32::UI::WindowsAndMessaging::GetDlgItem(parent, id).unwrap_or_default();
    let len = GetWindowTextLengthW(child);
    let mut buf = vec![0u16; (len + 1) as usize];
    let read = GetWindowTextW(child, &mut buf);
    String::from_utf16_lossy(&buf[..read as usize])
}

use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, SetWindowLongPtrW, GWLP_USERDATA,
};

#[allow(dead_code)]
fn set_preview(hwnd: HWND, text: &str) {
    unsafe {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let _ = SetWindowTextW(hwnd, windows::core::PCWSTR(wide.as_ptr()));
        let _ = SendMessageW(hwnd, 0, WPARAM(0), LPARAM(0));
    }
}
