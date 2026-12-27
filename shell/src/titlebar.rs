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
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, IsZoomed, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTCLOSE,
    HTLEFT, HTMAXBUTTON, HTMINBUTTON, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT,
};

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
        if applied.is_err() {
            let fallback = DWMSBT_TABBEDWINDOW;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                (&fallback as *const DWM_SYSTEMBACKDROP_TYPE).cast(),
                std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
            );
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
        // The undocumented accent-policy API conflicts with that backdrop and is never called.
    }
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
            let dpi = unsafe { GetDpiForWindow(hwnd) };
            let frame = scale(8, dpi).max(1);
            params.rgrc[0].left += frame;
            params.rgrc[0].top += frame;
            params.rgrc[0].right -= frame;
            params.rgrc[0].bottom -= frame;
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
    let border = scale(8, dpi);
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
    if rect_contains(buttons[2], x, y) {
        return LRESULT(HTCLOSE as isize);
    }
    if rect_contains(buttons[1], x, y) {
        return LRESULT(HTMAXBUTTON as isize);
    }
    if rect_contains(buttons[0], x, y) {
        return LRESULT(HTMINBUTTON as isize);
    }

    let viewport = chrome.viewport_card_rect(metrics);
    if y >= viewport.y
        && y < viewport.y + VIEWPORT_HEADER_DIP
        && x >= viewport.x
        && x < viewport.right()
    {
        return LRESULT(HTCAPTION as isize);
    }

    let sidebar = chrome.sidebar_card_rect(metrics);
    if sidebar.width > 0
        && x >= sidebar.x
        && x < sidebar.right()
        && y >= sidebar.y
        && y < sidebar.y + SIDEBAR_BRAND_TOP_PAD_DIP + 8
    {
        return LRESULT(HTCAPTION as isize);
    }

    let rim = chrome.glass_rim_dip();
    if y < rim + 2 || x < rim || x >= metrics.width_dip - rim {
        return LRESULT(HTCAPTION as isize);
    }

    let _ = (CAPTION_BUTTON_HEIGHT_DIP, SIDEBAR_BRAND_HEIGHT_DIP);
    LRESULT(HTCLIENT as isize)
}

pub fn scale(dip: i32, dpi: u32) -> i32 {
    ((dip as i64 * dpi as i64) / 96) as i32
}

fn unscale(px: i32, dpi: u32) -> i32 {
    ((px as i64 * 96) / dpi.max(1) as i64) as i32
}
