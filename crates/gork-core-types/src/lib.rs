//! Platform-independent Gork Browser types.
//!
//! This crate is intentionally free of Win32, WebKit, HTTP clients, and
//! telemetry SDKs so it can be tested on Linux and Windows.

pub mod cli;
pub mod feedback;
pub mod layout;
pub mod omnibar;
pub mod settings;
pub mod tab_sleep;
pub mod tabs;
pub mod telemetry;
pub mod uia;

pub use cli::{parse_cli, CliArgs, CliError};
pub use feedback::{
    build_crash_payload, build_feedback_payload, redact_text, CrashReportDraft, EnvironmentInfo,
    FeedbackCategory, FeedbackDraft, FeedbackPayload, ReportKind, SendIntent,
};
pub use layout::{ChromeLayout, ContentRect, SidebarMode, TabLayout, WindowMetrics};
pub use omnibar::{domain_emphasis, resolve_omnibar, OmnibarResolution, KAGI_SEARCH_TEMPLATE};
pub use settings::{BrowserSettings, GlassBackdrop, SidebarModeSerde, TabLayoutSerde};
pub use tab_sleep::{TabSleepEvent, TabSleepPolicy, TabSleepState};
pub use tabs::{BrowserSession, Essential, Tab, TabId, Workspace};
pub use uia::{control_id, AutomationId};
