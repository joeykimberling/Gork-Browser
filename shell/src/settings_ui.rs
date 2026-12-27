use std::fs;
use std::path::{Path, PathBuf};

use gork_adblock::{load_rules, save_rules, DEFAULT_LIST_URL};
use gork_core_types::settings::{AppearanceMode, BrowserSettings};
use gork_passwords::{detect_apple_passwords, PasswordVault};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetParent, GetWindowLongPtrW, PostMessageW,
    RegisterClassW, SetWindowLongPtrW, ShowWindow, CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, HMENU,
    SW_SHOW, WM_CLOSE, WM_DESTROY, WM_NCDESTROY, WNDCLASSW, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
    WS_POPUP, WS_VISIBLE,
};

use crate::credentials::store_token;
use crate::http::get_text;
use crate::icon::apply_window_icons;
use crate::modal::place_settings_modal;
use crate::ui_assets::{js_string, query_get};

const CLASS: windows::core::PCWSTR = w!("GorkSettingsWindow");

pub const WM_ADBLOCK_UPDATED: u32 = 0x8007;
pub const WM_SETTINGS_SAVED: u32 = 0x8008;
pub const WM_PASSWORDS_VAULT_CLEARED: u32 = 0x8015;

pub struct SettingsWindow {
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
            let hwnd = CreateWindowExW(
                Default::default(),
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
            apply_round(hwnd);
            let _ = SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                Box::into_raw(Box::new(SettingsState {
                    user_data_dir,
                    settings,
                })) as isize,
            );
            place_settings_modal(hwnd, parent);
            let _ = ShowWindow(hwnd, SW_SHOW);
            Some(Self { hwnd })
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn close(&self) {
        unsafe {
            if !self.hwnd.0.is_null() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

pub fn boot_script(user_data_dir: &Path, settings: &BrowserSettings, dark: bool) -> String {
    let apple = detect_apple_passwords();
    let count = PasswordVault::open(user_data_dir)
        .map(|vault| vault.count())
        .unwrap_or(0);
    let rules = load_rules(user_data_dir).len();
    let theme = match settings.appearance {
        AppearanceMode::System => "system",
        AppearanceMode::Dark => "dark",
        AppearanceMode::Light => "light",
    };
    format!(
        "window.GORK_SETTINGS={{dark:{dark},adblock:{adblock},clarity:{clarity},theme:{theme},webhook:{webhook},token:{token},list:{list},status:{status}}};",
        dark = if dark { "true" } else { "false" },
        adblock = if settings.adblock_enabled { "true" } else { "false" },
        clarity = settings.glass_clarity,
        theme = js_string(theme),
        webhook = js_string(&settings.feedback_webhook_url),
        token = js_string(&settings.feedback_webhook_token),
        list = js_string(if settings.adblock_list_url.trim().is_empty() {
            DEFAULT_LIST_URL
        } else {
            settings.adblock_list_url.as_str()
        }),
        status = js_string(&format!(
            "Local list loaded ({rules} domains). {} · {count} imported vault entries",
            apple.label()
        )),
    )
}

pub fn handle_action(hwnd: HWND, action: &str, pairs: &[(String, String)]) -> Option<&'static str> {
    unsafe {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
        if ptr.is_null() {
            return None;
        }
        let state = &mut *ptr;
        match action {
            "close" => {
                let _ = DestroyWindow(hwnd);
                None
            }
            "save" => {
                state.settings.adblock_enabled = query_get(pairs, "adblock") != "0";
                state.settings.glass_clarity = query_get(pairs, "clarity").parse().unwrap_or(70);
                state.settings.appearance = match query_get(pairs, "theme") {
                    "dark" => AppearanceMode::Dark,
                    "light" => AppearanceMode::Light,
                    _ => AppearanceMode::System,
                };
                state.settings.feedback_webhook_url = query_get(pairs, "webhook").to_string();
                let token = query_get(pairs, "token").to_string();
                state.settings.feedback_webhook_token = token.clone();
                state.settings.adblock_list_url = query_get(pairs, "list").to_string();
                store_token(&state.user_data_dir, &token);
                let path = BrowserSettings::settings_path(&state.user_data_dir);
                let _ = state.settings.save_to_path(&path);
                notify_parent(hwnd, WM_SETTINGS_SAVED);
                let _ = DestroyWindow(hwnd);
                None
            }
            "refresh" => {
                let list = query_get(pairs, "list");
                let endpoint = if list.trim().is_empty() {
                    DEFAULT_LIST_URL.to_string()
                } else {
                    list.trim().to_string()
                };
                if let Ok(body) = get_text(&endpoint) {
                    let _ = save_rules(&state.user_data_dir, &body);
                    state.settings.adblock_list_url = endpoint;
                    notify_parent(hwnd, WM_ADBLOCK_UPDATED);
                }
                Some("refresh")
            }
            "import" => {
                if let Some(path) = pick_csv_file(hwnd) {
                    if let Ok(csv) = fs::read_to_string(&path) {
                        if let Ok(mut vault) = PasswordVault::open(&state.user_data_dir) {
                            let _ = vault.import_csv(&csv);
                            notify_parent(hwnd, WM_PASSWORDS_VAULT_CLEARED);
                        }
                    }
                }
                Some("import")
            }
            "clear" => {
                let _ = PasswordVault::remove_vault_file(&state.user_data_dir);
                notify_parent(hwnd, WM_PASSWORDS_VAULT_CLEARED);
                Some("clear")
            }
            _ => None,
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

unsafe fn apply_round(hwnd: HWND) {
    let pref = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        (&pref as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
        std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
    );
}

unsafe fn notify_parent(hwnd: HWND, msg: u32) {
    if let Ok(parent) = GetParent(hwnd) {
        if !parent.0.is_null() {
            let _ = PostMessageW(parent, msg, WPARAM(0), LPARAM(0));
        }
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

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => LRESULT(0),
        WM_NCDESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
                let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
