use std::fs;
use std::path::{Path, PathBuf};

use std::sync::Mutex;

use gork_adblock::{
    atomic_write, cached_list_path, load_rules, validate_list_url, AdblockProfile, CustomList,
    ShieldMode, DEFAULT_LIST_URL,
};
use gork_core_types::settings::{AppearanceMode, BrowserSettings};
use gork_passwords::{detect_apple_passwords, PasswordVault};
use gork_security::PermissionStore;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::IsWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, FindWindowW, GetClientRect, GetParent,
    GetWindow, GetWindowLongPtrW, GetWindowThreadProcessId, MoveWindow, PostMessageW,
    RegisterClassW, SetWindowLongPtrW, ShowWindow, CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, GW_CHILD,
    GW_HWNDNEXT, HMENU, SW_HIDE, SW_SHOW, WINDOWPOS, WM_CLOSE, WM_DESTROY, WM_KEYDOWN,
    WM_NCDESTROY, WM_SIZE, WM_WINDOWPOSCHANGING, WNDCLASSW, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
    WS_POPUP, WS_VISIBLE,
};

use crate::credentials::store_token;
use crate::http::{cancel_https_fetches, get_https_text, https_fetch_alive};
use crate::icon::apply_window_icons;
use crate::modal::{clamp_popup_to_parent, place_settings_modal};
use crate::ui_assets::{js_string, query_get};

const CLASS: windows::core::PCWSTR = w!("GorkSettingsWindow");

static PRIVATE_PROFILE: Mutex<Option<AdblockProfile>> = Mutex::new(None);

pub fn take_private_profile() -> Option<AdblockProfile> {
    PRIVATE_PROFILE.lock().ok().and_then(|mut slot| slot.take())
}

pub fn remember_private_profile(profile: AdblockProfile) {
    if let Ok(mut slot) = PRIVATE_PROFILE.lock() {
        *slot = Some(profile);
    }
}

pub const WM_ADBLOCK_UPDATED: u32 = 0x8007;
pub const WM_SETTINGS_SAVED: u32 = 0x8008;
pub const WM_PASSWORDS_VAULT_CLEARED: u32 = 0x8015;

pub struct SettingsWindow {
    pub hwnd: HWND,
}

struct SettingsState {
    user_data_dir: PathBuf,
    settings: BrowserSettings,
    private_window: bool,
}

impl SettingsWindow {
    pub fn open(
        parent: HWND,
        user_data_dir: PathBuf,
        settings: BrowserSettings,
        private_window: bool,
    ) -> Option<Self> {
        unsafe {
            register();
            hide_legacy_settings_windows(parent);
            let hwnd = CreateWindowExW(
                Default::default(),
                CLASS,
                w!("Gork Browser Settings"),
                WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                220,
                140,
                460,
                640,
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
                    private_window,
                })) as isize,
            );
            place_settings_modal(hwnd, parent);
            crate::modal::clip_round(hwnd, 14);
            fill_child_views(hwnd);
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

fn totp_live_label(user_data_dir: &Path) -> String {
    let Ok(vault) = PasswordVault::open(user_data_dir) else {
        return String::new();
    };
    let Some(entry) = vault.credential_at(0) else {
        return "No vault entries yet.".into();
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    match gork_core_types::totp_now(entry.totp_material(), now) {
        Some(code) => format!("TOTP {} · {}s remaining", code.code, code.remaining_secs),
        None => "Add an otpauth:// or Base32 secret to enable TOTP.".into(),
    }
}

fn permissions_json(store: &PermissionStore) -> String {
    let mut rows = Vec::new();
    for (origin, kinds) in &store.origins {
        for (kind, decision) in kinds {
            rows.push(format!(
                "{{origin:{},kind:{},decision:{}}}",
                js_string(origin),
                js_string(kind),
                js_string(&format!("{decision:?}").to_ascii_lowercase())
            ));
        }
    }
    format!("[{}]", rows.join(","))
}

pub fn boot_script(
    user_data_dir: &Path,
    settings: &BrowserSettings,
    dark: bool,
    permissions: &PermissionStore,
    profile: &AdblockProfile,
) -> String {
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
        "window.GORK_SETTINGS={{dark:{dark},adblock:{adblock},shield:{shield},siteOverrides:{siteOverrides},customLists:{customLists},customRules:{customRules},compact:{compact},httpsFirst:{httpsFirst},blockCookies:{blockCookies},blockPopups:{blockPopups},cookieExceptions:{cookieExceptions},permissions:{permissions},clarity:{clarity},theme:{theme},webhook:{webhook},token:{token},list:{list},ask:{ask},totpLive:{totpLive},status:{status}}};",
        dark = if dark { "true" } else { "false" },
        adblock = if settings.adblock_enabled { "true" } else { "false" },
        shield = js_string(if settings.shield_mode.trim().is_empty() {
            profile.global_mode.as_str()
        } else {
            settings.shield_mode.as_str()
        }),
        siteOverrides = js_string(
            &profile
                .site_overrides
                .iter()
                .map(|(host, mode)| format!("{host}={}", mode.as_str()))
                .collect::<Vec<_>>()
                .join("\n")
        ),
        customLists = js_string(
            &profile
                .custom_lists
                .iter()
                .map(|list| {
                    if list.enabled {
                        list.url.clone()
                    } else {
                        format!("#disabled {}", list.url)
                    }
                })
                .collect::<Vec<_>>()
                .join("\n")
        ),
        customRules = js_string(&profile.custom_rules),
        compact = if settings.compact_mode { "true" } else { "false" },
        httpsFirst = if settings.https_first { "true" } else { "false" },
        blockCookies = if settings.block_third_party_cookies { "true" } else { "false" },
        blockPopups = if settings.block_popups { "true" } else { "false" },
        cookieExceptions = js_string(&settings.third_party_cookie_exceptions.join("\n")),
        permissions = permissions_json(permissions),
        clarity = settings.glass_clarity,
        theme = js_string(theme),
        webhook = js_string(&settings.feedback_webhook_url),
        token = js_string(&settings.feedback_webhook_token),
        list = js_string(if settings.adblock_list_url.trim().is_empty() {
            DEFAULT_LIST_URL
        } else {
            settings.adblock_list_url.as_str()
        }),
        ask = js_string(&settings.ask_gork_endpoint),
        totpLive = js_string(&totp_live_label(user_data_dir)),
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
                state.settings.shield_mode = query_get(pairs, "shield").to_string();
                if state.settings.shield_mode.is_empty() {
                    state.settings.shield_mode = "Standard".into();
                }
                state.settings.adblock_enabled =
                    state.settings.shield_mode != "Off" && query_get(pairs, "adblock") != "0";
                let mut profile = if state.private_window {
                    PRIVATE_PROFILE
                        .lock()
                        .ok()
                        .and_then(|slot| slot.clone())
                        .unwrap_or_default()
                } else {
                    AdblockProfile::load(&state.user_data_dir)
                };
                profile.global_mode = ShieldMode::parse(&state.settings.shield_mode);
                profile.custom_rules = query_get(pairs, "customrules").to_string();
                profile.site_overrides.clear();
                for line in query_get(pairs, "siteoverrides").lines() {
                    let line = line.trim();
                    if line.is_empty() {
                        continue;
                    }
                    let (host, mode) = line.split_once('=').unwrap_or((line, "Off"));
                    profile.set_site_override(host, Some(ShieldMode::parse(mode)));
                }
                profile.custom_lists.clear();
                for line in query_get(pairs, "customlists").lines() {
                    let mut url = line.trim();
                    let mut enabled = true;
                    if let Some(rest) = url.strip_prefix("#disabled ") {
                        enabled = false;
                        url = rest.trim();
                    }
                    if url.is_empty() {
                        continue;
                    }
                    if validate_list_url(url).is_ok() {
                        profile.custom_lists.push(gork_adblock::CustomList {
                            url: url.to_string(),
                            enabled,
                        });
                    }
                }
                state.settings.compact_mode = query_get(pairs, "compact") == "1";
                state.settings.https_first = query_get(pairs, "httpsfirst") != "0";
                state.settings.block_third_party_cookies = query_get(pairs, "blockcookies") != "0";
                state.settings.block_popups = query_get(pairs, "blockpopups") != "0";
                state.settings.third_party_cookie_exceptions = query_get(pairs, "cookieex")
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .map(ToOwned::to_owned)
                    .collect();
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
                state.settings.ask_gork_endpoint = query_get(pairs, "ask").to_string();
                let totp = query_get(pairs, "totp");
                if !totp.trim().is_empty() {
                    if let Ok(mut vault) = PasswordVault::open(&state.user_data_dir) {
                        if vault.count() > 0 {
                            let _ = vault.set_totp_secret(0, totp);
                        }
                    }
                }
                store_token(&state.user_data_dir, &token);
                if state.private_window {
                    remember_private_profile(profile);
                } else {
                    let path = BrowserSettings::settings_path(&state.user_data_dir);
                    let _ = state.settings.save_to_path(&path);
                    let _ = profile.save(&state.user_data_dir);
                }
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
                if validate_list_url(&endpoint).is_err() {
                    return Some("refresh");
                }
                let dir = state.user_data_dir.clone();
                let private_window = state.private_window;
                let parent = GetParent(hwnd).unwrap_or_default();
                let parent_bits = parent.0 as isize;
                let fetch_url = endpoint.clone();
                std::thread::spawn(move || {
                    if let Ok(body) = get_https_text(&fetch_url) {
                        if !private_window && https_fetch_alive() {
                            let path = cached_list_path(&dir, &fetch_url);
                            let _ = AdblockProfile::cache_dir(&dir);
                            let _ = std::fs::create_dir_all(path.parent().unwrap_or(&dir));
                            let _ = atomic_write(&path, body.as_bytes());
                            let mut profile = AdblockProfile::load(&dir);
                            if !profile
                                .custom_lists
                                .iter()
                                .any(|item| item.url == fetch_url)
                            {
                                profile.custom_lists.push(CustomList {
                                    url: fetch_url.clone(),
                                    enabled: true,
                                });
                                let _ = profile.save(&dir);
                            }
                        }
                        let parent = HWND(parent_bits as *mut _);
                        if parent_bits != 0 && https_fetch_alive() && IsWindow(parent).as_bool() {
                            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                                parent,
                                WM_ADBLOCK_UPDATED,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    }
                });
                state.settings.adblock_list_url = endpoint;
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

unsafe fn fill_child_views(hwnd: HWND) {
    let mut client = RECT::default();
    let _ = GetClientRect(hwnd, &mut client);
    let width = client.right.max(1);
    let height = client.bottom.max(1);
    let mut child = GetWindow(hwnd, GW_CHILD).unwrap_or_default();
    while !child.0.is_null() {
        let _ = MoveWindow(child, 0, 0, width, height, true);
        child = GetWindow(child, GW_HWNDNEXT).unwrap_or_default();
    }
}

unsafe fn hide_legacy_settings_windows(parent: HWND) {
    let mut pid = 0u32;
    let _ = GetWindowThreadProcessId(parent, Some(&mut pid));
    for _ in 0..8 {
        let hwnd = FindWindowW(CLASS, None).unwrap_or_default();
        if hwnd.0.is_null() {
            break;
        }
        let mut other_pid = 0u32;
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut other_pid));
        if other_pid != pid {
            break;
        }
        let _ = ShowWindow(hwnd, SW_HIDE);
        let _ = DestroyWindow(hwnd);
    }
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
        WM_WINDOWPOSCHANGING => {
            clamp_popup_to_parent(hwnd, lparam.0 as *mut WINDOWPOS);
            LRESULT(0)
        }
        WM_SIZE => {
            fill_child_views(hwnd);
            LRESULT(0)
        }
        WM_KEYDOWN if wparam.0 as u16 == VK_ESCAPE.0 => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            cancel_https_fetches();
            LRESULT(0)
        }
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
