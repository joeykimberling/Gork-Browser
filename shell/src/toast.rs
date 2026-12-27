//! Non-activating Liquid Glass toast overlay.

use std::sync::{Once, OnceLock};

use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DrawTextW, EndPaint, FillRect, SetBkMode, SetTextColor,
    DT_CENTER, DT_SINGLELINE, DT_VCENTER, HBRUSH, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, IsWindow, KillTimer,
    RegisterClassW, SetTimer, SetWindowPos, ShowWindow, CS_HREDRAW, CS_VREDRAW, HMENU, HWND_TOP,
    MA_NOACTIVATE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_SHOWNOACTIVATE, WM_MOUSEACTIVATE, WM_PAINT,
    WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const CLASS: windows::core::PCWSTR = w!("GorkToastOverlay");
const TOAST_TIMER: usize = 41;
const TOAST_MS: u32 = 1800;
pub const WM_TOAST_GONE: u32 = 0x804A;

static REGISTER: Once = Once::new();
static TOAST_BRUSH: OnceLock<isize> = OnceLock::new();

pub struct ToastOverlay {
    pub hwnd: HWND,
}

impl ToastOverlay {
    pub fn show(owner: HWND, text: &str) -> Option<Self> {
        unsafe {
            register();
            let mut client = RECT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(owner, &mut client);
            let width = 168;
            let height = 36;
            let x = ((client.right - width) / 2).max(8);
            let y = (client.bottom - height - 18).max(8);
            let mut origin = windows::Win32::Foundation::POINT { x, y };
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(owner, &mut origin);
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                CLASS,
                w!("Gork Toast"),
                WS_POPUP,
                origin.x,
                origin.y,
                width,
                height,
                owner,
                HMENU::default(),
                None,
                None,
            )
            .ok()?;
            let boxed = Box::new(text.to_string());
            let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                Box::into_raw(boxed) as isize,
            );
            let pref = DWM_WINDOW_CORNER_PREFERENCE(DWMWCP_ROUND.0);
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &pref as *const _ as *const _,
                std::mem::size_of_val(&pref) as u32,
            );
            let _ = SetWindowPos(
                hwnd,
                HWND_TOP,
                origin.x,
                origin.y,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetTimer(hwnd, TOAST_TIMER, TOAST_MS, None);
            Some(Self { hwnd })
        }
    }

    pub fn forget(&mut self) {
        self.hwnd = HWND::default();
    }

    pub fn close(&mut self) {
        if self.hwnd.0.is_null() {
            return;
        }
        unsafe {
            if IsWindow(self.hwnd).as_bool() {
                let _ = KillTimer(self.hwnd, TOAST_TIMER);
                let _ = DestroyWindow(self.hwnd);
            }
        }
        self.hwnd = HWND::default();
    }
}

impl Drop for ToastOverlay {
    fn drop(&mut self) {
        self.close();
    }
}

unsafe fn toast_brush() -> HBRUSH {
    let raw = *TOAST_BRUSH.get_or_init(|| CreateSolidBrush(COLORREF(0x00FAF6F4)).0 as isize);
    HBRUSH(raw as *mut _)
}

unsafe fn register() {
    REGISTER.call_once(|| {
        let class = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(toast_proc),
            hInstance: windows::Win32::System::LibraryLoader::GetModuleHandleW(None)
                .unwrap_or_default()
                .into(),
            lpszClassName: CLASS,
            hbrBackground: toast_brush(),
            ..Default::default()
        };
        let _ = RegisterClassW(&class);
    });
}

unsafe extern "system" fn toast_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rect = RECT::default();
            let _ = GetClientRect(hwnd, &mut rect);
            let _ = FillRect(hdc, &rect, toast_brush());
            let _ = SetBkMode(hdc, TRANSPARENT);
            let _ = SetTextColor(hdc, COLORREF(0x001A1415));
            let ptr = windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            ) as *const String;
            let label = if ptr.is_null() {
                "Gork".to_string()
            } else {
                (*ptr).clone()
            };
            let mut wide: Vec<u16> = label.encode_utf16().collect();
            let _ = DrawTextW(
                hdc,
                &mut wide,
                &mut rect,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_NCDESTROY => {
            let ptr = windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            ) as *mut String;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
                let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                    hwnd,
                    windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                    0,
                );
            }
            let owner = windows::Win32::UI::WindowsAndMessaging::GetWindow(
                hwnd,
                windows::Win32::UI::WindowsAndMessaging::GW_OWNER,
            )
            .unwrap_or_default();
            if !owner.0.is_null() {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    owner,
                    WM_TOAST_GONE,
                    WPARAM(hwnd.0 as usize),
                    LPARAM(0),
                );
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
