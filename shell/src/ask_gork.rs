use std::fs;
use std::path::{Path, PathBuf};

use gork_core_types::ask_gork::{
    parse_session_record, session_record_json, AskGorkMode, AskGorkState, GrokAuthState,
    ASK_GORK_SESSION_FILE,
};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, GetWindowRect,
    RegisterClassW, SetForegroundWindow, SetWindowLongPtrW, CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA,
    HMENU, WM_CLOSE, WM_DESTROY, WM_NCDESTROY, WNDCLASSW, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
    WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
};

use crate::icon::apply_window_icons;
use crate::modal::place_ask_gork_popover;
use crate::titlebar::scale;
use crate::ui_assets::js_string;

const CLASS: windows::core::PCWSTR = w!("GorkAskGorkDropdown");
const DROPDOWN_WIDTH_DIP: i32 = 380;
const DROPDOWN_HEIGHT_DIP: i32 = 176;
const DROPDOWN_SESSION_HEIGHT_DIP: i32 = 500;

pub const WM_ASK_GORK_CLOSED: u32 = 0x800B;
pub const WM_ASK_GORK_SUBMIT: u32 = 0x800C;
pub const WM_ASK_GORK_SUMMARIZE: u32 = 0x800D;
pub const WM_ASK_GORK_SIGN_IN: u32 = 0x800E;
pub const WM_ASK_GORK_CONFIRM_SIGN_IN: u32 = 0x800F;
pub const WM_ASK_GORK_MODE_THIS_PAGE: u32 = 0x8010;
pub const WM_ASK_GORK_MODE_GENERAL: u32 = 0x8011;

pub const GROK_VIEW_TOP_DIP: i32 = 268;
pub const GROK_VIEW_INSET_DIP: i32 = 12;

pub struct AskGorkDropdown {
    pub hwnd: HWND,
}

struct DropdownState {
    parent: HWND,
    question: String,
}

impl AskGorkDropdown {
    pub fn open(
        parent: HWND,
        state: &AskGorkState,
        show_session: bool,
        chrome: gork_core_types::layout::ChromeLayout,
    ) -> Option<Self> {
        unsafe {
            register();
            let dpi = GetDpiForWindow(parent);
            let width = scale(DROPDOWN_WIDTH_DIP, dpi);
            let height = scale(
                if show_session {
                    DROPDOWN_SESSION_HEIGHT_DIP
                } else {
                    DROPDOWN_HEIGHT_DIP
                },
                dpi,
            );
            let mut parent_rect = RECT::default();
            let _ = GetWindowRect(parent, &mut parent_rect);
            let x = parent_rect.left + scale(226, dpi);
            let y = parent_rect.top + scale(72, dpi);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                CLASS,
                w!("Ask Gork"),
                WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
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
            apply_round(hwnd);
            let _ = SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                Box::into_raw(Box::new(DropdownState {
                    parent,
                    question: state.question.clone(),
                })) as isize,
            );
            place_ask_gork_popover(hwnd, parent, chrome);
            let _ = SetForegroundWindow(hwnd);
            Some(Self { hwnd })
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn question(&self) -> String {
        unsafe {
            let ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *mut DropdownState;
            if ptr.is_null() {
                String::new()
            } else {
                (*ptr).question.clone()
            }
        }
    }

    pub fn set_question(&self, question: String) {
        unsafe {
            let ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *mut DropdownState;
            if !ptr.is_null() {
                (*ptr).question = question;
            }
        }
    }

    pub fn refresh(&self, _state: &AskGorkState, show_session: bool) {
        unsafe {
            let dpi = GetDpiForWindow(self.hwnd);
            let width = scale(DROPDOWN_WIDTH_DIP, dpi);
            let height = scale(
                if show_session {
                    DROPDOWN_SESSION_HEIGHT_DIP
                } else {
                    DROPDOWN_HEIGHT_DIP
                },
                dpi,
            );
            let mut rect = RECT::default();
            let _ = GetWindowRect(self.hwnd, &mut rect);
            let _ = windows::Win32::UI::WindowsAndMessaging::MoveWindow(
                self.hwnd, rect.left, rect.top, width, height, true,
            );
        }
    }

    pub fn session_rect_px(&self) -> Option<(i32, i32, i32, i32)> {
        unsafe {
            let dpi = GetDpiForWindow(self.hwnd);
            let mut client = RECT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(self.hwnd, &mut client);
            let top = scale(GROK_VIEW_TOP_DIP, dpi);
            if client.bottom <= top + scale(40, dpi) {
                return None;
            }
            let inset = scale(GROK_VIEW_INSET_DIP, dpi);
            Some((
                inset,
                top,
                (client.right - inset * 2).max(1),
                (client.bottom - top - inset).max(1),
            ))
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

pub fn boot_script(state: &AskGorkState, dark: bool) -> String {
    let mode = match state.mode {
        AskGorkMode::General => "general",
        AskGorkMode::ThisPage => "this-page",
    };
    format!(
        "window.GORK_ASK={{dark:{dark},signedIn:{signed},mode:{mode},question:{question},status:{status},response:{response},selection:{selection}}};",
        dark = if dark { "true" } else { "false" },
        signed = if state.auth.is_signed_in() { "true" } else { "false" },
        mode = js_string(mode),
        question = js_string(&state.question),
        status = js_string(&state.status),
        response = js_string(&state.response),
        selection = js_string(state.selection.as_deref().unwrap_or("")),
    )
}

pub fn session_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join(ASK_GORK_SESSION_FILE)
}

pub fn load_auth(user_data_dir: &Path) -> GrokAuthState {
    let Ok(text) = fs::read_to_string(session_path(user_data_dir)) else {
        return GrokAuthState::SignedOut;
    };
    parse_session_record(&text).auth_state()
}

pub fn save_auth(user_data_dir: &Path, auth: GrokAuthState) {
    let _ = fs::create_dir_all(user_data_dir);
    let _ = fs::write(session_path(user_data_dir), session_record_json(auth));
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

unsafe fn apply_round(hwnd: HWND) {
    let pref = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        (&pref as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
        std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
    );
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CLOSE => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DropdownState;
            if !ptr.is_null() {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    (*ptr).parent,
                    WM_ASK_GORK_CLOSED,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
            LRESULT(0)
        }
        WM_DESTROY => LRESULT(0),
        WM_NCDESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DropdownState;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
                let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
