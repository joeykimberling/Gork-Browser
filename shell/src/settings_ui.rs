use std::fs;
use std::path::PathBuf;

use gork_adblock::{load_rules, save_rules, DEFAULT_LIST_URL};
use gork_core_types::settings::BrowserSettings;
use gork_core_types::uia::{control_id, AutomationId};
use gork_passwords::{detect_apple_passwords, PasswordVault};
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, EndPaint, FillRect,
    RoundRect, SelectObject, SetBkMode, SetTextColor, HBRUSH, HFONT, PAINTSTRUCT, PS_SOLID,
    TRANSPARENT,
};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Controls::{
    InitCommonControlsEx, DRAWITEMSTRUCT, ICC_BAR_CLASSES, INITCOMMONCONTROLSEX,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetParent, GetWindowLongPtrW, PostMessageW,
    RegisterClassW, SendMessageW, SetWindowLongPtrW, ShowWindow, BS_AUTOCHECKBOX, CS_HREDRAW,
    CS_VREDRAW, ES_AUTOHSCROLL, ES_PASSWORD, GWLP_USERDATA, HMENU, HTCAPTION, HTCLIENT, SW_SHOW,
    WINDOWPOS, WINDOW_EX_STYLE, WM_COMMAND, WM_CTLCOLORBTN, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC,
    WM_DESTROY, WM_DRAWITEM, WM_ERASEBKGND, WM_GETOBJECT, WM_HSCROLL, WM_LBUTTONDOWN, WM_NCDESTROY,
    WM_NCHITTEST, WM_PAINT, WM_SETFONT, WM_WINDOWPOSCHANGING, WNDCLASSW, WS_BORDER,
    WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_POPUP, WS_TABSTOP, WS_VISIBLE,
};

use crate::credentials::store_token;
use crate::http::get_text;
use crate::icon::apply_window_icons;
use crate::modal::{
    apply_glass_window, clamp_popup_to_parent, glass_edit_fill, glass_fill, glass_text,
    paint_glass_card, place_settings_modal,
};
use crate::theme::Theme;
use crate::uia::handle_getobject;
use crate::winutil::{read_hwnd_text, set_hwnd_text};

const CLASS: windows::core::PCWSTR = w!("GorkSettingsWindow");
const ID_URL: i32 = 1301;
const ID_TOKEN: i32 = 1302;
const ID_SAVE: i32 = 1303;
const ID_ABOUT: i32 = 1304;
const ID_APPEARANCE: i32 = 1305;
const TBS_AUTOTICKS: u32 = 0x0001;
const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const BST_CHECKED: usize = 1;

pub const WM_ADBLOCK_UPDATED: u32 = 0x8007;
pub const WM_SETTINGS_SAVED: u32 = 0x8008;
pub const WM_PASSWORDS_VAULT_CLEARED: u32 = 0x8015;

pub struct SettingsWindow {
    #[allow(dead_code)]
    pub hwnd: HWND,
}

struct SettingsState {
    user_data_dir: PathBuf,
    settings: BrowserSettings,
    theme: Theme,
    bg_brush: HBRUSH,
    edit_brush: HBRUSH,
    font: HFONT,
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
                WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                220,
                140,
                460,
                700,
                parent,
                HMENU::default(),
                None,
                None,
            )
            .ok()?;
            apply_window_icons(hwnd);
            let theme = Theme::resolve(
                settings.glass_clarity,
                settings.glass_backdrop,
                settings.appearance,
            );
            apply_glass_window(hwnd, &theme);
            let token = settings.feedback_webhook_token.clone();
            let url = settings.feedback_webhook_url.clone();
            let clarity = settings.glass_clarity;
            let adblock_enabled = settings.adblock_enabled;
            let adblock_url = if settings.adblock_list_url.trim().is_empty() {
                DEFAULT_LIST_URL.to_string()
            } else {
                settings.adblock_list_url.clone()
            };
            let rule_count = load_rules(&user_data_dir).len();
            let _ = SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                Box::into_raw(Box::new(SettingsState {
                    user_data_dir,
                    settings,
                    theme,
                    bg_brush: CreateSolidBrush(glass_fill(&theme)),
                    edit_brush: CreateSolidBrush(glass_edit_fill(&theme)),
                    font: HFONT::default(),
                })) as isize,
            );
            create_children(
                hwnd,
                &url,
                &token,
                clarity,
                adblock_enabled,
                &adblock_url,
                rule_count,
            );
            crate::winutil::untheme_tree(hwnd);
            place_settings_modal(hwnd, parent);
            layout_for_client(hwnd);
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

#[allow(clippy::too_many_arguments)]
unsafe fn create_children(
    hwnd: HWND,
    url: &str,
    token: &str,
    clarity: u8,
    adblock_enabled: bool,
    adblock_url: &str,
    rule_count: usize,
) {
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        w!("Zero Telemetry Active"),
        crate::winutil::child_style(0),
        28,
        18,
        180,
        22,
        hwnd,
        HMENU::default(),
        None,
        None,
    );
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        w!("Privacy  ·  Feedback webhook URL (local only)"),
        crate::winutil::child_style(0),
        16,
        64,
        412,
        20,
        hwnd,
        HMENU::default(),
        None,
        None,
    );
    let url_edit = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("EDIT"),
        w!(""),
        crate::winutil::child_style(WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32),
        16,
        88,
        412,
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
        124,
        412,
        20,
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
            WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32 | ES_PASSWORD as u32,
        ),
        16,
        148,
        412,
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
        w!("Appearance  ·  Glass Clarity  Clear ↔ Frosted"),
        crate::winutil::child_style(0),
        16,
        188,
        412,
        20,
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
        214,
        412,
        32,
        hwnd,
        crate::winutil::ctrl_id(control_id::GLASS_CLARITY),
        None,
        None,
    )
    .unwrap_or_default();
    let _ = SendMessageW(slider, 0x0406, WPARAM(1), LPARAM(100));
    let _ = SendMessageW(slider, 0x0405, WPARAM(1), LPARAM(clarity as isize));

    let appearance = {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
        if ptr.is_null() {
            gork_core_types::AppearanceMode::System
        } else {
            (*ptr).settings.appearance
        }
    };
    let appearance_label = format!("Appearance  ·  {}", appearance.label());
    let appearance_wide: Vec<u16> = appearance_label
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        windows::core::PCWSTR(appearance_wide.as_ptr()),
        crate::winutil::child_style(crate::pill_button::ownerdraw_push_style()),
        208,
        256,
        220,
        28,
        hwnd,
        crate::winutil::ctrl_id(ID_APPEARANCE),
        None,
        None,
    );

    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        w!("About Gork Browser"),
        crate::winutil::child_style(crate::pill_button::ownerdraw_push_style()),
        16,
        256,
        180,
        28,
        hwnd,
        crate::winutil::ctrl_id(ID_ABOUT),
        None,
        None,
    );

    let toggle = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        w!("Built-in Adblocker"),
        crate::winutil::child_style(WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32),
        16,
        304,
        412,
        24,
        hwnd,
        crate::winutil::ctrl_id(control_id::ADBLOCK_TOGGLE),
        None,
        None,
    )
    .unwrap_or_default();
    let _ = SendMessageW(
        toggle,
        BM_SETCHECK,
        WPARAM(if adblock_enabled { BST_CHECKED } else { 0 }),
        LPARAM(0),
    );

    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        w!("Adblock list URL (fetched only when you click Refresh)"),
        crate::winutil::child_style(0),
        16,
        336,
        412,
        20,
        hwnd,
        HMENU::default(),
        None,
        None,
    );
    let list_edit = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("EDIT"),
        w!(""),
        crate::winutil::child_style(WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32),
        16,
        360,
        412,
        26,
        hwnd,
        crate::winutil::ctrl_id(control_id::ADBLOCK_LIST_URL),
        None,
        None,
    )
    .unwrap_or_default();
    set_hwnd_text(list_edit, adblock_url);

    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        w!("Refresh Adblock List"),
        crate::winutil::child_style(crate::pill_button::ownerdraw_push_style()),
        16,
        396,
        180,
        28,
        hwnd,
        crate::winutil::ctrl_id(control_id::ADBLOCK_REFRESH),
        None,
        None,
    );

    let status = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        w!(""),
        crate::winutil::child_style(0),
        16,
        432,
        412,
        40,
        hwnd,
        crate::winutil::ctrl_id(control_id::ADBLOCK_STATUS),
        None,
        None,
    )
    .unwrap_or_default();
    set_hwnd_text(
        status,
        &format!("Local list loaded ({rule_count} domains). No network until Refresh."),
    );
    let font = apply_dialog_font(hwnd);
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
    if !ptr.is_null() {
        (*ptr).font = font;
    }

    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        w!("Save"),
        crate::winutil::child_style(crate::pill_button::ownerdraw_push_style()),
        312,
        648,
        116,
        32,
        hwnd,
        crate::winutil::ctrl_id(ID_SAVE),
        None,
        None,
    );

    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        w!("Passwords  ·  Apple Passwords"),
        crate::winutil::child_style(0),
        16,
        492,
        412,
        20,
        hwnd,
        HMENU::default(),
        None,
        None,
    );
    let pw_status = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        w!(""),
        crate::winutil::child_style(0),
        16,
        516,
        412,
        40,
        hwnd,
        crate::winutil::ctrl_id(control_id::PASSWORDS_STATUS),
        None,
        None,
    )
    .unwrap_or_default();
    set_hwnd_text(pw_status, &passwords_status_text(hwnd));

    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        w!("Import Apple Passwords CSV..."),
        crate::winutil::child_style(crate::pill_button::ownerdraw_push_style()),
        16,
        564,
        216,
        28,
        hwnd,
        crate::winutil::ctrl_id(control_id::PASSWORDS_IMPORT_CSV),
        None,
        None,
    );
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        w!("Clear Saved Passwords"),
        crate::winutil::child_style(crate::pill_button::ownerdraw_push_style()),
        244,
        564,
        200,
        28,
        hwnd,
        crate::winutil::ctrl_id(control_id::PASSWORDS_CLEAR),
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
        WM_ERASEBKGND => {
            let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut _);
            let mut client = windows::Win32::Foundation::RECT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client);
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
            if !ptr.is_null() {
                paint_glass_card(hdc, hwnd, &(*ptr).theme);
            } else {
                let brush = CreateSolidBrush(COLORREF(0x00FBF7F4));
                let _ = FillRect(hdc, &client, brush);
                let _ = DeleteObject(brush);
            }
            LRESULT(1)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut _);
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
            let _ = SetBkMode(hdc, TRANSPARENT);
            if ptr.is_null() {
                let _ = SetTextColor(hdc, crate::theme::rgb(0x18, 0x1C, 0x24));
                DefWindowProcW(hwnd, msg, wparam, lparam)
            } else {
                let _ = SetTextColor(hdc, glass_text(&(*ptr).theme));
                let _ = windows::Win32::Graphics::Gdi::SetBkColor(hdc, glass_fill(&(*ptr).theme));
                LRESULT((*ptr).bg_brush.0 as isize)
            }
        }
        WM_CTLCOLOREDIT => {
            let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut _);
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
            if ptr.is_null() {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            } else {
                let _ = SetBkMode(hdc, windows::Win32::Graphics::Gdi::OPAQUE);
                let _ = SetTextColor(hdc, glass_text(&(*ptr).theme));
                let _ =
                    windows::Win32::Graphics::Gdi::SetBkColor(hdc, glass_edit_fill(&(*ptr).theme));
                let _ = SetBkMode(hdc, windows::Win32::Graphics::Gdi::OPAQUE);
                LRESULT((*ptr).edit_brush.0 as isize)
            }
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
            let theme = if ptr.is_null() {
                Theme::system(70, gork_core_types::settings::GlassBackdrop::Acrylic)
            } else {
                (*ptr).theme
            };
            paint_glass_card(hdc, hwnd, &theme);
            let pill = RECT {
                left: 16,
                top: 16,
                right: 214,
                bottom: 42,
            };
            let fill = CreateSolidBrush(COLORREF(0x00E8F8EF));
            let pen = CreatePen(PS_SOLID, 1, COLORREF(0x006ACE10));
            let old_pen = SelectObject(hdc, pen);
            let old_brush = SelectObject(hdc, fill);
            let _ = RoundRect(hdc, pill.left, pill.top, pill.right, pill.bottom, 18, 18);
            let _ = SelectObject(hdc, old_brush);
            let _ = SelectObject(hdc, old_pen);
            let _ = DeleteObject(fill);
            let _ = DeleteObject(pen);
            let mut close = RECT {
                left: 420,
                top: 14,
                right: 444,
                bottom: 38,
            };
            let mut mark = crate::winutil::wide("×");
            if mark.last() == Some(&0) {
                mark.pop();
            }
            let _ = SetTextColor(hdc, glass_text(&theme));
            let _ = windows::Win32::Graphics::Gdi::DrawTextW(
                hdc,
                &mut mark,
                &mut close,
                windows::Win32::Graphics::Gdi::DT_CENTER
                    | windows::Win32::Graphics::Gdi::DT_VCENTER
                    | windows::Win32::Graphics::Gdi::DT_SINGLELINE,
            );
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_DRAWITEM => {
            let draw = &*(lparam.0 as *const DRAWITEMSTRUCT);
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
            let fill = if ptr.is_null() {
                crate::theme::rgb(0xF4, 0xF7, 0xFC)
            } else {
                glass_fill(&(*ptr).theme)
            };
            crate::pill_button::draw_pill_button(draw, fill);
            LRESULT(1)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            if (420..=444).contains(&x) && (14..=38).contains(&y) {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_WINDOWPOSCHANGING => {
            clamp_popup_to_parent(hwnd, lparam.0 as *mut WINDOWPOS);
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_SIZE => {
            layout_for_client(hwnd);
            LRESULT(0)
        }
        WM_NCHITTEST => {
            let hit = DefWindowProcW(hwnd, msg, wparam, lparam);
            if hit.0 == HTCLIENT as isize {
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let mut origin = RECT::default();
                let _ = windows::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut origin);
                if y - origin.top < 48 {
                    return LRESULT(HTCAPTION as isize);
                }
            }
            hit
        }
        WM_HSCROLL => LRESULT(0),
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            if id == ID_SAVE {
                save(hwnd);
                notify_parent(hwnd, WM_SETTINGS_SAVED);
                let _ = DestroyWindow(hwnd);
            } else if id == ID_APPEARANCE {
                cycle_appearance(hwnd);
            } else if id == ID_ABOUT {
                let _ = windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                    hwnd,
                    w!("Gork Browser\nZen-Slim Liquid Glass\nWebKit PORT=Win\nZero telemetry."),
                    w!("About Gork Browser"),
                    Default::default(),
                );
            } else if id == control_id::ADBLOCK_REFRESH {
                refresh_adblock(hwnd);
            } else if id == control_id::PASSWORDS_IMPORT_CSV {
                import_passwords_csv(hwnd);
            } else if id == control_id::PASSWORDS_CLEAR {
                clear_passwords(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => LRESULT(0),
        WM_NCDESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
            if !ptr.is_null() {
                if !(*ptr).bg_brush.0.is_null() {
                    let _ = DeleteObject((*ptr).bg_brush);
                }
                if !(*ptr).edit_brush.0.is_null() {
                    let _ = DeleteObject((*ptr).edit_brush);
                }
                if !(*ptr).font.0.is_null() {
                    let _ = DeleteObject((*ptr).font);
                }
                drop(Box::from_raw(ptr));
                let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn layout_for_client(hwnd: HWND) {
    let mut client = windows::Win32::Foundation::RECT::default();
    let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client);
    let rects = gork_core_types::settings_modal_button_rects(client.right, client.bottom);
    debug_assert!(!gork_core_types::settings_modal_buttons_overlap(rects));
    place_button(hwnd, ID_ABOUT, rects.about);
    place_button(hwnd, control_id::ADBLOCK_REFRESH, rects.refresh);
    place_button(hwnd, control_id::PASSWORDS_IMPORT_CSV, rects.import_csv);
    place_button(hwnd, control_id::PASSWORDS_CLEAR, rects.clear_passwords);
    place_button(hwnd, ID_SAVE, rects.save);
}

unsafe fn place_button(hwnd: HWND, id: i32, rect: gork_core_types::layout::ContentRect) {
    if let Ok(child) = windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, id) {
        let _ = windows::Win32::UI::WindowsAndMessaging::MoveWindow(
            child,
            rect.x,
            rect.y,
            rect.width.max(1),
            rect.height.max(1),
            true,
        );
    }
}

unsafe fn apply_dialog_font(hwnd: HWND) -> HFONT {
    let font: HFONT = CreateFontW(
        -15,
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        w!("Segoe UI Variable Text"),
    );
    let font = if font.0.is_null() {
        CreateFontW(-15, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, w!("Segoe UI"))
    } else {
        font
    };
    if font.0.is_null() {
        return font;
    }
    let _ = windows::Win32::UI::WindowsAndMessaging::EnumChildWindows(
        hwnd,
        Some(enum_set_font),
        LPARAM(font.0 as isize),
    );
    font
}

unsafe extern "system" fn enum_set_font(
    child: HWND,
    lparam: LPARAM,
) -> windows::Win32::Foundation::BOOL {
    let _ = SendMessageW(child, WM_SETFONT, WPARAM(lparam.0 as usize), LPARAM(1));
    true.into()
}

unsafe fn notify_parent(hwnd: HWND, msg: u32) {
    if let Ok(parent) = GetParent(hwnd) {
        if !parent.0.is_null() {
            let _ = PostMessageW(parent, msg, WPARAM(0), LPARAM(0));
        }
    }
}

unsafe fn set_status(hwnd: HWND, text: &str) {
    if let Ok(status) =
        windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, control_id::ADBLOCK_STATUS)
    {
        set_hwnd_text(status, text);
    }
}

unsafe fn refresh_adblock(hwnd: HWND) {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
    if ptr.is_null() {
        return;
    }
    let state = &mut *ptr;
    let url =
        windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, control_id::ADBLOCK_LIST_URL)
            .map(read_hwnd_text)
            .unwrap_or_default();
    let endpoint = if url.trim().is_empty() {
        DEFAULT_LIST_URL.to_string()
    } else {
        url.trim().to_string()
    };
    set_status(hwnd, "Refreshing adblock list…");
    match get_text(&endpoint) {
        Ok(body) => match save_rules(&state.user_data_dir, &body) {
            Ok(()) => {
                let count = load_rules(&state.user_data_dir).len();
                state.settings.adblock_list_url = endpoint;
                set_status(
                    hwnd,
                    &format!("Refreshed {count} domains and saved locally."),
                );
                notify_parent(hwnd, WM_ADBLOCK_UPDATED);
            }
            Err(err) => set_status(hwnd, &format!("Refresh failed: {err}")),
        },
        Err(err) => set_status(hwnd, &format!("Refresh failed: {err}")),
    }
}

unsafe fn cycle_appearance(hwnd: HWND) {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
    if ptr.is_null() {
        return;
    }
    let state = &mut *ptr;
    state.settings.appearance = state.settings.appearance.cycle();
    state.theme = Theme::resolve(
        state.settings.glass_clarity,
        state.settings.glass_backdrop,
        state.settings.appearance,
    );
    if let Ok(button) = windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, ID_APPEARANCE) {
        let label = format!("Appearance  ·  {}", state.settings.appearance.label());
        set_hwnd_text(button, &label);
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
    let pos = SendMessageW(slider, 0x0400, WPARAM(0), LPARAM(0)).0 as u8;
    let toggle =
        windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, control_id::ADBLOCK_TOGGLE)
            .unwrap_or_default();
    let checked = SendMessageW(toggle, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 as usize == BST_CHECKED;
    let list_url =
        windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, control_id::ADBLOCK_LIST_URL)
            .map(read_hwnd_text)
            .unwrap_or_default();
    state.settings.feedback_webhook_url = url;
    state.settings.feedback_webhook_token = token.clone();
    state.settings.glass_clarity = pos.min(100);
    state.settings.adblock_enabled = checked;
    state.settings.adblock_list_url = list_url;
    store_token(&state.user_data_dir, &token);
    let path = BrowserSettings::settings_path(&state.user_data_dir);
    let _ = state.settings.save_to_path(&path);
}

unsafe fn passwords_status_text(hwnd: HWND) -> String {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
    if ptr.is_null() {
        return "Apple Passwords status unavailable.".into();
    }
    let state = &*ptr;
    let apple = detect_apple_passwords();
    let count = PasswordVault::open(&state.user_data_dir)
        .map(|vault| vault.count())
        .unwrap_or(0);
    format!("{} · {count} imported vault entries", apple.label())
}

unsafe fn set_passwords_status(hwnd: HWND) {
    if let Ok(status) =
        windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, control_id::PASSWORDS_STATUS)
    {
        set_hwnd_text(status, &passwords_status_text(hwnd));
    }
}

unsafe fn import_passwords_csv(hwnd: HWND) {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
    if ptr.is_null() {
        return;
    }
    let state = &*ptr;
    let Some(path) = pick_csv_file(hwnd) else {
        return;
    };
    let Ok(csv) = fs::read_to_string(&path) else {
        set_passwords_status_message(hwnd, "Could not read the selected CSV file.");
        return;
    };
    match PasswordVault::open(&state.user_data_dir) {
        Ok(mut vault) => match vault.import_csv(&csv) {
            Ok(_) => {
                set_passwords_status(hwnd);
                notify_parent(hwnd, WM_PASSWORDS_VAULT_CLEARED);
            }
            Err(err) => set_passwords_status_message(hwnd, &format!("Import failed: {err}")),
        },
        Err(err) => set_passwords_status_message(hwnd, &format!("Vault error: {err}")),
    }
}

unsafe fn clear_passwords(hwnd: HWND) {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
    if ptr.is_null() {
        return;
    }
    let state = &*ptr;
    match PasswordVault::remove_vault_file(&state.user_data_dir) {
        Ok(()) => {
            set_passwords_status(hwnd);
            notify_parent(hwnd, WM_PASSWORDS_VAULT_CLEARED);
        }
        Err(err) => set_passwords_status_message(hwnd, &format!("Clear failed: {err}")),
    }
}

unsafe fn set_passwords_status_message(hwnd: HWND, text: &str) {
    if let Ok(status) =
        windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, control_id::PASSWORDS_STATUS)
    {
        set_hwnd_text(status, text);
    }
}

unsafe fn pick_csv_file(hwnd: HWND) -> Option<PathBuf> {
    let mut file = vec![0u16; 1024];
    let mut filter: Vec<u16> = "CSV files (*.csv)\0*.csv\0All files (*.*)\0*.*\0\0"
        .encode_utf16()
        .collect();
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: windows::core::PCWSTR(filter.as_mut_ptr()),
        lpstrFile: windows::core::PWSTR(file.as_mut_ptr()),
        nMaxFile: file.len() as u32,
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY,
        ..Default::default()
    };
    if !GetOpenFileNameW(&mut ofn).as_bool() {
        return None;
    }
    let len = file.iter().position(|c| *c == 0).unwrap_or(file.len());
    let path = String::from_utf16_lossy(&file[..len]);
    if path.is_empty() {
        None
    } else {
        Some(PathBuf::from(path))
    }
}
