use gork_core_types::uia::AutomationId;
use gork_core_types::{resolve_omnibar, BrowserSession};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW, RegisterClassW,
    SetForegroundWindow, SetWindowLongPtrW, ShowWindow, CS_HREDRAW, CS_VREDRAW, ES_AUTOHSCROLL,
    GWLP_USERDATA, HMENU, SW_SHOW, WINDOW_EX_STYLE, WM_ACTIVATE, WM_DESTROY, WM_GETOBJECT,
    WM_KEYDOWN, WM_KILLFOCUS, WNDCLASSW, WS_BORDER, WS_EX_TOOLWINDOW, WS_POPUP, WS_TABSTOP,
    WS_VISIBLE,
};

use crate::icon::apply_window_icons;
use crate::titlebar::apply_round_corners;
use crate::uia::handle_getobject;
use crate::winutil::{read_hwnd_text, set_hwnd_text};

const CLASS: windows::core::PCWSTR = w!("GorkFloatingOmnibar");
const ID_INPUT: i32 = 1401;
const ID_MATCHES: i32 = 1402;

pub struct OmnibarModal {
    pub hwnd: HWND,
}

struct ModalState {
    parent: HWND,
}

impl OmnibarModal {
    pub fn open(parent: HWND, current: &str, session: &BrowserSession) -> Option<Self> {
        unsafe {
            register();
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                CLASS,
                w!("Kagi"),
                WS_POPUP | WS_VISIBLE | WS_BORDER,
                200,
                120,
                540,
                280,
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
                Box::into_raw(Box::new(ModalState { parent })) as isize,
            );
            let input = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("EDIT"),
                w!(""),
                crate::winutil::child_style((WS_BORDER | WS_TABSTOP).0 | ES_AUTOHSCROLL as u32),
                16,
                16,
                508,
                32,
                hwnd,
                crate::winutil::ctrl_id(ID_INPUT),
                None,
                None,
            )
            .ok()?;
            set_hwnd_text(input, current);
            let matches = local_matches(session, current);
            let _ = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                windows::core::PCWSTR(crate::winutil::wide(&matches).as_ptr()),
                crate::winutil::child_style(0),
                16,
                60,
                508,
                200,
                hwnd,
                crate::winutil::ctrl_id(ID_MATCHES),
                None,
                None,
            );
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

fn local_matches(session: &BrowserSession, query: &str) -> String {
    let mut lines = Vec::new();
    let resolved = resolve_omnibar(query);
    if let Some(url) = resolved.target_url() {
        lines.push(format!("Go  {url}"));
    }
    for tab in &session.tabs {
        if query.is_empty()
            || tab
                .title
                .to_ascii_lowercase()
                .contains(&query.to_ascii_lowercase())
            || tab
                .url
                .to_ascii_lowercase()
                .contains(&query.to_ascii_lowercase())
        {
            lines.push(format!("Tab  {} — {}", tab.title, tab.url));
        }
    }
    if query.starts_with('!') {
        lines.push("Kagi Bang".into());
    }
    lines.join("\n")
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
        WM_GETOBJECT => {
            if let Some(result) = handle_getobject(
                hwnd,
                wparam,
                lparam,
                AutomationId::FloatingOmnibarModal,
                "Kagi omnibar",
            ) {
                return result;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_KEYDOWN => {
            if wparam.0 as u16 == VK_ESCAPE.0 {
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            if wparam.0 as u16 == 0x0D {
                commit(hwnd);
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) == 0 {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_KILLFOCUS => DefWindowProcW(hwnd, msg, wparam, lparam),
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ModalState;
            if !ptr.is_null() {
                let parent = (*ptr).parent;
                drop(Box::from_raw(ptr));
                let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    parent,
                    WM_OMNIBAR_CLOSED,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub const WM_OMNIBAR_CLOSED: u32 = 0x8001;
pub const WM_OMNIBAR_NAVIGATE: u32 = 0x8002;

unsafe fn commit(hwnd: HWND) {
    let input =
        windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, ID_INPUT).unwrap_or_default();
    let text = read_hwnd_text(input);
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ModalState;
    if ptr.is_null() {
        return;
    }
    let parent = (*ptr).parent;
    if let Some(url) = resolve_omnibar(&text).target_url() {
        let wide = crate::winutil::wide(url);
        // Stash URL on the parent via window text of a hidden approach: send as lparam pointer
        // is unsafe across destroy. Copy into parent USERDATA path by posting WM_APP.
        let atom = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).ok();
        let _ = atom;
        let boxed = Box::into_raw(Box::new(url.to_string()));
        let _ = windows::Win32::UI::WindowsAndMessaging::SendMessageW(
            parent,
            WM_OMNIBAR_NAVIGATE,
            WPARAM(0),
            LPARAM(boxed as isize),
        );
        let _ = wide;
    }
    let _ = DestroyWindow(hwnd);
}
