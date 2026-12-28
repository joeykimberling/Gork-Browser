//! Owned Compact Mode edge sensor and Liquid Glass floating sidebar.

use gork_core_types::layout::SIDEBAR_EXPANDED_DIP;
use gork_core_types::settings::GlassBackdrop;
use gork_core_types::{BrowserSession, CompactEvent};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::Graphics::Gdi::{ClientToScreen, ScreenToClient};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindow, GetWindowRect,
    IsIconic, PostMessageW, RegisterClassW, SendMessageW, SetWindowPos, ShowWindow, CS_HREDRAW,
    CS_VREDRAW, GW_OWNER, HMENU, HTCLIENT, HTCLOSE, HTMAXBUTTON, HTMINBUTTON, HWND_TOP,
    MA_NOACTIVATE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST, WM_NCLBUTTONDOWN,
    WM_NCLBUTTONUP, WM_PAINT, WM_RBUTTONUP, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_POPUP,
};

use crate::chrome::{ChromePainter, HoverTarget};
use crate::theme::Theme;
use crate::titlebar::{apply_backdrop, scale};

const SENSOR_CLASS: windows::core::PCWSTR = w!("GorkCompactEdgeSensor");
const SIDEBAR_CLASS: windows::core::PCWSTR = w!("GorkCompactSidebar");
pub const WM_COMPACT_PAINT: u32 = 0x8045;
pub const WM_COMPACT_INPUT: u32 = 0x8046;
pub const WM_COMPACT_WHEEL: u32 = 0x8047;
pub const WM_COMPACT_NCHITTEST: u32 = 0x8048;
pub const WM_COMPACT_CAPTION: u32 = 0x8049;
const WM_MOUSELEAVE: u32 = 0x02A3;

pub struct CompactOverlay {
    pub sensor: HWND,
    pub sidebar: HWND,
    painter: ChromePainter,
}

impl CompactOverlay {
    pub fn create(owner: HWND) -> windows::core::Result<Self> {
        unsafe {
            register_classes();
            let sensor = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                SENSOR_CLASS,
                w!("Gork Compact Edge"),
                WS_POPUP,
                0,
                0,
                4,
                4,
                owner,
                HMENU::default(),
                None,
                None,
            )?;
            let sidebar = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                SIDEBAR_CLASS,
                w!("Gork Compact Sidebar"),
                WS_POPUP,
                0,
                0,
                214,
                400,
                owner,
                HMENU::default(),
                None,
                None,
            )?;
            apply_round(sidebar);
            apply_backdrop(sidebar, false, GlassBackdrop::Acrylic);
            Ok(Self {
                sensor,
                sidebar,
                painter: ChromePainter::new()?,
            })
        }
    }

    pub fn destroy(&mut self) {
        self.painter.begin_shutdown();
        unsafe {
            if !self.sensor.0.is_null() {
                let _ = DestroyWindow(self.sensor);
                self.sensor = HWND::default();
            }
            if !self.sidebar.0.is_null() {
                let _ = DestroyWindow(self.sidebar);
                self.sidebar = HWND::default();
            }
        }
    }

    pub fn hide_all(&self) {
        unsafe {
            if !self.sensor.0.is_null() {
                let _ = ShowWindow(self.sensor, SW_HIDE);
            }
            if !self.sidebar.0.is_null() {
                let _ = ShowWindow(self.sidebar, SW_HIDE);
            }
        }
    }

    pub fn layout(&self, owner: HWND, edge_dip: i32, sidebar_width_dip: i32, show_sidebar: bool) {
        unsafe {
            if IsIconic(owner).as_bool() {
                self.hide_all();
                return;
            }
            let dpi = GetDpiForWindow(owner);
            let mut client = RECT::default();
            let _ = GetClientRect(owner, &mut client);
            let mut origin = POINT { x: 0, y: 0 };
            let _ = ClientToScreen(owner, &mut origin);
            let edge = scale(edge_dip.max(2), dpi).max(2);
            let _ = SetWindowPos(
                self.sensor,
                HWND_TOP,
                origin.x,
                origin.y,
                edge,
                client.bottom.max(1),
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = ShowWindow(self.sensor, SW_SHOWNOACTIVATE);
            if show_sidebar {
                let width = scale(sidebar_width_dip.max(SIDEBAR_EXPANDED_DIP), dpi);
                let _ = SetWindowPos(
                    self.sidebar,
                    HWND_TOP,
                    origin.x + scale(4, dpi),
                    origin.y + scale(4, dpi),
                    width,
                    (client.bottom - scale(8, dpi)).max(1),
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                let _ = ShowWindow(self.sidebar, SW_SHOWNOACTIVATE);
            } else if !self.sidebar.0.is_null() {
                let _ = ShowWindow(self.sidebar, SW_HIDE);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn paint_sidebar(
        &mut self,
        session: &BrowserSession,
        theme: &Theme,
        omnibar_text: &str,
        hover: HoverTarget,
        tab_scroll: i32,
    ) {
        if self.sidebar.0.is_null() {
            return;
        }
        apply_backdrop(self.sidebar, theme.dark, theme.backdrop);
        let _ = self.painter.paint_floating_sidebar(
            self.sidebar,
            session,
            theme,
            omnibar_text,
            false,
            hover,
            tab_scroll,
        );
    }
}

impl Drop for CompactOverlay {
    fn drop(&mut self) {
        self.destroy();
    }
}

unsafe fn apply_round(hwnd: HWND) {
    let pref = DWM_WINDOW_CORNER_PREFERENCE(DWMWCP_ROUND.0);
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &pref as *const _ as *const _,
        std::mem::size_of_val(&pref) as u32,
    );
}

unsafe fn register_classes() {
    let instance = windows::Win32::System::LibraryLoader::GetModuleHandleW(None)
        .unwrap_or_default()
        .into();
    let sensor = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(sensor_proc),
        hInstance: instance,
        lpszClassName: SENSOR_CLASS,
        ..Default::default()
    };
    let sidebar = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(sidebar_proc),
        hInstance: instance,
        lpszClassName: SIDEBAR_CLASS,
        ..Default::default()
    };
    let _ = RegisterClassW(&sensor);
    let _ = RegisterClassW(&sidebar);
}

unsafe extern "system" fn sensor_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCHITTEST => LRESULT(HTCLIENT as isize),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn pack_client(x: i32, y: i32) -> LPARAM {
    LPARAM((((y as u16 as u32) << 16) | (x as u16 as u32)) as isize)
}

unsafe fn overlay_owner(hwnd: HWND) -> HWND {
    GetWindow(hwnd, GW_OWNER).unwrap_or_default()
}

unsafe fn client_from_screen(hwnd: HWND, lparam: LPARAM) -> LPARAM {
    let mut pt = POINT {
        x: (lparam.0 as i16) as i32,
        y: ((lparam.0 >> 16) as i16) as i32,
    };
    let _ = ScreenToClient(hwnd, &mut pt);
    pack_client(pt.x, pt.y)
}

unsafe fn forward_input(hwnd: HWND, msg: u32, lparam: LPARAM) -> LRESULT {
    let owner = overlay_owner(hwnd);
    if owner.0.is_null() {
        return LRESULT(0);
    }
    SendMessageW(owner, WM_COMPACT_INPUT, WPARAM(msg as usize), lparam)
}

unsafe fn track_leave(hwnd: HWND) {
    let mut track = TRACKMOUSEEVENT {
        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    let _ = TrackMouseEvent(&mut track);
}

unsafe extern "system" fn sidebar_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCHITTEST => {
            let owner = overlay_owner(hwnd);
            if owner.0.is_null() {
                return LRESULT(HTCLIENT as isize);
            }
            let client = client_from_screen(hwnd, lparam);
            let hit = SendMessageW(owner, WM_COMPACT_NCHITTEST, WPARAM(0), client);
            if matches!(
                hit.0 as u32,
                x if x == HTCLOSE || x == HTMINBUTTON || x == HTMAXBUTTON
            ) {
                hit
            } else {
                LRESULT(HTCLIENT as isize)
            }
        }
        WM_NCLBUTTONDOWN => LRESULT(0),
        WM_NCLBUTTONUP => {
            let owner = overlay_owner(hwnd);
            if !owner.0.is_null() {
                let _ = SendMessageW(owner, WM_COMPACT_CAPTION, wparam, LPARAM(0));
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP => {
            let _ = forward_input(hwnd, msg, lparam);
            let owner = overlay_owner(hwnd);
            if !owner.0.is_null() {
                let _ = PostMessageW(owner, WM_COMPACT_PAINT, WPARAM(0), LPARAM(0));
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            track_leave(hwnd);
            let _ = forward_input(hwnd, msg, lparam);
            let owner = overlay_owner(hwnd);
            if !owner.0.is_null() {
                let _ = PostMessageW(owner, WM_COMPACT_PAINT, WPARAM(0), LPARAM(0));
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            let _ = forward_input(hwnd, msg, LPARAM(0));
            let owner = overlay_owner(hwnd);
            if !owner.0.is_null() {
                let _ = PostMessageW(owner, WM_COMPACT_PAINT, WPARAM(0), LPARAM(0));
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let owner = overlay_owner(hwnd);
            if !owner.0.is_null() {
                let _ = SendMessageW(owner, WM_COMPACT_WHEEL, wparam, lparam);
                let _ = PostMessageW(owner, WM_COMPACT_PAINT, WPARAM(0), LPARAM(0));
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let owner = overlay_owner(hwnd);
            if !owner.0.is_null() {
                let _ = PostMessageW(owner, WM_COMPACT_PAINT, WPARAM(0), LPARAM(0));
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn pointer_sample(owner: HWND) -> Option<(i32, i32, bool, bool)> {
    unsafe {
        let mut pt = POINT::default();
        if windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt).is_err() {
            return None;
        }
        let foreground = windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow();
        let fg_ok = foreground == owner
            || windows::Win32::UI::WindowsAndMessaging::GetWindow(
                foreground,
                windows::Win32::UI::WindowsAndMessaging::GW_OWNER,
            )
            .ok()
                == Some(owner);
        let hit = windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(pt);
        let over = hit == owner
            || windows::Win32::UI::WindowsAndMessaging::IsChild(owner, hit).as_bool()
            || windows::Win32::UI::WindowsAndMessaging::GetWindow(
                hit,
                windows::Win32::UI::WindowsAndMessaging::GW_OWNER,
            )
            .ok()
                == Some(owner);
        let mut origin = POINT { x: 0, y: 0 };
        let _ = ClientToScreen(owner, &mut origin);
        let dpi = GetDpiForWindow(owner).max(1);
        let x_dip = ((pt.x - origin.x) as i64 * 96 / dpi as i64) as i32;
        let y_dip = ((pt.y - origin.y) as i64 * 96 / dpi as i64) as i32;
        let mut rect = RECT::default();
        let _ = GetWindowRect(owner, &mut rect);
        let _ = rect;
        Some((x_dip, y_dip, fg_ok, over))
    }
}

pub fn animations_enabled() -> bool {
    unsafe {
        let mut enabled = windows::Win32::Foundation::BOOL(1);
        let _ = windows::Win32::UI::WindowsAndMessaging::SystemParametersInfoW(
            windows::Win32::UI::WindowsAndMessaging::SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut enabled as *mut _ as *mut _),
            windows::Win32::UI::WindowsAndMessaging::SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        enabled.as_bool()
    }
}

pub fn apply_pointer(session: &mut BrowserSession, owner: HWND, now_ms: u64) {
    if let Some((x, y, fg, over)) = pointer_sample(owner) {
        session.compact.handle(CompactEvent::PointerMoved {
            x_dip: x,
            y_dip: y,
            now_ms,
            foreground: fg,
            over_gork: over,
        });
        session.compact.handle(CompactEvent::Tick { now_ms });
        session.sync_compact_chrome();
    }
}
