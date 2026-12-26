use serde::{Deserialize, Serialize};

use crate::omnibar::KAGI_SEARCH_TEMPLATE;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub enum ShareCrashReports {
    #[default]
    Never,
}

/// Browser settings with the Phase 1 privacy defaults locked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserSettings {
    pub search_template: String,
    pub auto_update_content_blockers: bool,
    pub share_crash_reports: ShareCrashReports,
    pub kagi_suggestions_enabled: bool,
    pub telemetry_enabled: bool,
}

impl Default for BrowserSettings {
    fn default() -> Self {
        Self {
            search_template: KAGI_SEARCH_TEMPLATE.to_string(),
            auto_update_content_blockers: false,
            share_crash_reports: ShareCrashReports::Never,
            kagi_suggestions_enabled: false,
            telemetry_enabled: false,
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
    }
}
