use std::path::PathBuf;

use gork_core_types::settings::BrowserSettings;
use gork_core_types::uia::{control_id, AutomationId};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use windows::Win32::UI::Controls::{InitCommonControlsEx, ICC_BAR_CLASSES, INITCOMMONCONTROLSEX};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, RegisterClassW,
    SetWindowLongPtrW, ShowWindow, BS_DEFPUSHBUTTON, CS_HREDRAW, CS_VREDRAW, ES_AUTOHSCROLL,
    ES_PASSWORD, GWLP_USERDATA, HMENU, SW_SHOW, WINDOW_EX_STYLE, WM_COMMAND, WM_DESTROY,
    WM_GETOBJECT, WM_HSCROLL, WM_PAINT, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_OVERLAPPED,
    WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

use crate::credentials::store_token;
use crate::icon::{apply_window_icons, draw_brand_mark};
use crate::titlebar::apply_round_corners;
use crate::uia::handle_getobject;
use crate::winutil::{read_hwnd_text, set_hwnd_text};

const CLASS: windows::core::PCWSTR = w!("GorkSettingsWindow");
const ID_URL: i32 = 1301;
const ID_TOKEN: i32 = 1302;
const ID_SAVE: i32 = 1303;
const ID_ABOUT: i32 = 1304;
const TBS_AUTOTICKS: u32 = 0x0001;

pub struct SettingsWindow {
    #[allow(dead_code)]
    pub hwnd: HWND,
}

struct SettingsState {
    user_data_dir: PathBuf,
    settings: BrowserSettings,
}

impl SettingsWindow {
    pub fn open(parent: HWND, user_data_dir: PathBuf, settings: BrowserSettings) -> Option<Self> {
        unsafe {
            register();
            let icc = INITCOMMONCONTROLSEX {
                dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_BAR_CLASSES,
            };
            let _ = InitCommonControlsEx(&icc);
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS,
                w!("Gork Browser Settings"),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
                220,
                140,
                480,
                420,
                parent,
                HMENU::default(),
                None,
                None,
            )
            .ok()?;
            apply_window_icons(hwnd);
            apply_round_corners(hwnd);
            let token = settings.feedback_webhook_token.clone();
            let url = settings.feedback_webhook_url.clone();
            let clarity = settings.glass_clarity;
            let _ = SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                Box::into_raw(Box::new(SettingsState {
                    user_data_dir,
                    settings,
                })) as isize,
            );
            create_children(hwnd, &url, &token, clarity);
            let _ = ShowWindow(hwnd, SW_SHOW);
            Some(Self { hwnd })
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

unsafe fn create_children(hwnd: HWND, url: &str, token: &str, clarity: u8) {
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        w!("Zero Telemetry Active — reports leave this PC only when you click Send."),
        crate::winutil::child_style(0),
        44,
        16,
        410,
        32,
        hwnd,
        HMENU::default(),
        None,
        None,
    );
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        w!("Feedback webhook URL (local only)"),
        crate::winutil::child_style(0),
        16,
        60,
        300,
        18,
        hwnd,
        HMENU::default(),
        None,
        None,
    );
    let url_edit = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("EDIT"),
        w!(""),
        crate::winutil::child_style((WS_BORDER | WS_TABSTOP).0 | ES_AUTOHSCROLL as u32),
        16,
        80,
        430,
        26,
        hwnd,
        crate::winutil::ctrl_id(ID_URL),
        None,
        None,
    )
    .unwrap_or_default();
    set_hwnd_text(url_edit, url);

    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        w!("Feedback webhook token (masked, stored locally)"),
        crate::winutil::child_style(0),
        16,
        116,
        360,
        18,
        hwnd,
        HMENU::default(),
        None,
        None,
    );
    let token_edit = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("EDIT"),
        w!(""),
        crate::winutil::child_style(
            (WS_BORDER | WS_TABSTOP).0 | ES_AUTOHSCROLL as u32 | ES_PASSWORD as u32,
        ),
        16,
        136,
        430,
        26,
        hwnd,
        crate::winutil::ctrl_id(ID_TOKEN),
        None,
        None,
    )
    .unwrap_or_default();
    set_hwnd_text(token_edit, token);

    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        w!("Glass Clarity  Clear ↔ Frosted"),
        crate::winutil::child_style(0),
        16,
        176,
        300,
        18,
        hwnd,
        HMENU::default(),
        None,
        None,
    );
    let slider = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("msctls_trackbar32"),
        w!("GlassClaritySlider"),
        crate::winutil::child_style(WS_TABSTOP.0 | TBS_AUTOTICKS),
        16,
        198,
        430,
        32,
        hwnd,
        crate::winutil::ctrl_id(control_id::GLASS_CLARITY),
        None,
        None,
    )
    .unwrap_or_default();
    let _ = windows::Win32::UI::WindowsAndMessaging::SendMessageW(
        slider,
        0x0406, // TBM_SETRANGE
        WPARAM(1),
        LPARAM(100),
    );
    let _ = windows::Win32::UI::WindowsAndMessaging::SendMessageW(
        slider,
        0x0405, // TBM_SETPOS
        WPARAM(1),
        LPARAM(clarity as isize),
    );

    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        w!("About Gork Browser"),
        crate::winutil::child_style(WS_TABSTOP.0),
        16,
        250,
        180,
        28,
        hwnd,
        crate::winutil::ctrl_id(ID_ABOUT),
        None,
        None,
    );
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        w!("Save"),
        crate::winutil::child_style(WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32),
        330,
        330,
        116,
        32,
        hwnd,
        crate::winutil::ctrl_id(ID_SAVE),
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
                AutomationId::GlassClaritySlider,
                "Gork Browser Settings",
            ) {
                return result;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            draw_brand_mark(hdc, 16, 16, 20);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_HSCROLL => LRESULT(0),
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            if id == ID_SAVE {
                save(hwnd);
                let _ = DestroyWindow(hwnd);
            } else if id == ID_ABOUT {
                let _ = windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                    hwnd,
                    w!("Gork Browser\nZen-Slim Liquid Glass\nWebKit PORT=Win\nZero telemetry."),
                    w!("About Gork Browser"),
                    Default::default(),
                );
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
                let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn save(hwnd: HWND) {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
    if ptr.is_null() {
        return;
    }
    let state = &mut *ptr;
    let url = windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, ID_URL)
        .map(read_hwnd_text)
        .unwrap_or_default();
    let token = windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, ID_TOKEN)
        .map(read_hwnd_text)
        .unwrap_or_default();
    let slider =
        windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, control_id::GLASS_CLARITY)
            .unwrap_or_default();
    let pos = windows::Win32::UI::WindowsAndMessaging::SendMessageW(
        slider,
        0x0400, // TBM_GETPOS
        WPARAM(0),
        LPARAM(0),
    )
    .0 as u8;
    state.settings.feedback_webhook_url = url;
    state.settings.feedback_webhook_token = token.clone();
    state.settings.glass_clarity = pos.min(100);
    store_token(&state.user_data_dir, &token);
    let path = BrowserSettings::settings_path(&state.user_data_dir);
    let _ = state.settings.save_to_path(&path);
}
