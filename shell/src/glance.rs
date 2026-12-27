use gork_core_types::layout::{glance_layout, WindowMetrics};
use gork_core_types::BrowserSession;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, LoadCursorW, MoveWindow,
    RegisterClassW, ShowWindow, CS_HREDRAW, CS_VREDRAW, HMENU, IDC_ARROW, SW_HIDE, SW_SHOW,
    WINDOW_EX_STYLE, WM_LBUTTONDOWN, WM_PAINT, WNDCLASSW, WS_CHILD, WS_VISIBLE,
};

use crate::layout::dip_rect_contains_px;
use crate::titlebar::scale;

const GLANCE_CLASS: windows::core::PCWSTR = w!("GorkGlanceHeader");
pub const WM_GLANCE_EXPAND: u32 = 0x8009;
pub const WM_GLANCE_CLOSE: u32 = 0x800A;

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
                WS_CHILD | WS_VISIBLE,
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
    } else if dip_rect_contains_px(glance.header, x_px, y_px, dpi) {
        Some(GlanceHeaderHit::Header)
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlanceHeaderHit {
    Expand,
    Close,
    Header,
}

unsafe fn register_class() -> windows::core::Result<()> {
    let class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(glance_proc),
        hInstance: windows::Win32::System::LibraryLoader::GetModuleHandleW(None)?.into(),
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        lpszClassName: GLANCE_CLASS,
        ..Default::default()
    };
    let _ = RegisterClassW(&class);
    Ok(())
}

unsafe extern "system" fn glance_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let _ = BeginPaint(hwnd, &mut ps);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let parent =
                windows::Win32::UI::WindowsAndMessaging::GetParent(hwnd).unwrap_or_default();
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let mut client = windows::Win32::Foundation::RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            let message = if x >= client.right - 32 {
                WM_GLANCE_CLOSE
            } else if x >= client.right - 140 {
                WM_GLANCE_EXPAND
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
