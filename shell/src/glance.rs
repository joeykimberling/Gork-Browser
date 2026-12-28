use gork_core_types::layout::{glance_layout, WindowMetrics};
use gork_core_types::BrowserSession;
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect,
    GetStockObject, SelectObject, SetBkMode, SetTextColor, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT,
    DT_SINGLELINE, DT_VCENTER, HBRUSH, PAINTSTRUCT, TRANSPARENT, WHITE_BRUSH,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowTextW, LoadCursorW,
    MoveWindow, RegisterClassW, ShowWindow, CS_HREDRAW, CS_VREDRAW, HMENU, IDC_ARROW, SW_HIDE,
    SW_SHOW, WINDOW_EX_STYLE, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_PAINT, WNDCLASSW, WS_CHILD,
    WS_CLIPCHILDREN, WS_VISIBLE,
};

use crate::layout::dip_rect_contains_px;
use crate::titlebar::scale;

const GLANCE_CLASS: windows::core::PCWSTR = w!("GorkGlanceHeader");
pub const WM_GLANCE_EXPAND: u32 = 0x8009;
pub const WM_GLANCE_CLOSE: u32 = 0x800A;
pub const WM_GLANCE_SPLIT: u32 = 0x801F;

pub struct GlanceChrome {
    pub header: HWND,
}

impl GlanceChrome {
    pub fn create(parent: HWND) -> windows::core::Result<Self> {
        unsafe {
            register_class()?;
            let header = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                GLANCE_CLASS,
                w!("Glance"),
                WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN,
                0,
                0,
                100,
                36,
                parent,
                HMENU::default(),
                None,
                None,
            )?;
            Ok(Self { header })
        }
    }

    pub fn layout(&self, session: &BrowserSession, metrics: WindowMetrics, dpi: u32, title: &str) {
        let content = session.chrome.web_content_rect(metrics);
        let glance = glance_layout(content);
        unsafe {
            let _ = MoveWindow(
                self.header,
                scale(glance.header.x, dpi),
                scale(glance.header.y, dpi),
                scale(glance.header.width, dpi).max(1),
                scale(glance.header.height, dpi).max(1),
                true,
            );
            let wide = crate::winutil::wide(title);
            let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowTextW(
                self.header,
                windows::core::PCWSTR(wide.as_ptr()),
            );
            let _ = ShowWindow(self.header, SW_SHOW);
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(self.header, None, true);
            raise(self.header);
        }
    }

    pub fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.header, SW_HIDE);
        }
    }

    pub fn destroy(self) {
        unsafe {
            if !self.header.0.is_null() {
                let _ = DestroyWindow(self.header);
            }
        }
    }
}

pub fn raise(hwnd: HWND) {
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::HWND_TOP,
            0,
            0,
            0,
            0,
            windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE
                | windows::Win32::UI::WindowsAndMessaging::SWP_NOSIZE
                | windows::Win32::UI::WindowsAndMessaging::SWP_SHOWWINDOW,
        );
    }
}

pub fn glance_header_hit(
    session: &BrowserSession,
    metrics: WindowMetrics,
    x_px: i32,
    y_px: i32,
    dpi: u32,
) -> Option<GlanceHeaderHit> {
    let glance = glance_layout(session.chrome.web_content_rect(metrics));
    if dip_rect_contains_px(glance.close_button, x_px, y_px, dpi) {
        Some(GlanceHeaderHit::Close)
    } else if dip_rect_contains_px(glance.expand_button, x_px, y_px, dpi) {
        Some(GlanceHeaderHit::Expand)
    } else if dip_rect_contains_px(glance.split_button, x_px, y_px, dpi) {
        Some(GlanceHeaderHit::Split)
    } else if dip_rect_contains_px(glance.header, x_px, y_px, dpi) {
        Some(GlanceHeaderHit::Header)
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlanceHeaderHit {
    Expand,
    Split,
    Close,
    Header,
}

unsafe fn register_class() -> windows::core::Result<()> {
    let class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(glance_proc),
        hInstance: windows::Win32::System::LibraryLoader::GetModuleHandleW(None)?.into(),
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        hbrBackground: HBRUSH(GetStockObject(WHITE_BRUSH).0),
        lpszClassName: GLANCE_CLASS,
        ..Default::default()
    };
    let _ = RegisterClassW(&class);
    Ok(())
}

fn header_zones(client: RECT, dpi: u32) -> (i32, i32) {
    let close_zone = scale(32, dpi);
    let expand_zone = scale(140, dpi);
    let _ = client;
    (close_zone, expand_zone)
}

unsafe fn paint_header(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut client = RECT::default();
    let _ = GetClientRect(hwnd, &mut client);
    let dpi = GetDpiForWindow(hwnd);
    let (close_zone, expand_zone) = header_zones(client, dpi);
    let split_zone = expand_zone + scale(72, dpi);

    let bg = CreateSolidBrush(COLORREF(0x002B2B2B));
    let _ = FillRect(hdc, &client, bg);
    let _ = DeleteObject(bg);

    let font = CreateFontW(
        -scale(13, dpi),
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
        0,
        0,
        w!("Segoe UI"),
    );
    let old_font = SelectObject(hdc, font);
    let _ = SetBkMode(hdc, TRANSPARENT);
    let _ = SetTextColor(hdc, COLORREF(0x00F5F5F5));

    let mut title = [0u16; 512];
    let len = GetWindowTextW(hwnd, &mut title);
    let mut title_rect = RECT {
        left: scale(10, dpi),
        top: 0,
        right: (client.right - split_zone).max(scale(10, dpi) + 8),
        bottom: client.bottom,
    };
    let _ = DrawTextW(
        hdc,
        &mut title[..len as usize],
        &mut title_rect,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    let mut split_label: Vec<u16> = "Split".encode_utf16().collect();
    let mut split_rect = RECT {
        left: client.right - split_zone,
        top: 0,
        right: client.right - expand_zone,
        bottom: client.bottom,
    };
    let _ = DrawTextW(
        hdc,
        &mut split_label,
        &mut split_rect,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    let mut expand_label: Vec<u16> = "Expand to Tab".encode_utf16().collect();
    let mut expand_rect = RECT {
        left: client.right - expand_zone,
        top: 0,
        right: client.right - close_zone,
        bottom: client.bottom,
    };
    let _ = DrawTextW(
        hdc,
        &mut expand_label,
        &mut expand_rect,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    let mut close_label: Vec<u16> = "×".encode_utf16().collect();
    let mut close_rect = RECT {
        left: client.right - close_zone,
        top: 0,
        right: client.right,
        bottom: client.bottom,
    };
    let _ = DrawTextW(
        hdc,
        &mut close_label,
        &mut close_rect,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    let _ = SelectObject(hdc, old_font);
    let _ = DeleteObject(font);
    let _ = EndPaint(hwnd, &ps);
}

unsafe extern "system" fn glance_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            paint_header(hwnd);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let parent =
                windows::Win32::UI::WindowsAndMessaging::GetParent(hwnd).unwrap_or_default();
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let mut client = windows::Win32::Foundation::RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            let dpi = GetDpiForWindow(hwnd);
            let (close_zone, expand_zone) = header_zones(client, dpi);
            let split_zone = expand_zone + scale(72, dpi);
            let message = if x >= client.right - close_zone {
                WM_GLANCE_CLOSE
            } else if x >= client.right - expand_zone {
                WM_GLANCE_EXPAND
            } else if x >= client.right - split_zone {
                WM_GLANCE_SPLIT
            } else {
                0
            };
            if message != 0 && !parent.0.is_null() {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    parent,
                    message,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
