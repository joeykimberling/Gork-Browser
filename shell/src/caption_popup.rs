//! Owned layered caption capsule that floats above the WebKit2 child HWND.

use gork_core_types::layout::{
    ChromeLayout, WindowMetrics, CAPTION_CAPSULE_HEIGHT_DIP, CAPTION_CAPSULE_WIDTH_DIP,
};
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowLongPtrW,
    GetWindowRect, IsZoomed, LoadCursorW, PostMessageW, RegisterClassW, SendMessageW,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW,
    GWLP_USERDATA, HMENU, HTCLIENT, IDC_ARROW, MA_NOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE,
    SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WM_CLOSE, WM_LBUTTONUP,
    WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NCHITTEST, WM_SYSCOMMAND, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};

use crate::titlebar::scale;

const CLASS: windows::core::PCWSTR = w!("GorkCaptionCapsule");
const SC_MINIMIZE: usize = 0xF020;
const SC_MAXIMIZE: usize = 0xF030;
const SC_RESTORE: usize = 0xF120;

pub struct CaptionPopup {
    hwnd: HWND,
}

struct CapsuleState {
    owner: HWND,
    hover: i32,
    dark: bool,
}

impl CaptionPopup {
    pub fn create(owner: HWND) -> Option<Self> {
        unsafe {
            register();
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                CLASS,
                w!("Gork Caption"),
                WS_POPUP,
                0,
                0,
                CAPTION_CAPSULE_WIDTH_DIP,
                CAPTION_CAPSULE_HEIGHT_DIP,
                owner,
                HMENU::default(),
                None,
                None,
            )
            .ok()?;
            let _ = SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                Box::into_raw(Box::new(CapsuleState {
                    owner,
                    hover: -1,
                    dark: false,
                })) as isize,
            );
            let popup = Self { hwnd };
            popup.sync(owner, false);
            Some(popup)
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn sync(&self, owner: HWND, dark: bool) {
        if self.hwnd.0.is_null() {
            return;
        }
        unsafe {
            if let Some(state) = state_mut(self.hwnd) {
                state.dark = dark;
            }
            let dpi = GetDpiForWindow(owner);
            let mut client = RECT::default();
            let _ = GetClientRect(owner, &mut client);
            let metrics = WindowMetrics {
                width_dip: unscale(client.right, dpi),
                height_dip: unscale(client.bottom, dpi),
            };
            let capsule = ChromeLayout::default().caption_capsule_rect(metrics);
            let mut origin = POINT { x: 0, y: 0 };
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(owner, &mut origin);
            let x = origin.x + scale(capsule.x, dpi);
            let y = origin.y + scale(capsule.y, dpi);
            let w = scale(capsule.width, dpi).max(1);
            let h = scale(capsule.height, dpi).max(1);
            let _ = SetWindowPos(
                self.hwnd,
                HWND::default(),
                x,
                y,
                w,
                h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOZORDER,
            );
            paint_layered(self.hwnd, w, h, dark);
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
    }

    pub fn hide(&self) {
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }

    pub fn destroy(&mut self) {
        if !self.hwnd.0.is_null() {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
            self.hwnd = HWND::default();
        }
    }
}

impl Drop for CaptionPopup {
    fn drop(&mut self) {
        self.destroy();
    }
}

unsafe fn register() {
    let class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wndproc),
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        lpszClassName: CLASS,
        ..Default::default()
    };
    let _ = RegisterClassW(&class);
}

unsafe fn state_mut(hwnd: HWND) -> Option<&'static mut CapsuleState> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut CapsuleState;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}

fn unscale(px: i32, dpi: u32) -> i32 {
    ((px as i64 * 96) / dpi.max(1) as i64) as i32
}

unsafe fn paint_layered(hwnd: HWND, width: i32, height: i32, dark: bool) {
    let hover = state_mut(hwnd).map(|s| s.hover).unwrap_or(-1);
    let screen = GetDC(HWND::default());
    let mem = CreateCompatibleDC(screen);
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let dib = CreateDIBSection(mem, &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap_or_default();
    if dib.0.is_null() || bits.is_null() {
        let _ = DeleteDC(mem);
        let _ = ReleaseDC(HWND::default(), screen);
        return;
    }
    let old = SelectObject(mem, dib);
    let pixels = std::slice::from_raw_parts_mut(bits as *mut u8, (width * height * 4) as usize);
    raster_capsule(pixels, width, height, hover, dark);
    let dst = POINT { x: 0, y: 0 };
    let size = SIZE {
        cx: width,
        cy: height,
    };
    let src = POINT { x: 0, y: 0 };
    let blend = windows::Win32::Graphics::Gdi::BLENDFUNCTION {
        BlendOp: 0,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: 1,
    };
    let mut window_rect = RECT::default();
    let _ = GetWindowRect(hwnd, &mut window_rect);
    let pos = POINT {
        x: window_rect.left,
        y: window_rect.top,
    };
    let _ = UpdateLayeredWindow(
        hwnd,
        screen,
        Some(&pos),
        Some(&size),
        mem,
        Some(&src),
        COLORREF(0),
        Some(&blend),
        ULW_ALPHA,
    );
    SelectObject(mem, old);
    let _ = DeleteObject(dib);
    let _ = DeleteDC(mem);
    let _ = ReleaseDC(HWND::default(), screen);
    let _ = (dst, HDC::default(), HBITMAP::default());
}

fn raster_capsule(pixels: &mut [u8], width: i32, height: i32, hover: i32, dark: bool) {
    let radius = (height as f32) * 0.5;
    let (fill_r, fill_g, fill_b, fill_a) = if dark {
        (0x12u8, 0x16, 0x1C, 0.52)
    } else {
        (0xF4, 0xF6, 0xFA, 0.42)
    };
    for y in 0..height {
        for x in 0..width {
            let cover = round_rect_coverage(x as f32 + 0.5, y as f32 + 0.5, width, height, radius);
            let mut r = fill_r as f32;
            let mut g = fill_g as f32;
            let mut b = fill_b as f32;
            let mut a = fill_a * cover;
            // Directional -120° specular rim.
            let rim = rim_coverage(x as f32 + 0.5, y as f32 + 0.5, width, height, radius);
            if rim > 0.0 {
                let light = specular_weight(x as f32, y as f32, width, height);
                r = r * (1.0 - rim) + 255.0 * rim;
                g = g * (1.0 - rim) + 255.0 * rim;
                b = b * (1.0 - rim) + 255.0 * rim;
                a = (a + rim * (0.55 + 0.40 * light)).min(1.0);
            }
            let slot = ((x * 3) / width.max(1)).clamp(0, 2);
            if hover == slot {
                if slot == 2 {
                    r = 0xE8 as f32;
                    g = 0x11 as f32;
                    b = 0x23 as f32;
                    a = 0.95 * cover;
                } else {
                    a = (a + 0.18 * cover).min(1.0);
                }
            }
            let ink = glyph_coverage(x, y, width, height, slot);
            if ink > 0.0 {
                let (ir, ig, ib) = if hover == 2 && slot == 2 {
                    (255.0, 255.0, 255.0)
                } else if dark {
                    (0xF7 as f32, 0xF6 as f32, 0xFB as f32)
                } else {
                    (0x15 as f32, 0x14 as f32, 0x1A as f32)
                };
                r = r * (1.0 - ink) + ir * ink;
                g = g * (1.0 - ink) + ig * ink;
                b = b * (1.0 - ink) + ib * ink;
                a = a.max(ink * cover);
            }
            put_premul(pixels, width, x, y, r, g, b, a);
        }
    }
}

fn put_premul(pixels: &mut [u8], width: i32, x: i32, y: i32, r: f32, g: f32, b: f32, a: f32) {
    let a = a.clamp(0.0, 1.0);
    let i = ((y * width + x) * 4) as usize;
    pixels[i] = (b * a).round() as u8;
    pixels[i + 1] = (g * a).round() as u8;
    pixels[i + 2] = (r * a).round() as u8;
    pixels[i + 3] = (a * 255.0).round() as u8;
}

fn round_rect_coverage(x: f32, y: f32, width: i32, height: i32, radius: f32) -> f32 {
    let w = width as f32;
    let h = height as f32;
    let cx = x.clamp(radius, w - radius);
    let cy = y.clamp(radius, h - radius);
    let dx = x - cx;
    let dy = y - cy;
    let dist = (dx * dx + dy * dy).sqrt();
    (radius + 0.5 - dist).clamp(0.0, 1.0)
}

fn rim_coverage(x: f32, y: f32, width: i32, height: i32, radius: f32) -> f32 {
    let outer = round_rect_coverage(x, y, width, height, radius);
    let inner = round_rect_coverage(x, y, width, height, (radius - 1.0).max(1.0));
    (outer - inner * 0.92).clamp(0.0, 1.0)
}

fn specular_weight(x: f32, y: f32, width: i32, height: i32) -> f32 {
    // Light angle -120°: highlight from upper-left.
    let nx = (x / width.max(1) as f32) - 0.35;
    let ny = (y / height.max(1) as f32) - 0.20;
    (1.0 - (nx * nx + ny * ny).sqrt()).clamp(0.0, 1.0)
}

fn glyph_coverage(x: i32, y: i32, width: i32, height: i32, slot: i32) -> f32 {
    let slot_w = width / 3;
    let cx = slot * slot_w + slot_w / 2;
    let cy = height / 2;
    match slot {
        0 => stroke_coverage(x, y, cx - 6, cy, cx + 6, cy, 1.4),
        1 => {
            let l = cx - 5;
            let t = cy - 5;
            let r = cx + 5;
            let b = cy + 5;
            stroke_coverage(x, y, l, t, r, t, 1.3)
                .max(stroke_coverage(x, y, r, t, r, b, 1.3))
                .max(stroke_coverage(x, y, r, b, l, b, 1.3))
                .max(stroke_coverage(x, y, l, b, l, t, 1.3))
        }
        _ => stroke_coverage(x, y, cx - 5, cy - 5, cx + 5, cy + 5, 1.4).max(stroke_coverage(
            x,
            y,
            cx + 5,
            cy - 5,
            cx - 5,
            cy + 5,
            1.4,
        )),
    }
}

fn stroke_coverage(x: i32, y: i32, x1: i32, y1: i32, x2: i32, y2: i32, thickness: f32) -> f32 {
    let px = x as f32 + 0.5;
    let py = y as f32 + 0.5;
    let ax = x1 as f32;
    let ay = y1 as f32;
    let bx = x2 as f32;
    let by = y2 as f32;
    let dx = bx - ax;
    let dy = by - ay;
    let len2 = (dx * dx + dy * dy).max(0.001);
    let t = (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0);
    let qx = ax + t * dx;
    let qy = ay + t * dy;
    let dist = ((px - qx).powi(2) + (py - qy).powi(2)).sqrt();
    (thickness + 0.5 - dist).clamp(0.0, 1.0)
}

fn hit_slot(hwnd: HWND, lparam: LPARAM) -> i32 {
    unsafe {
        let mut client = RECT::default();
        let _ = GetClientRect(hwnd, &mut client);
        let x = (lparam.0 & 0xFFFF) as i16 as i32;
        let slot = ((x * 3) / client.right.max(1)).clamp(0, 2);
        slot
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTCLIENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            let slot = hit_slot(hwnd, lparam);
            if let Some(state) = state_mut(hwnd) {
                if state.hover != slot {
                    state.hover = slot;
                    let mut client = RECT::default();
                    let _ = GetClientRect(hwnd, &mut client);
                    paint_layered(hwnd, client.right.max(1), client.bottom.max(1), state.dark);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let slot = hit_slot(hwnd, lparam);
            if let Some(state) = state_mut(hwnd) {
                match slot {
                    0 => {
                        let _ = SendMessageW(
                            state.owner,
                            WM_SYSCOMMAND,
                            WPARAM(SC_MINIMIZE),
                            LPARAM(0),
                        );
                    }
                    1 => {
                        let cmd = if IsZoomed(state.owner).as_bool() {
                            SC_RESTORE
                        } else {
                            SC_MAXIMIZE
                        };
                        let _ = SendMessageW(state.owner, WM_SYSCOMMAND, WPARAM(cmd), LPARAM(0));
                    }
                    _ => {
                        let _ = PostMessageW(state.owner, WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                }
            }
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_NCDESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut CapsuleState;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
                let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

#[allow(dead_code)]
fn _keep_swp_nosize() {
    let _ = SWP_NOSIZE;
}
