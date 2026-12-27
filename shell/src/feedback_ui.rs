use gork_core_types::uia::{control_id, AutomationId};
use gork_core_types::{
    build_feedback_payload, EnvironmentInfo, FeedbackCategory, FeedbackDraft, SendIntent,
};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, RegisterClassW,
    SendMessageW, SetWindowLongPtrW, ShowWindow, BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON,
    BS_DEFPUSHBUTTON, CS_HREDRAW, CS_VREDRAW, ES_AUTOHSCROLL, ES_MULTILINE, ES_READONLY,
    GWLP_USERDATA, HMENU, SW_SHOW, WINDOW_EX_STYLE, WM_COMMAND, WM_DESTROY, WM_GETOBJECT, WM_PAINT,
    WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

use crate::http::{copy_to_clipboard, post_json};
use crate::icon::{apply_window_icons, draw_brand_mark};
use crate::titlebar::apply_round_corners;
use crate::uia::handle_getobject;
use crate::winutil::{read_hwnd_text, set_hwnd_text};

const CLASS: windows::core::PCWSTR = w!("GorkFeedbackModal");

const ID_CAT_BUG: i32 = 1101;
const ID_CAT_COMPAT: i32 = 1103;
const ID_CAT_POLISH: i32 = 1104;
const ID_CAT_IDEA: i32 = 1105;
const ID_INCLUDE_URL: i32 = 1106;
const ID_INCLUDE_ENV: i32 = 1107;
const ID_INCLUDE_LOGS: i32 = 1108;
const ID_PREVIEW: i32 = 1109;

pub struct FeedbackModal {
    #[allow(dead_code)]
    pub hwnd: HWND,
}

pub struct FeedbackOpen {
    pub current_url: String,
    pub endpoint: Option<String>,
    pub token: String,
    pub qa_mode: bool,
    pub environment: EnvironmentInfo,
    pub log_tail: String,
}

impl FeedbackModal {
    pub fn open(parent: HWND, open: FeedbackOpen) -> Option<Self> {
        unsafe {
            register();
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS,
                w!("Send to Gork Browser"),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
                200,
                120,
                480,
                640,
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
                Box::into_raw(Box::new(ModalState {
                    current_url: open.current_url,
                    endpoint: open.endpoint,
                    token: open.token,
                    qa_mode: open.qa_mode,
                    environment: open.environment,
                    log_tail: open.log_tail,
                    category: FeedbackCategory::Bug,
                })) as isize,
            );
            create_children(hwnd);
            refresh_preview(hwnd);
            let _ = ShowWindow(hwnd, SW_SHOW);
            Some(Self { hwnd })
        }
    }
}

struct ModalState {
    current_url: String,
    endpoint: Option<String>,
    token: String,
    qa_mode: bool,
    environment: EnvironmentInfo,
    log_tail: String,
    category: FeedbackCategory,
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
        44,
        16,
        410,
        20,
        hwnd,
        HMENU::default(),
        None,
        None,
    );
    radio(hwnd, ID_CAT_BUG, "Bug", 16, 44, true);
    radio(hwnd, ID_CAT_COMPAT, "Site Compat", 90, 44, false);
    radio(hwnd, ID_CAT_POLISH, "UI Polish", 200, 44, false);
    radio(hwnd, ID_CAT_IDEA, "Idea", 300, 44, false);

    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("EDIT"),
        w!(""),
        crate::winutil::child_style((WS_BORDER | WS_TABSTOP).0 | ES_AUTOHSCROLL as u32),
        16,
        76,
        440,
        28,
        hwnd,
        crate::winutil::ctrl_id(control_id::FEEDBACK_SUMMARY),
        None,
        None,
    );
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("EDIT"),
        w!(""),
        crate::winutil::child_style((WS_BORDER | WS_TABSTOP).0 | ES_MULTILINE as u32),
        16,
        112,
        440,
        90,
        hwnd,
        crate::winutil::ctrl_id(control_id::FEEDBACK_DETAILS),
        None,
        None,
    );
    check(hwnd, ID_INCLUDE_URL, "Current page URL", 16, 210, false);
    check(
        hwnd,
        ID_INCLUDE_ENV,
        "Build & environment info",
        16,
        234,
        true,
    );
    check(
        hwnd,
        ID_INCLUDE_LOGS,
        "Recent engine/console log tail",
        16,
        258,
        false,
    );

    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("EDIT"),
        w!(""),
        crate::winutil::child_style(
            (WS_BORDER | WS_TABSTOP).0 | ES_MULTILINE as u32 | ES_READONLY as u32,
        ),
        16,
        290,
        440,
        220,
        hwnd,
        crate::winutil::ctrl_id(ID_PREVIEW),
        None,
        None,
    );
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        w!("Copy to Clipboard"),
        crate::winutil::child_style(WS_TABSTOP.0),
        16,
        524,
        150,
        32,
        hwnd,
        crate::winutil::ctrl_id(control_id::FEEDBACK_COPY),
        None,
        None,
    );
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        w!("Cancel"),
        crate::winutil::child_style(WS_TABSTOP.0),
        176,
        524,
        90,
        32,
        hwnd,
        crate::winutil::ctrl_id(control_id::FEEDBACK_CANCEL),
        None,
        None,
    );
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        w!("Send to Gork Browser"),
        crate::winutil::child_style(WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32),
        276,
        524,
        180,
        32,
        hwnd,
        crate::winutil::ctrl_id(control_id::FEEDBACK_SEND),
        None,
        None,
    );
    if let Ok(send) =
        windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, control_id::FEEDBACK_SEND)
    {
        crate::uia::attach_automation_id(send, AutomationId::FeedbackSendButton);
    }
}

unsafe fn radio(hwnd: HWND, id: i32, label: &str, x: i32, y: i32, checked: bool) {
    let wide = crate::winutil::wide(label);
    let child = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        windows::core::PCWSTR(wide.as_ptr()),
        crate::winutil::child_style(WS_TABSTOP.0 | BS_AUTORADIOBUTTON as u32),
        x,
        y,
        100,
        22,
        hwnd,
        crate::winutil::ctrl_id(id),
        None,
        None,
    )
    .unwrap_or_default();
    if checked {
        let _ = SendMessageW(child, 0x00F1, WPARAM(1), LPARAM(0)); // BM_SETCHECK
    }
}

unsafe fn check(hwnd: HWND, id: i32, label: &str, x: i32, y: i32, checked: bool) {
    let wide = crate::winutil::wide(label);
    let child = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        windows::core::PCWSTR(wide.as_ptr()),
        crate::winutil::child_style(WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32),
        x,
        y,
        300,
        22,
        hwnd,
        crate::winutil::ctrl_id(id),
        None,
        None,
    )
    .unwrap_or_default();
    if checked {
        let _ = SendMessageW(child, 0x00F1, WPARAM(1), LPARAM(0));
    }
}

unsafe fn checked(hwnd: HWND, id: i32) -> bool {
    let child = windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, id).unwrap_or_default();
    SendMessageW(child, 0x00F0, WPARAM(0), LPARAM(0)).0 == 1 // BM_GETCHECK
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
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            draw_brand_mark(hdc, 16, 12, 20);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            match id {
                ID_CAT_BUG | ID_CAT_COMPAT | ID_CAT_POLISH | ID_CAT_IDEA | ID_INCLUDE_URL
                | ID_INCLUDE_ENV | ID_INCLUDE_LOGS => {
                    set_category(hwnd, id);
                    refresh_preview(hwnd);
                }
                control_id::FEEDBACK_COPY => copy_preview(hwnd),
                control_id::FEEDBACK_CANCEL => {
                    let _ = DestroyWindow(hwnd);
                }
                control_id::FEEDBACK_SEND => send(hwnd),
                _ => refresh_preview(hwnd),
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ModalState;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
                let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn set_category(hwnd: HWND, id: i32) {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ModalState;
    if ptr.is_null() {
        return;
    }
    (*ptr).category = match id {
        ID_CAT_COMPAT => FeedbackCategory::SiteCompat,
        ID_CAT_POLISH => FeedbackCategory::UiPolish,
        ID_CAT_IDEA => FeedbackCategory::Idea,
        ID_CAT_BUG => FeedbackCategory::Bug,
        _ => (*ptr).category,
    };
}

unsafe fn draft_from_ui(hwnd: HWND) -> Option<(FeedbackDraft, *mut ModalState)> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ModalState;
    if ptr.is_null() {
        return None;
    }
    let state = &*ptr;
    let summary = read_child(hwnd, control_id::FEEDBACK_SUMMARY);
    let details = read_child(hwnd, control_id::FEEDBACK_DETAILS);
    Some((
        FeedbackDraft {
            category: state.category,
            summary,
            details,
            include_url: checked(hwnd, ID_INCLUDE_URL),
            current_url: Some(state.current_url.clone()),
            include_screenshot: false,
            include_environment: checked(hwnd, ID_INCLUDE_ENV),
            include_logs: checked(hwnd, ID_INCLUDE_LOGS),
            log_tail: Some(state.log_tail.clone()),
            environment: Some(state.environment.clone()),
        },
        ptr,
    ))
}

unsafe fn refresh_preview(hwnd: HWND) {
    if let Some((draft, _)) = draft_from_ui(hwnd) {
        let json = build_feedback_payload(&draft).to_pretty_json();
        if let Ok(preview) = windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, ID_PREVIEW) {
            set_hwnd_text(preview, &json);
        }
    }
}

unsafe fn copy_preview(hwnd: HWND) {
    if let Some((draft, _)) = draft_from_ui(hwnd) {
        let json = build_feedback_payload(&draft).to_pretty_json();
        let _ = copy_to_clipboard(hwnd, &json);
    }
}

unsafe fn send(hwnd: HWND) {
    let Some((draft, ptr)) = draft_from_ui(hwnd) else {
        return;
    };
    if !SendIntent::user_clicked_send().may_transmit() {
        return;
    }
    if draft.summary.trim().is_empty() {
        return;
    }
    let state = &*ptr;
    let payload = build_feedback_payload(&draft);
    let json = payload.to_pretty_json();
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
            w!("No feedback webhook URL is configured. Use Copy to Clipboard or add one in Settings."),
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
