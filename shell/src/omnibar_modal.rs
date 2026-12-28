use gork_core_types::layout::FLOATING_OMNIBAR_WIDTH_DIP;
use gork_core_types::uia::AutomationId;
use gork_core_types::{
    resolve_omnibar, suggest, AutocompleteSuggestion, BookmarkStore, BrowserSession, HistoryStore,
};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_ESCAPE, VK_RETURN, VK_UP};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowLongPtrW,
    GetWindowRect, RegisterClassW, SetForegroundWindow, SetWindowLongPtrW, ShowWindow, CS_HREDRAW,
    CS_VREDRAW, ES_AUTOHSCROLL, GWLP_USERDATA, GWLP_WNDPROC, HMENU, SW_SHOW, WINDOW_EX_STYLE,
    WM_ACTIVATE, WM_COMMAND, WM_DESTROY, WM_GETOBJECT, WM_KEYDOWN, WM_KILLFOCUS, WNDCLASSW,
    WNDPROC, WS_BORDER, WS_EX_TOOLWINDOW, WS_POPUP, WS_TABSTOP, WS_VISIBLE,
};

use crate::icon::apply_window_icons;
use crate::titlebar::{apply_round_corners, scale};
use crate::uia::handle_getobject;
use crate::winutil::{read_hwnd_text, set_hwnd_text};

const CLASS: windows::core::PCWSTR = w!("GorkFloatingOmnibar");
const ID_INPUT: i32 = 1401;
const ID_MATCHES: i32 = 1402;
const MODAL_HEIGHT_DIP: i32 = 280;

pub struct OmnibarModal {
    pub hwnd: HWND,
}

struct ModalState {
    parent: HWND,
    edit_proc: isize,
    items: Vec<AutocompleteSuggestion>,
    selected: usize,
    explicit: bool,
    session: BrowserSession,
    history: HistoryStore,
    bookmarks: BookmarkStore,
}

impl OmnibarModal {
    pub fn open(
        parent: HWND,
        current: &str,
        session: &BrowserSession,
        history: &HistoryStore,
        bookmarks: &BookmarkStore,
    ) -> Option<Self> {
        unsafe {
            register();
            let dpi = GetDpiForWindow(parent);
            let width = scale(FLOATING_OMNIBAR_WIDTH_DIP, dpi);
            let height = scale(MODAL_HEIGHT_DIP, dpi);
            let mut parent_rect = RECT::default();
            let _ = GetWindowRect(parent, &mut parent_rect);
            let x = parent_rect.left + ((parent_rect.right - parent_rect.left) - width) / 2;
            let y = parent_rect.top + ((parent_rect.bottom - parent_rect.top) - height) / 3;
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                CLASS,
                w!("Kagi"),
                WS_POPUP | WS_VISIBLE | WS_BORDER,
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
            apply_round_corners(hwnd);
            let _ = SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                Box::into_raw(Box::new(ModalState {
                    parent,
                    edit_proc: 0,
                    items: suggest(current, session, history, bookmarks),
                    selected: 0,
                    explicit: false,
                    session: session.clone(),
                    history: history.clone(),
                    bookmarks: bookmarks.clone(),
                })) as isize,
            );
            let input = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("EDIT"),
                w!(""),
                crate::winutil::child_style((WS_BORDER | WS_TABSTOP).0 | ES_AUTOHSCROLL as u32),
                scale(16, dpi),
                scale(16, dpi),
                width - scale(32, dpi),
                scale(32, dpi),
                hwnd,
                crate::winutil::ctrl_id(ID_INPUT),
                None,
                None,
            )
            .ok()?;
            set_hwnd_text(input, current);
            let prev = SetWindowLongPtrW(input, GWLP_WNDPROC, edit_proc as *const () as isize);
            if let Some(state) = modal_state(hwnd) {
                state.edit_proc = prev;
            }
            let matches = local_matches(session, current, history, bookmarks);
            let _ = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                windows::core::PCWSTR(crate::winutil::wide(&matches).as_ptr()),
                crate::winutil::child_style(0),
                scale(16, dpi),
                scale(60, dpi),
                width - scale(32, dpi),
                height - scale(76, dpi),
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

fn local_matches(
    session: &BrowserSession,
    query: &str,
    history: &HistoryStore,
    bookmarks: &BookmarkStore,
) -> String {
    let items = suggest(query, session, history, bookmarks);
    if items.is_empty() {
        let resolved = resolve_omnibar(query);
        return resolved
            .target_url()
            .map(|url| format!("Go  {url}"))
            .unwrap_or_default();
    }
    items
        .iter()
        .enumerate()
        .map(|(i, item)| format!("{}. {}  {}", i + 1, item.title, item.subtitle))
        .collect::<Vec<_>>()
        .join("\n")
}

unsafe fn refresh_from_edit(hwnd: HWND) {
    let input =
        windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, ID_INPUT).unwrap_or_default();
    let query = read_hwnd_text(input);
    if let Some(state) = modal_state(hwnd) {
        state.items = suggest(&query, &state.session, &state.history, &state.bookmarks);
        state.selected = 0;
        state.explicit = false;
    }
    refresh_matches(hwnd);
}

unsafe fn refresh_matches(hwnd: HWND) {
    let input =
        windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, ID_INPUT).unwrap_or_default();
    let query = read_hwnd_text(input);
    let text = if let Some(state) = modal_state(hwnd) {
        if state.items.is_empty() {
            resolve_omnibar(&query)
                .target_url()
                .map(|url| format!("Go  {url}"))
                .unwrap_or_default()
        } else {
            state
                .items
                .iter()
                .enumerate()
                .map(|(i, item)| {
                    let mark = if state.explicit && i == state.selected {
                        ">"
                    } else {
                        " "
                    };
                    format!("{mark}{}. {}  {}", i + 1, item.title, item.subtitle)
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
    } else {
        String::new()
    };
    if let Ok(label) = windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, ID_MATCHES) {
        set_hwnd_text(label, &text);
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

unsafe fn modal_state(hwnd: HWND) -> Option<&'static mut ModalState> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ModalState;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}

unsafe extern "system" fn edit_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let parent = windows::Win32::UI::WindowsAndMessaging::GetParent(hwnd).unwrap_or_default();
    if msg == WM_KEYDOWN {
        if wparam.0 as u16 == VK_ESCAPE.0 {
            let _ = DestroyWindow(parent);
            return LRESULT(0);
        }
        if wparam.0 as u16 == VK_RETURN.0 {
            commit(parent);
            return LRESULT(0);
        }
        if wparam.0 as u16 == VK_DOWN.0 || wparam.0 as u16 == VK_UP.0 {
            if let Some(state) = modal_state(parent) {
                if !state.items.is_empty() {
                    let delta = if wparam.0 as u16 == VK_DOWN.0 { 1 } else { -1 };
                    let len = state.items.len() as isize;
                    state.selected = (state.selected as isize + delta).rem_euclid(len) as usize;
                    state.explicit = true;
                    refresh_matches(parent);
                }
            }
            return LRESULT(0);
        }
    }
    let prev = modal_state(parent).map(|s| s.edit_proc).unwrap_or(0);
    if prev != 0 {
        let proc: WNDPROC = std::mem::transmute(prev);
        CallWindowProcW(proc, hwnd, msg, wparam, lparam)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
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
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            let notify = ((wparam.0 >> 16) & 0xFFFF) as u16;
            if id == ID_INPUT && notify == 0x0300 {
                refresh_from_edit(hwnd);
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if wparam.0 as u16 == VK_ESCAPE.0 {
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            if wparam.0 as u16 == VK_RETURN.0 {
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
    let chosen = modal_state(hwnd).and_then(|state| {
        if state.explicit {
            state.items.get(state.selected).map(|item| item.url.clone())
        } else {
            None
        }
    });
    let url = chosen.or_else(|| resolve_omnibar(&text).target_url().map(str::to_string));
    if let Some(url) = url {
        let boxed = Box::into_raw(Box::new(url));
        let _ = windows::Win32::UI::WindowsAndMessaging::SendMessageW(
            parent,
            WM_OMNIBAR_NAVIGATE,
            WPARAM(0),
            LPARAM(boxed as isize),
        );
    }
    let _ = DestroyWindow(hwnd);
}
