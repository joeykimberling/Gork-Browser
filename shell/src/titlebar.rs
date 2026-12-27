use gork_core_types::layout::{
    rect_contains, ChromeLayout, WindowMetrics, CAPTION_BUTTON_HEIGHT_DIP,
    SIDEBAR_BRAND_HEIGHT_DIP, SIDEBAR_BRAND_TOP_PAD_DIP, VIEWPORT_HEADER_DIP,
};
use gork_core_types::settings::GlassBackdrop;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmIsCompositionEnabled, DwmSetWindowAttribute,
    DWMSBT_TABBEDWINDOW, DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DWM_SYSTEMBACKDROP_TYPE, DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, ScreenToClient, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Registry::{
    RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, IsZoomed, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTCLOSE,
    HTLEFT, HTMAXBUTTON, HTMINBUTTON, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT,
};

const WCA_ACCENT_POLICY: u32 = 19;
const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;

#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    pv_data: *mut core::ffi::c_void,
    cb_data: usize,
}

type SetWindowCompositionAttributeFn =
    unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> i32;

unsafe fn set_window_composition_attribute(
    hwnd: HWND,
    data: *mut WindowCompositionAttribData,
) -> i32 {
    let Ok(module) = GetModuleHandleW(windows::core::w!("user32.dll")) else {
        return 0;
    };
    let Some(proc) = GetProcAddress(module, windows::core::s!("SetWindowCompositionAttribute"))
    else {
        return 0;
    };
    let func: SetWindowCompositionAttributeFn = std::mem::transmute(proc);
    func(hwnd, data)
}

fn enable_transparency() -> Option<u32> {
    let mut data = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            windows::core::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            windows::core::w!("EnableTransparency"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut data as *mut u32).cast()),
            Some(&mut size),
        )
    };
    if status.is_ok() {
        Some(data)
    } else {
        None
    }
}

fn log_backdrop_hr(label: &str, result: windows::core::Result<()>) -> windows::core::HRESULT {
    let hr = match result {
        Ok(()) => windows::core::HRESULT(0),
        Err(err) => err.code(),
    };
    eprintln!(
        "gork-browser: {label} HRESULT=0x{:08X} EnableTransparency={:?}",
        hr.0 as u32,
        enable_transparency()
    );
    hr
}

fn windows_server_sku() -> bool {
    let mut buf = [0u16; 64];
    let mut size = (buf.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            windows::core::w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
            windows::core::w!("InstallationType"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if status.is_err() {
        return false;
    }
    let text = String::from_utf16_lossy(&buf)
        .trim_end_matches('\0')
        .to_ascii_lowercase();
    text.contains("server")
}

unsafe fn apply_accent_acrylic_fallback(hwnd: HWND) {
    // Translucent tint so Server 2025 adapters that ignore SYSTEMBACKDROP still
    // show wallpaper through Acrylic instead of flat #C5C5C6.
    let mut policy = AccentPolicy {
        accent_state: ACCENT_ENABLE_ACRYLICBLURBEHIND,
        accent_flags: 2,
        // ACCENT_POLICY uses AABBGGRR. 0x66F4F6FA swapped R/B and painted #FAF6F4.
        gradient_color: 0x66FAF6F4,
        animation_id: 0,
    };
    let mut data = WindowCompositionAttribData {
        attrib: WCA_ACCENT_POLICY,
        pv_data: (&mut policy as *mut AccentPolicy).cast(),
        cb_data: std::mem::size_of::<AccentPolicy>(),
    };
    let ok = set_window_composition_attribute(hwnd, &mut data);
    eprintln!(
        "gork-browser: SetWindowCompositionAttribute(ACCENT_ENABLE_ACRYLICBLURBEHIND) ok={ok}"
    );
}

pub fn dwm_composition_enabled() -> bool {
    unsafe {
        DwmIsCompositionEnabled()
            .map(|v| v.as_bool())
            .unwrap_or(false)
    }
}

pub fn apply_backdrop(hwnd: HWND, dark: bool, backdrop: GlassBackdrop) {
    unsafe {
        let dark_flag: i32 = i32::from(dark);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark_flag as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let preferred = match backdrop {
            GlassBackdrop::Acrylic => DWMSBT_TRANSIENTWINDOW,
            GlassBackdrop::MicaAlt => DWMSBT_TABBEDWINDOW,
        };
        let applied = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&preferred as *const DWM_SYSTEMBACKDROP_TYPE).cast(),
            std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
        );
        let applied_hr =
            log_backdrop_hr("DwmSetWindowAttribute(DWMWA_SYSTEMBACKDROP_TYPE)", applied);
        if applied_hr.is_err() {
            let fallback = DWMSBT_TABBEDWINDOW;
            let fallback_result = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                (&fallback as *const DWM_SYSTEMBACKDROP_TYPE).cast(),
                std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
            );
            let fallback_hr = log_backdrop_hr(
                "DwmSetWindowAttribute(DWMWA_SYSTEMBACKDROP_TYPE fallback)",
                fallback_result,
            );
            if fallback_hr.is_err() {
                apply_accent_acrylic_fallback(hwnd);
            }
        }
        // Server 2025 can accept DWMSBT_TRANSIENTWINDOW (HRESULT S_OK) and still
        // paint inactive/opaque #C5C5C6. Combine accent Acrylic on that SKU.
        if windows_server_sku() {
            apply_accent_acrylic_fallback(hwnd);
        }
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
        apply_round_corners(hwnd);
        // DWMWA_SYSTEMBACKDROP_TYPE owns Acrylic on Win11 / Server 2025.
        // SetWindowCompositionAttribute runs when that attribute fails, and
        // again on Server SKUs whose display adapter still falls back.
    }
}

/// Update DWM active/inactive backdrop state without painting native caption
/// buttons. `lParam = -1` tells DefWindowProc to skip non-client redraw.
pub fn handle_ncactivate(hwnd: HWND, wparam: windows::Win32::Foundation::WPARAM) -> LRESULT {
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::WM_NCACTIVATE,
            wparam,
            windows::Win32::Foundation::LPARAM(-1),
        );
    }
    LRESULT(1)
}

/// Crisp rounded light card for GDI popups. Never extends DWM glass into the
/// client area — that path writes GDI text with alpha 0 and washes labels out.
pub fn apply_modal_chrome(hwnd: HWND) {
    unsafe {
        let light: i32 = 0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&light as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        apply_round_corners(hwnd);
        // MODAL_EXTEND_DWM_GLASS stays false: never call DwmExtendFrameIntoClientArea.
        let _ = gork_core_types::MODAL_EXTEND_DWM_GLASS;
    }
}

pub fn apply_round_corners(hwnd: HWND) {
    unsafe {
        let pref = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&pref as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );
    }
}

pub fn handle_nccalcsize(
    hwnd: HWND,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if wparam.0 != 0 {
        let params = unsafe {
            &mut *(lparam.0 as *mut windows::Win32::UI::WindowsAndMessaging::NCCALCSIZE_PARAMS)
        };
        if unsafe { IsZoomed(hwnd).as_bool() } {
            let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if unsafe { GetMonitorInfoW(monitor, &mut info).as_bool() } {
                params.rgrc[0] = info.rcWork;
            }
        }
        return LRESULT(0);
    }
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::WM_NCCALCSIZE,
            wparam,
            lparam,
        )
    }
}

pub fn hit_test(hwnd: HWND, lparam: LPARAM, chrome: ChromeLayout) -> LRESULT {
    let mut pt = POINT {
        x: (lparam.0 as i16) as i32,
        y: ((lparam.0 >> 16) as i16) as i32,
    };
    unsafe {
        let _ = ScreenToClient(hwnd, &mut pt);
    }
    let mut client = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut client);
    }
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    let border = scale(gork_core_types::layout::GLASS_RIM_DIP, dpi);
    let maximized = unsafe { IsZoomed(hwnd).as_bool() };

    if !maximized {
        if pt.y < border {
            if pt.x < border {
                return LRESULT(HTTOPLEFT as isize);
            }
            if pt.x > client.right - border {
                return LRESULT(HTTOPRIGHT as isize);
            }
            return LRESULT(HTTOP as isize);
        }
        if pt.y > client.bottom - border {
            if pt.x < border {
                return LRESULT(HTBOTTOMLEFT as isize);
            }
            if pt.x > client.right - border {
                return LRESULT(HTBOTTOMRIGHT as isize);
            }
            return LRESULT(HTBOTTOM as isize);
        }
        if pt.x < border {
            return LRESULT(HTLEFT as isize);
        }
        if pt.x > client.right - border {
            return LRESULT(HTRIGHT as isize);
        }
    }

    let metrics = WindowMetrics {
        width_dip: unscale(client.right, dpi),
        height_dip: unscale(client.bottom, dpi),
    };
    let x = unscale(pt.x, dpi);
    let y = unscale(pt.y, dpi);
    let buttons = chrome.caption_button_rects(metrics);
    if rect_contains(buttons[0], x, y) {
        return LRESULT(HTCLOSE as isize);
    }
    if rect_contains(buttons[1], x, y) {
        return LRESULT(HTMINBUTTON as isize);
    }
    if rect_contains(buttons[2], x, y) {
        return LRESULT(HTMAXBUTTON as isize);
    }

    let sidebar = chrome.sidebar_card_rect(metrics);
    if sidebar.width > 0
        && x >= sidebar.x
        && x < sidebar.right()
        && y >= sidebar.y
        && y < SIDEBAR_BRAND_TOP_PAD_DIP
    {
        return LRESULT(HTCAPTION as isize);
    }

    let rim = chrome.glass_rim_dip();
    if y < rim || x >= metrics.width_dip - rim || y >= metrics.height_dip - rim {
        return LRESULT(HTCAPTION as isize);
    }
    let _ = VIEWPORT_HEADER_DIP;

    let _ = (CAPTION_BUTTON_HEIGHT_DIP, SIDEBAR_BRAND_HEIGHT_DIP);
    LRESULT(HTCLIENT as isize)
}

pub fn scale(dip: i32, dpi: u32) -> i32 {
    ((dip as i64 * dpi as i64) / 96) as i32
}

fn unscale(px: i32, dpi: u32) -> i32 {
    ((px as i64 * 96) / dpi.max(1) as i64) as i32
}
