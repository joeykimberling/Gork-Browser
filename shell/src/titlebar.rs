use gork_core_types::layout::{
    CAPTION_BUTTON_HEIGHT_DIP, CAPTION_BUTTON_WIDTH_DIP, CAPTION_STRIP_HEIGHT_DIP,
    SIDEBAR_NAV_ROW_DIP,
};
use gork_core_types::settings::GlassBackdrop;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMSBT_TABBEDWINDOW, DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DWM_SYSTEMBACKDROP_TYPE, DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, GetClientRect, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT,
    HTCLOSE, HTLEFT, HTMAXBUTTON, HTMINBUTTON, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT,
    NCCALCSIZE_PARAMS, WM_NCCALCSIZE,
};

pub fn apply_backdrop(hwnd: HWND, dark: bool, backdrop: GlassBackdrop) {
    unsafe {
        let dark_flag: i32 = i32::from(dark);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark_flag as *const i32).cast(),
            std::mem::size_of::<i32>() as u32,
        );
        let backdrop = match backdrop {
            GlassBackdrop::Acrylic => DWMSBT_TRANSIENTWINDOW,
            GlassBackdrop::MicaAlt => DWMSBT_TABBEDWINDOW,
        };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&backdrop as *const DWM_SYSTEMBACKDROP_TYPE).cast(),
            std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
        );
        apply_round_corners(hwnd);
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
        let params = unsafe { &mut *(lparam.0 as *mut NCCALCSIZE_PARAMS) };
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        let frame = scale(1, dpi).max(1);
        params.rgrc[0].left += frame;
        params.rgrc[0].right -= frame;
        params.rgrc[0].bottom -= frame;
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(hwnd, WM_NCCALCSIZE, wparam, lparam) }
}

pub fn hit_test(hwnd: HWND, lparam: LPARAM, sidebar_width_px: i32) -> LRESULT {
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
    let caption_w = scale(CAPTION_BUTTON_WIDTH_DIP, dpi);
    let caption_h = scale(CAPTION_BUTTON_HEIGHT_DIP.max(CAPTION_STRIP_HEIGHT_DIP), dpi);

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

    if pt.y < caption_h {
        let close_left = client.right - caption_w;
        let max_left = close_left - caption_w;
        let min_left = max_left - caption_w;
        if pt.x >= close_left {
            return LRESULT(HTCLOSE as isize);
        }
        if pt.x >= max_left {
            return LRESULT(HTMAXBUTTON as isize);
        }
        if pt.x >= min_left {
            return LRESULT(HTMINBUTTON as isize);
        }
        // Interactive sidebar controls occupy the left nav row; keep them client hits.
        if sidebar_width_px > 0 && pt.x < sidebar_width_px && pt.y < scale(SIDEBAR_NAV_ROW_DIP, dpi)
        {
            return LRESULT(HTCLIENT as isize);
        }
        return LRESULT(HTCAPTION as isize);
    }

    LRESULT(HTCLIENT as isize)
}

pub fn scale(dip: i32, dpi: u32) -> i32 {
    ((dip as i64 * dpi as i64) / 96) as i32
}
