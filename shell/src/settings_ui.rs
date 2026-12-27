use std::fs;
use std::path::PathBuf;

use gork_adblock::{load_rules, save_rules, DEFAULT_LIST_URL};
use gork_core_types::settings::BrowserSettings;
use gork_core_types::uia::{control_id, AutomationId};
use gork_passwords::{detect_apple_passwords, PasswordVault};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Controls::{InitCommonControlsEx, ICC_BAR_CLASSES, INITCOMMONCONTROLSEX};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetParent, GetWindowLongPtrW, PostMessageW,
    RegisterClassW, SendMessageW, SetWindowLongPtrW, ShowWindow, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON,
    CS_HREDRAW, CS_VREDRAW, ES_AUTOHSCROLL, ES_PASSWORD, GWLP_USERDATA, HMENU, SW_SHOW,
    WINDOW_EX_STYLE, WM_COMMAND, WM_DESTROY, WM_GETOBJECT, WM_HSCROLL, WM_PAINT, WNDCLASSW,
    WS_BORDER, WS_CAPTION, WS_CLIPCHILDREN, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

use crate::credentials::store_token;
use crate::http::get_text;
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
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_VISIBLE | WS_CLIPCHILDREN,
                220,
                140,
                480,
                780,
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
    let _ = SendMessageW(slider, 0x0406, WPARAM(1), LPARAM(100));
    let _ = SendMessageW(slider, 0x0405, WPARAM(1), LPARAM(clarity as isize));

    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        w!("About Gork Browser"),
        crate::winutil::child_style(WS_TABSTOP.0),
        16,
        240,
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
        284,
        220,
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
        316,
        430,
        18,
        hwnd,
        HMENU::default(),
        None,
        None,
    );
    let list_edit = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("EDIT"),
        w!(""),
        crate::winutil::child_style((WS_BORDER | WS_TABSTOP).0 | ES_AUTOHSCROLL as u32),
        16,
        336,
        430,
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
        crate::winutil::child_style(WS_TABSTOP.0),
        16,
        372,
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
        408,
        430,
        36,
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

    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        w!("Save"),
        crate::winutil::child_style(WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32),
        330,
        690,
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
        w!("Apple Passwords"),
        crate::winutil::child_style(0),
        16,
        456,
        430,
        18,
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
        476,
        430,
        36,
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
        crate::winutil::child_style(WS_TABSTOP.0),
        16,
        518,
        240,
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
        crate::winutil::child_style(WS_TABSTOP.0),
        264,
        518,
        182,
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
                notify_parent(hwnd, WM_SETTINGS_SAVED);
                let _ = DestroyWindow(hwnd);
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
