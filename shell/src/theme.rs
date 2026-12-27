use gork_core_types::settings::{AppearanceMode, GlassBackdrop};
use windows::Win32::Foundation::COLORREF;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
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
        Self::resolve(glass_clarity, backdrop, AppearanceMode::System)
    }

    pub fn resolve(glass_clarity: u8, backdrop: GlassBackdrop, appearance: AppearanceMode) -> Self {
        let dark = match appearance {
            AppearanceMode::Dark => true,
            AppearanceMode::Light => false,
            AppearanceMode::System => !apps_use_light_theme(),
        };
        if dark {
            Self {
                dark,
                window: rgb(0x12, 0x16, 0x1C),
                omnibar: rgb(0x12, 0x16, 0x1C),
                active_tab: rgb(0xFF, 0xFF, 0xFF),
                text: rgb(0xF7, 0xF6, 0xFB),
                secondary: rgb(0xF7, 0xF6, 0xFB),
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
                window: rgb(0xF4, 0xF6, 0xFA),
                omnibar: rgb(0xF4, 0xF6, 0xFA),
                active_tab: rgb(0xFF, 0xFF, 0xFF),
                text: rgb(0x15, 0x14, 0x1A),
                secondary: rgb(0x15, 0x14, 0x1A),
                hairline: rgb(0x00, 0x00, 0x00),
                accent: rgb(0x0E, 0xA8, 0x58),
                accent_bright: rgb(0x10, 0xCE, 0x6A),
                specular: rgb(0xFF, 0xFF, 0xFF),
                close_hover: rgb(0xE8, 0x11, 0x23),
                glass_clarity,
                backdrop,
            }
        }
    }

    /// Card surface alpha. Light glass stays in the airy 22–32% band.
    #[allow(dead_code)]
    pub fn frost_alpha(self) -> f32 {
        let t = (self.glass_clarity as f32 / 100.0).clamp(0.0, 1.0);
        if self.dark {
            0.28 + t * 0.50
        } else {
            0.22 + t * 0.10
        }
    }

    pub fn card_fill_alpha(self) -> f32 {
        let clarity = (self.glass_clarity as f32 / 100.0).clamp(0.0, 1.0);
        if self.dark {
            (gork_core_types::DARK_GLASS_TINT_ALPHA + clarity * 0.12).min(0.72)
        } else {
            (gork_core_types::SIDEBAR_GLASS_ALPHA - clarity * 0.08).max(0.28)
        }
    }

    pub fn pill_fill_alpha(self) -> f32 {
        if self.dark {
            gork_core_types::DARK_TILE_FILL_ALPHA
        } else {
            gork_core_types::LIGHT_TILE_FILL_ALPHA
        }
    }

    pub fn pill_hover_alpha(self) -> f32 {
        if self.dark {
            gork_core_types::DARK_HOVER_PILL_ALPHA
        } else {
            gork_core_types::LIGHT_HOVER_PILL_ALPHA
        }
    }

    pub fn pill_active_alpha(self) -> f32 {
        if self.dark {
            gork_core_types::DARK_ACTIVE_TAB_ALPHA
        } else {
            gork_core_types::LIGHT_ACTIVE_TAB_ALPHA
        }
    }

    pub fn hairline_alpha(self) -> f32 {
        if self.dark {
            gork_core_types::DARK_HAIRLINE_ALPHA
        } else {
            gork_core_types::LIGHT_HAIRLINE_ALPHA
        }
    }

    pub fn glass_fill(self) -> D2D1_COLOR_F {
        let (r, g, b) = if self.dark {
            gork_core_types::DARK_GLASS_TINT_RGB
        } else {
            gork_core_types::LIGHT_GLASS_TINT_RGB
        };
        D2D1_COLOR_F {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: self.card_fill_alpha(),
        }
    }

    pub fn tile_fill(self, hover: bool) -> D2D1_COLOR_F {
        let alpha = if hover {
            if self.dark {
                gork_core_types::DARK_TILE_HOVER_ALPHA
            } else {
                gork_core_types::LIGHT_TILE_HOVER_ALPHA
            }
        } else {
            self.pill_fill_alpha()
        };
        if self.dark {
            D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: alpha,
            }
        } else {
            D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: alpha,
            }
        }
    }

    pub fn omnibar_text(self) -> COLORREF {
        let (r, g, b) = gork_core_types::omnibar_text_rgb(self.dark);
        rgb(r, g, b)
    }

    pub fn omnibar_fill(self) -> COLORREF {
        let (r, g, b) = gork_core_types::omnibar_fill_rgb(self.dark);
        rgb(r, g, b)
    }

    pub fn primary_ink(self) -> COLORREF {
        let (r, g, b) = gork_core_types::primary_ink_rgb(self.dark);
        rgb(r, g, b)
    }

    pub fn secondary_ink(self) -> COLORREF {
        let (r, g, b) = gork_core_types::secondary_ink_rgb(self.dark);
        rgb(r, g, b)
    }

    pub fn text_alpha(self) -> f32 {
        if self.dark {
            gork_core_types::DARK_PRIMARY_TEXT_ALPHA
        } else {
            gork_core_types::LIGHT_PRIMARY_TEXT_ALPHA
        }
    }

    pub fn secondary_alpha(self) -> f32 {
        if self.dark {
            gork_core_types::DARK_SECONDARY_TEXT_ALPHA
        } else {
            gork_core_types::LIGHT_SECONDARY_TEXT_ALPHA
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

/// Atmospheric fallback used when DWM acrylic is not compositing (CI / Server).
pub const FALLBACK_TOP: (u8, u8, u8) = (0x14, 0x18, 0x24);
pub const FALLBACK_MID: (u8, u8, u8) = (0x1C, 0x22, 0x30);
pub const FALLBACK_BOTTOM: (u8, u8, u8) = (0x0E, 0x12, 0x1A);
pub const LIGHT_FALLBACK_TOP: (u8, u8, u8) = (0xF7, 0xFA, 0xFD);
pub const LIGHT_FALLBACK_MID: (u8, u8, u8) = (0xEE, 0xF3, 0xF9);
pub const LIGHT_FALLBACK_BOTTOM: (u8, u8, u8) = (0xE4, 0xEC, 0xF5);
