use gork_core_types::settings::GlassBackdrop;
use windows::Win32::Foundation::COLORREF;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub dark: bool,
    pub window: COLORREF,
    pub omnibar: COLORREF,
    pub active_tab: COLORREF,
    pub text: COLORREF,
    #[allow(dead_code)]
    pub secondary: COLORREF,
    pub hairline: COLORREF,
    pub accent: COLORREF,
    pub specular: COLORREF,
    pub glass_clarity: u8,
    #[allow(dead_code)]
    pub backdrop: GlassBackdrop,
}

impl Theme {
    pub fn system(glass_clarity: u8, backdrop: GlassBackdrop) -> Self {
        let dark = !apps_use_light_theme();
        if dark {
            Self {
                dark,
                window: rgb(0x20, 0x20, 0x20),
                omnibar: rgb(0x2B, 0x2B, 0x2B),
                active_tab: rgb(0x2D, 0x2D, 0x2D),
                text: rgb(0xF5, 0xF5, 0xF5),
                secondary: rgb(0xA6, 0xA6, 0xA6),
                hairline: rgb(0x3A, 0x3A, 0x3A),
                accent: rgb(0x60, 0xCD, 0xFF),
                specular: rgb(0xFF, 0xFF, 0xFF),
                glass_clarity,
                backdrop,
            }
        } else {
            Self {
                dark,
                window: rgb(0xF3, 0xF3, 0xF3),
                omnibar: rgb(0xFF, 0xFF, 0xFF),
                active_tab: rgb(0xFF, 0xFF, 0xFF),
                text: rgb(0x1A, 0x1A, 0x1A),
                secondary: rgb(0x5F, 0x5F, 0x5F),
                hairline: rgb(0xE5, 0xE5, 0xE5),
                accent: rgb(0x00, 0x5F, 0xB8),
                specular: rgb(0xFF, 0xFF, 0xFF),
                glass_clarity,
                backdrop,
            }
        }
    }

    pub fn frost_alpha(self) -> f32 {
        let t = (self.glass_clarity as f32 / 100.0).clamp(0.0, 1.0);
        if self.dark {
            0.28 + t * 0.50
        } else {
            0.40 + t * 0.45
        }
    }
}

pub fn apps_use_light_theme() -> bool {
    let mut data: u32 = 1;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            windows::core::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            windows::core::w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut data as *mut u32).cast()),
            Some(&mut size),
        )
    };
    if status.is_err() {
        return true;
    }
    data != 0
}

pub const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}
