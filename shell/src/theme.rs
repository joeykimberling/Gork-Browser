use gork_core_types::settings::GlassBackdrop;
use windows::Win32::Foundation::COLORREF;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct Theme {
    pub dark: bool,
    pub window: COLORREF,
    pub omnibar: COLORREF,
    pub active_tab: COLORREF,
    pub text: COLORREF,
    pub secondary: COLORREF,
    pub hairline: COLORREF,
    pub accent: COLORREF,
    pub accent_bright: COLORREF,
    pub specular: COLORREF,
    pub close_hover: COLORREF,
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
                window: rgb(0x1A, 0x1C, 0x22),
                omnibar: rgb(0x2A, 0x2C, 0x34),
                active_tab: rgb(0x2E, 0x32, 0x3C),
                text: rgb(0xFF, 0xFF, 0xFF),
                secondary: rgb(0xAD, 0xAD, 0xAD),
                hairline: rgb(0xFF, 0xFF, 0xFF),
                accent: rgb(0x10, 0xCE, 0x6A),
                accent_bright: rgb(0x2E, 0xE8, 0x85),
                specular: rgb(0xFF, 0xFF, 0xFF),
                close_hover: rgb(0xE8, 0x11, 0x23),
                glass_clarity,
                backdrop,
            }
        } else {
            Self {
                dark,
                window: rgb(0xF8, 0xFA, 0xFD),
                omnibar: rgb(0xFF, 0xFF, 0xFF),
                active_tab: rgb(0xFF, 0xFF, 0xFF),
                text: rgb(0x1A, 0x1A, 0x1A),
                secondary: rgb(0x5F, 0x5F, 0x5F),
                hairline: rgb(0x1A, 0x1A, 0x1A),
                accent: rgb(0x10, 0xCE, 0x6A),
                accent_bright: rgb(0x2E, 0xE8, 0x85),
                specular: rgb(0xFF, 0xFF, 0xFF),
                close_hover: rgb(0xE8, 0x11, 0x23),
                glass_clarity,
                backdrop,
            }
        }
    }

    /// Card surface alpha. Clarity 0 → 0.28, 100 → 0.78 on dark glass.
    pub fn frost_alpha(self) -> f32 {
        let t = (self.glass_clarity as f32 / 100.0).clamp(0.0, 1.0);
        if self.dark {
            0.28 + t * 0.50
        } else {
            0.40 + t * 0.38
        }
    }

    pub fn card_fill_alpha(self) -> f32 {
        if self.dark {
            0.46 * (self.frost_alpha() / 0.59).clamp(0.55, 1.35)
        } else {
            0.56
        }
    }

    pub fn pill_fill_alpha(self) -> f32 {
        if self.dark {
            0.11
        } else {
            0.62
        }
    }

    pub fn pill_hover_alpha(self) -> f32 {
        if self.dark {
            0.17
        } else {
            0.74
        }
    }

    pub fn pill_active_alpha(self) -> f32 {
        if self.dark {
            0.20
        } else {
            0.82
        }
    }

    pub fn hairline_alpha(self) -> f32 {
        0.15
    }

    pub fn text_alpha(self) -> f32 {
        if self.dark {
            0.96
        } else {
            1.0
        }
    }

    pub fn secondary_alpha(self) -> f32 {
        if self.dark {
            0.68
        } else {
            0.72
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

/// Dark atmospheric fallback used when DWM acrylic is not compositing (CI / Server).
pub const FALLBACK_TOP: (u8, u8, u8) = (0x14, 0x18, 0x24);
pub const FALLBACK_MID: (u8, u8, u8) = (0x1C, 0x22, 0x30);
pub const FALLBACK_BOTTOM: (u8, u8, u8) = (0x0E, 0x12, 0x1A);
