use std::fs;
use std::path::{Path, PathBuf};

use gork_core_types::ask_gork::{
    ask_gork_button_rects, parse_session_record, session_record_json, AskGorkState, GrokAuthState,
    ASK_GORK_SESSION_FILE,
};
use gork_core_types::uia::{control_id, AutomationId};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use windows::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{SetFocus, VK_ESCAPE, VK_RETURN};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow, GetDlgItem, GetWindowLongPtrW,
    GetWindowRect, RegisterClassW, SetForegroundWindow, SetWindowLongPtrW, ShowWindow, CS_HREDRAW,
    CS_VREDRAW, ES_AUTOHSCROLL, GWLP_USERDATA, GWLP_WNDPROC, HMENU, SW_HIDE, SW_SHOW, WINDOWPOS,
    WINDOW_EX_STYLE, WM_COMMAND, WM_DESTROY, WM_DRAWITEM, WM_GETOBJECT, WM_KEYDOWN, WM_PAINT,
    WM_WINDOWPOSCHANGING, WNDCLASSW, WNDPROC, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
    WS_EX_TOOLWINDOW, WS_POPUP, WS_TABSTOP, WS_VISIBLE,
};

use crate::icon::apply_window_icons;
use crate::modal::{
    apply_glass_window, clamp_popup_to_parent, glass_edit_fill, glass_fill, glass_text,
    paint_glass_card, place_ask_gork_popover,
};
use crate::theme::Theme;
use crate::titlebar::scale;
use crate::uia::handle_getobject;
use crate::winutil::{read_hwnd_text, set_hwnd_text};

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
    edit_proc: isize,
    bg_brush: windows::Win32::Graphics::Gdi::HBRUSH,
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
            let x = parent_rect.left + scale(24, dpi);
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
            apply_glass_window(
                hwnd,
                &Theme::system(70, gork_core_types::settings::GlassBackdrop::Acrylic),
            );
            let _ = SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                Box::into_raw(Box::new(DropdownState {
                    parent,
                    edit_proc: 0,
                    bg_brush: windows::Win32::Graphics::Gdi::CreateSolidBrush(glass_fill(
                        &Theme::system(70, gork_core_types::settings::GlassBackdrop::Acrylic),
                    )),
                })) as isize,
            );
            create_children(hwnd, dpi, width, height, state, show_session);
            crate::winutil::untheme_tree(hwnd);
            place_ask_gork_popover(hwnd, parent, chrome);
            let _ = SetForegroundWindow(hwnd);
            if let Ok(input) = GetDlgItem(hwnd, control_id::ASK_GORK_INPUT) {
                let _ = SetFocus(input);
            }
            Some(Self { hwnd })
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn question(&self) -> String {
        unsafe {
            GetDlgItem(self.hwnd, control_id::ASK_GORK_INPUT)
                .map(read_hwnd_text)
                .unwrap_or_default()
        }
    }

    pub fn refresh(&self, state: &AskGorkState, show_session: bool) {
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
            apply_state(self.hwnd, state, show_session);
            layout_children(self.hwnd, dpi, width, height, state, show_session);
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

unsafe fn create_children(
    hwnd: HWND,
    dpi: u32,
    width: i32,
    height: i32,
    state: &AskGorkState,
    show_session: bool,
) {
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        w!("Ask Gork"),
        WS_CHILD | WS_VISIBLE,
        scale(16, dpi),
        scale(12, dpi),
        width - scale(32, dpi),
        scale(22, dpi),
        hwnd,
        HMENU::default(),
        None,
        None,
    );
    create_button(hwnd, control_id::ASK_GORK_MODE_THIS_PAGE, "This Page");
    create_button(hwnd, control_id::ASK_GORK_MODE_GENERAL, "General");
    create_button(hwnd, control_id::ASK_GORK_SUMMARIZE, "Summarize Page");
    create_button(hwnd, control_id::ASK_GORK_SIGN_IN, "Sign in to Grok");
    create_button(hwnd, control_id::ASK_GORK_CONFIRM_SIGN_IN, "I've signed in");
    create_button(hwnd, control_id::ASK_GORK_SUBMIT, "Submit");
    let input = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("EDIT"),
        w!(""),
        crate::winutil::child_style(WS_TABSTOP.0 | ES_AUTOHSCROLL as u32),
        scale(16, dpi),
        scale(118, dpi),
        width - scale(32, dpi),
        scale(28, dpi),
        hwnd,
        crate::winutil::ctrl_id(control_id::ASK_GORK_INPUT),
        None,
        None,
    )
    .unwrap_or_default();
    if !input.0.is_null() {
        let prev = SetWindowLongPtrW(input, GWLP_WNDPROC, edit_proc as *const () as isize);
        if let Some(dropdown) = dropdown_state(hwnd) {
            dropdown.edit_proc = prev;
        }
        set_hwnd_text(input, &state.question);
    }
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        w!(""),
        WS_CHILD | WS_VISIBLE,
        scale(16, dpi),
        scale(152, dpi),
        width - scale(32, dpi),
        scale(64, dpi),
        hwnd,
        crate::winutil::ctrl_id(control_id::ASK_GORK_DROPDOWN),
        None,
        None,
    );
    apply_state(hwnd, state, show_session);
    layout_children(hwnd, dpi, width, height, state, show_session);
}

unsafe fn create_button(parent: HWND, id: i32, label: &str) {
    let wide = crate::winutil::wide(label);
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        windows::core::PCWSTR(wide.as_ptr()),
        crate::winutil::child_style(crate::pill_button::ownerdraw_push_style()),
        0,
        0,
        80,
        26,
        parent,
        crate::winutil::ctrl_id(id),
        None,
        None,
    );
}

unsafe fn apply_state(hwnd: HWND, state: &AskGorkState, show_session: bool) {
    if let Ok(status) = GetDlgItem(hwnd, control_id::ASK_GORK_DROPDOWN) {
        set_hwnd_text(status, &state.status);
    }
    let rects = ask_gork_button_rects(state.auth.is_signed_in(), state.mode, show_session);
    show_ctrl(
        hwnd,
        control_id::ASK_GORK_SUMMARIZE,
        rects.summarize.is_some(),
    );
    show_ctrl(hwnd, control_id::ASK_GORK_SIGN_IN, rects.sign_in.is_some());
    show_ctrl(
        hwnd,
        control_id::ASK_GORK_CONFIRM_SIGN_IN,
        rects.confirm_sign_in.is_some(),
    );
    show_ctrl(hwnd, control_id::ASK_GORK_SUBMIT, rects.submit.is_some());
}

unsafe fn layout_children(
    hwnd: HWND,
    dpi: u32,
    width: i32,
    _height: i32,
    state: &AskGorkState,
    show_session: bool,
) {
    place(
        hwnd,
        control_id::ASK_GORK_MODE_THIS_PAGE,
        16,
        42,
        120,
        28,
        dpi,
    );
    place(
        hwnd,
        control_id::ASK_GORK_MODE_GENERAL,
        144,
        42,
        120,
        28,
        dpi,
    );
    let rects = ask_gork_button_rects(state.auth.is_signed_in(), state.mode, show_session);
    if let Some(rect) = rects.summarize {
        place(
            hwnd,
            control_id::ASK_GORK_SUMMARIZE,
            rect.x,
            rect.y,
            rect.width,
            rect.height,
            dpi,
        );
    }
    if let Some(rect) = rects.sign_in {
        place(
            hwnd,
            control_id::ASK_GORK_SIGN_IN,
            rect.x,
            rect.y,
            rect.width,
            rect.height,
            dpi,
        );
    }
    if let Some(rect) = rects.confirm_sign_in {
        place(
            hwnd,
            control_id::ASK_GORK_CONFIRM_SIGN_IN,
            rect.x,
            rect.y,
            rect.width,
            rect.height,
            dpi,
        );
    }
    if let Some(rect) = rects.submit {
        place(
            hwnd,
            control_id::ASK_GORK_SUBMIT,
            width_dip(width, dpi) - 112,
            rect.y,
            rect.width,
            rect.height,
            dpi,
        );
    }
    if let Ok(input) = GetDlgItem(hwnd, control_id::ASK_GORK_INPUT) {
        let _ = windows::Win32::UI::WindowsAndMessaging::MoveWindow(
            input,
            scale(16, dpi),
            scale(118, dpi),
            width - scale(128, dpi),
            scale(28, dpi),
            true,
        );
    }
    if let Ok(status) = GetDlgItem(hwnd, control_id::ASK_GORK_DROPDOWN) {
        let _ = windows::Win32::UI::WindowsAndMessaging::MoveWindow(
            status,
            scale(16, dpi),
            scale(152, dpi),
            width - scale(32, dpi),
            scale(if show_session { 72 } else { 20 }, dpi),
            true,
        );
    }
}

fn width_dip(width_px: i32, dpi: u32) -> i32 {
    ((width_px as i64 * 96) / dpi.max(1) as i64) as i32
}

unsafe fn place(hwnd: HWND, id: i32, x: i32, y: i32, w: i32, h: i32, dpi: u32) {
    if let Ok(child) = GetDlgItem(hwnd, id) {
        let _ = windows::Win32::UI::WindowsAndMessaging::MoveWindow(
            child,
            scale(x, dpi),
            scale(y, dpi),
            scale(w, dpi),
            scale(h, dpi),
            true,
        );
    }
}

unsafe fn show_ctrl(hwnd: HWND, id: i32, visible: bool) {
    if let Ok(child) = GetDlgItem(hwnd, id) {
        let _ = ShowWindow(child, if visible { SW_SHOW } else { SW_HIDE });
    }
}

unsafe fn dropdown_state(hwnd: HWND) -> Option<&'static mut DropdownState> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DropdownState;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}

unsafe fn post_parent(hwnd: HWND, msg: u32) {
    if let Some(state) = dropdown_state(hwnd) {
        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
            state.parent,
            msg,
            WPARAM(0),
            LPARAM(0),
        );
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
            post_parent(parent, WM_ASK_GORK_CLOSED);
            return LRESULT(0);
        }
        if wparam.0 as u16 == VK_RETURN.0 {
            post_parent(parent, WM_ASK_GORK_SUBMIT);
            return LRESULT(0);
        }
    }
    let prev = dropdown_state(parent).map(|s| s.edit_proc).unwrap_or(0);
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
                AutomationId::AskGorkDropdown,
                "Ask Gork",
            ) {
                return result;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_ERASEBKGND => {
            let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut _);
            let mut client = windows::Win32::Foundation::RECT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client);
            let theme = Theme::system(70, gork_core_types::settings::GlassBackdrop::Acrylic);
            paint_glass_card(hdc, hwnd, &theme);
            let brush = windows::Win32::Graphics::Gdi::CreateSolidBrush(glass_fill(&theme));
            let _ = windows::Win32::Graphics::Gdi::FillRect(hdc, &client, brush);
            let _ = windows::Win32::Graphics::Gdi::DeleteObject(brush);
            LRESULT(1)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_CTLCOLORSTATIC
        | windows::Win32::UI::WindowsAndMessaging::WM_CTLCOLORBTN
        | windows::Win32::UI::WindowsAndMessaging::WM_CTLCOLOREDIT => {
            let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut _);
            let _ = windows::Win32::Graphics::Gdi::SetBkMode(
                hdc,
                windows::Win32::Graphics::Gdi::TRANSPARENT,
            );
            let theme = Theme::system(70, gork_core_types::settings::GlassBackdrop::Acrylic);
            let edit = msg == windows::Win32::UI::WindowsAndMessaging::WM_CTLCOLOREDIT;
            crate::winutil::apply_ctlcolor(
                hdc,
                glass_text(&theme),
                if edit {
                    glass_edit_fill(&theme)
                } else {
                    glass_fill(&theme)
                },
                edit,
            );
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DropdownState;
            if ptr.is_null() || (*ptr).bg_brush.0.is_null() {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            } else {
                LRESULT((*ptr).bg_brush.0 as isize)
            }
        }
        WM_WINDOWPOSCHANGING => {
            clamp_popup_to_parent(hwnd, lparam.0 as *mut WINDOWPOS);
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let theme = Theme::system(70, gork_core_types::settings::GlassBackdrop::Acrylic);
            paint_glass_card(hdc, hwnd, &theme);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_DRAWITEM => {
            let draw = &*(lparam.0 as *const DRAWITEMSTRUCT);
            let theme = Theme::system(70, gork_core_types::settings::GlassBackdrop::Acrylic);
            crate::pill_button::draw_pill_button(draw, glass_fill(&theme));
            LRESULT(1)
        }
        WM_KEYDOWN => {
            if wparam.0 as u16 == VK_ESCAPE.0 {
                post_parent(hwnd, WM_ASK_GORK_CLOSED);
                return LRESULT(0);
            }
            if wparam.0 as u16 == VK_RETURN.0 {
                post_parent(hwnd, WM_ASK_GORK_SUBMIT);
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            match id {
                control_id::ASK_GORK_SUBMIT => post_parent(hwnd, WM_ASK_GORK_SUBMIT),
                control_id::ASK_GORK_SUMMARIZE => post_parent(hwnd, WM_ASK_GORK_SUMMARIZE),
                control_id::ASK_GORK_SIGN_IN => post_parent(hwnd, WM_ASK_GORK_SIGN_IN),
                control_id::ASK_GORK_CONFIRM_SIGN_IN => {
                    post_parent(hwnd, WM_ASK_GORK_CONFIRM_SIGN_IN)
                }
                control_id::ASK_GORK_MODE_THIS_PAGE => {
                    post_parent(hwnd, WM_ASK_GORK_MODE_THIS_PAGE)
                }
                control_id::ASK_GORK_MODE_GENERAL => post_parent(hwnd, WM_ASK_GORK_MODE_GENERAL),
                _ => {}
            }
            LRESULT(0)
        }
        WM_DESTROY => LRESULT(0),
        windows::Win32::UI::WindowsAndMessaging::WM_NCDESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DropdownState;
            if !ptr.is_null() {
                if !(*ptr).bg_brush.0.is_null() {
                    let _ = windows::Win32::Graphics::Gdi::DeleteObject((*ptr).bg_brush);
                }
                drop(Box::from_raw(ptr));
                let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
