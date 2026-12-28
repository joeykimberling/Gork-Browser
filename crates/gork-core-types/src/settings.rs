use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::atomic_fs::atomic_write;
use crate::layout::{SidebarMode, TabLayout, SIDEBAR_EXPANDED_DIP};
use crate::omnibar::KAGI_SEARCH_TEMPLATE;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub enum ShareCrashReports {
    #[default]
    Never,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub enum AppearanceMode {
    Light,
    Dark,
    #[default]
    System,
}

impl AppearanceMode {
    pub fn cycle(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
            Self::System => "System",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub enum GlassBackdrop {
    /// Desktop Acrylic (`DWMSBT_TRANSIENTWINDOW`).
    #[default]
    Acrylic,
    /// Mica Alt (`DWMSBT_TABBEDWINDOW`).
    MicaAlt,
}

/// Browser settings with the Phase 1 privacy defaults locked.
///
/// `feedback_webhook_token` is held in memory only. Persist it in Windows
/// Credential Manager (or a local user secret store), never in JSON payloads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserSettings {
    pub search_template: String,
    pub auto_update_content_blockers: bool,
    pub share_crash_reports: ShareCrashReports,
    pub kagi_suggestions_enabled: bool,
    pub telemetry_enabled: bool,
    /// Local-only webhook URL. Empty by default; nothing is sent until the user
    /// configures a URL and clicks Send.
    #[serde(default)]
    pub feedback_webhook_url: String,
    /// Local-only bearer token. Never logged and never written into report JSON.
    #[serde(skip)]
    pub feedback_webhook_token: String,
    /// Glass Clarity: 0 = Clear, 100 = Frosted.
    #[serde(default = "default_glass_clarity")]
    pub glass_clarity: u8,
    #[serde(default)]
    pub glass_backdrop: GlassBackdrop,
    /// Light / Dark / System appearance override. System follows Windows.
    #[serde(default)]
    pub appearance: AppearanceMode,
    #[serde(default)]
    pub tab_layout: TabLayoutSerde,
    #[serde(default)]
    pub sidebar_mode: SidebarModeSerde,
    #[serde(default = "default_sidebar_width")]
    pub sidebar_width_dip: i32,
    #[serde(default)]
    pub never_send_crash_reports: bool,
    /// Built-in host/domain adblocker. Default on; list refresh is user-triggered.
    #[serde(default = "default_adblock_enabled")]
    pub adblock_enabled: bool,
    /// Global Shield default: Off / Standard / Aggressive.
    #[serde(default = "default_shield_mode")]
    pub shield_mode: String,
    /// Optional override URL for the Refresh Adblock List button. Empty uses the default list.
    #[serde(default)]
    pub adblock_list_url: String,
    /// Zen Compact Mode: webpage fills the 4 DIP bezel and the sidebar floats.
    #[serde(default)]
    pub compact_mode: bool,
    #[serde(default = "default_true")]
    pub compact_hide_sidebar: bool,
    #[serde(default = "default_true")]
    pub compact_hide_top_toolbar: bool,
    /// Left-edge hover strip in DIP. Clamped to 2..=8; default matches the 4 DIP bezel.
    #[serde(default = "default_compact_edge_zone")]
    pub compact_edge_zone_dip: i32,
    /// Optional Ask Gork HTTP endpoint. Empty by default; contacted only after Submit.
    #[serde(default)]
    pub ask_gork_endpoint: String,
    /// Block third-party cookies by default. Exceptions stay on this device.
    #[serde(default = "default_true")]
    pub block_third_party_cookies: bool,
    /// Per-site third-party cookie exceptions (`https://host` or host).
    #[serde(default)]
    pub third_party_cookie_exceptions: Vec<String>,
    /// Upgrade `http://` navigations to `https://` except local/LAN hosts.
    #[serde(default = "default_true")]
    pub https_first: bool,
    /// Block `window.open()` popups that have no user gesture.
    #[serde(default = "default_true")]
    pub block_popups: bool,
}

fn default_true() -> bool {
    true
}

fn default_compact_edge_zone() -> i32 {
    4
}

fn default_adblock_enabled() -> bool {
    true
}

fn default_shield_mode() -> String {
    "Standard".into()
}

fn default_glass_clarity() -> u8 {
    62
}

fn default_sidebar_width() -> i32 {
    SIDEBAR_EXPANDED_DIP
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub enum TabLayoutSerde {
    #[default]
    Vertical,
    Horizontal,
}

impl From<TabLayout> for TabLayoutSerde {
    fn from(value: TabLayout) -> Self {
        match value {
            TabLayout::Vertical => Self::Vertical,
            TabLayout::Horizontal => Self::Horizontal,
        }
    }
}

impl From<TabLayoutSerde> for TabLayout {
    fn from(value: TabLayoutSerde) -> Self {
        match value {
            TabLayoutSerde::Vertical => Self::Vertical,
            TabLayoutSerde::Horizontal => Self::Horizontal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub enum SidebarModeSerde {
    #[default]
    Expanded,
    Rail,
    Hidden,
}

impl From<SidebarMode> for SidebarModeSerde {
    fn from(value: SidebarMode) -> Self {
        match value {
            SidebarMode::Expanded => Self::Expanded,
            SidebarMode::Rail => Self::Rail,
            SidebarMode::Hidden => Self::Hidden,
        }
    }
}

impl From<SidebarModeSerde> for SidebarMode {
    fn from(value: SidebarModeSerde) -> Self {
        match value {
            SidebarModeSerde::Expanded => Self::Expanded,
            SidebarModeSerde::Rail => Self::Rail,
            SidebarModeSerde::Hidden => Self::Hidden,
        }
    }
}

impl Default for BrowserSettings {
    fn default() -> Self {
        Self {
            search_template: KAGI_SEARCH_TEMPLATE.to_string(),
            auto_update_content_blockers: false,
            share_crash_reports: ShareCrashReports::Never,
            kagi_suggestions_enabled: false,
            telemetry_enabled: false,
            feedback_webhook_url: String::new(),
            feedback_webhook_token: String::new(),
            glass_clarity: default_glass_clarity(),
            glass_backdrop: GlassBackdrop::Acrylic,
            appearance: AppearanceMode::System,
            tab_layout: TabLayoutSerde::Vertical,
            sidebar_mode: SidebarModeSerde::Expanded,
            sidebar_width_dip: SIDEBAR_EXPANDED_DIP,
            never_send_crash_reports: false,
            adblock_enabled: true,
            shield_mode: default_shield_mode(),
            adblock_list_url: String::new(),
            compact_mode: false,
            compact_hide_sidebar: true,
            compact_hide_top_toolbar: true,
            compact_edge_zone_dip: default_compact_edge_zone(),
            ask_gork_endpoint: String::new(),
            block_third_party_cookies: true,
            third_party_cookie_exceptions: Vec::new(),
            https_first: true,
            block_popups: true,
        }
    }
}

impl BrowserSettings {
    pub fn privacy_defaults_hold(&self) -> bool {
        self.search_template == KAGI_SEARCH_TEMPLATE
            && !self.auto_update_content_blockers
            && self.share_crash_reports == ShareCrashReports::Never
            && !self.kagi_suggestions_enabled
            && !self.telemetry_enabled
            && self.feedback_webhook_url.is_empty()
            && self.feedback_webhook_token.is_empty()
    }

    pub fn load_from_path(path: &Path) -> Self {
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut settings: Self = serde_json::from_str(&text).unwrap_or_default();
        settings.migrate_legacy_hidden_sidebar();
        settings.compact_edge_zone_dip =
            crate::compact::clamp_edge_zone_dip(settings.compact_edge_zone_dip);
        settings
    }

    /// Older profiles stored a permanently hidden sidebar. Compact Mode replaces
    /// that state: restore the expanded sidebar preference and enable Compact Mode.
    pub fn migrate_legacy_hidden_sidebar(&mut self) {
        if self.sidebar_mode == SidebarModeSerde::Hidden {
            self.compact_mode = true;
            self.sidebar_mode = SidebarModeSerde::Expanded;
        }
    }

    pub fn save_to_path(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into());
        atomic_write(path, &json)
    }

    pub fn settings_path(user_data_dir: &Path) -> std::path::PathBuf {
        user_data_dir.join("settings.json")
    }
}
