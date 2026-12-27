//! Platform-independent Gork Browser types.
//!
//! This crate is intentionally free of Win32, WebKit, HTTP clients, and
//! telemetry SDKs so it can be tested on Linux and Windows.

pub mod ask_gork;
pub mod chrome_events;
pub mod cli;
pub mod crash_meta;
pub mod feedback;
pub mod layout;
pub mod omnibar;
pub mod passwords;
pub mod session_store;
pub mod settings;
pub mod shutdown;
pub mod sidebar;
pub mod tab_sleep;
pub mod tabs;
pub mod telemetry;
pub mod uia;
pub mod visual;

pub use ask_gork::{
    ask_gork_button_rects, ask_gork_dispatch_after_clipboard, ask_gork_visible_button_overlap,
    build_question_prompt, build_summarize_prompt, find_grok_tab, grok_handoff_status,
    grok_prompt_url, parse_session_record, plan_grok_handoff, session_record_json, truncate_chars,
    url_is_grok, AskGorkButtonRects, AskGorkDispatchResult, AskGorkMode, AskGorkState,
    AskGorkSubmitError, AskGorkSubmitKind, GrokAuthState, GrokHandoffPlan, GrokSessionRecord,
    PageContext, ASK_GORK_CALLBACK_TAB_ID, ASK_GORK_CLIPBOARD_ERROR, ASK_GORK_MAX_PAGE_CHARS,
    ASK_GORK_SESSION_FILE, GROK_QUERY_URL_MAX_BYTES, GROK_SIGN_IN_URL,
};
pub use chrome_events::{
    awake_visible_tabs, on_window_activate, reload_bypass_cache, sleep_event_for_tab,
    tab_index_for_vertical_click, tick_visible_awake_tab, ViewVisibilityAction,
};
pub use cli::{parse_cli, CliArgs, CliError};
pub use crash_meta::{
    read_crash_metadata, take_crash_metadata, utc_iso8601_from_unix, utc_iso8601_now,
    write_crash_metadata, CrashMetadata,
};
pub use feedback::{
    build_crash_payload, build_feedback_payload, redact_text, CrashReportDraft, EnvironmentInfo,
    FeedbackCategory, FeedbackDraft, FeedbackPayload, ReportKind, SendIntent,
};
pub use layout::{
    clamp_split_ratio, glance_layout, rect_contains, split_layout, ChromeLayout, ContentRect,
    GlanceLayout, SidebarMode, SplitLayout, TabLayout, WindowMetrics,
};
pub use omnibar::{domain_emphasis, resolve_omnibar, OmnibarResolution, KAGI_SEARCH_TEMPLATE};
pub use passwords::{
    redirect_origin_changed, url_is_https, PasswordDropdownRow, PasswordDropdownState,
};
pub use session_store::{
    clear_session, load_session, save_session, SessionFolderRecord, SessionSnapshot,
    SessionSplitRecord, SessionTabRecord,
};
pub use settings::{BrowserSettings, GlassBackdrop, SidebarModeSerde, TabLayoutSerde};
pub use shutdown::{
    d2d_target_outliving_hwnd_is_unsafe, hwnd_still_valid, may_create_d2d_hwnd_target,
    may_create_optical_glass, may_disconnect_all_uia_providers, may_return_uia_provider,
    may_unload_backend, must_notify_uia_provider_removed, must_release_d2d_hwnd_target,
    must_release_optical_glass, HwndTeardownPhase,
};
pub use sidebar::{
    action_slot_centers, clamp_tab_scroll, hit_test_liquid_sidebar, hit_test_sidebar,
    rail_icon_layout, sidebar_rows, tab_list_max_scroll, LiquidSidebarHit, SidebarHit, SidebarRow,
};
pub use tab_sleep::{TabSleepEvent, TabSleepPolicy, TabSleepState};
pub use tabs::{
    should_sync_omnibar, BrowserSession, Essential, GlancePreview, LiveNavUpdate, SplitPair,
    SplitPane, Tab, TabFolder, TabId, Workspace, GLANCE_CALLBACK_TAB_ID,
};
pub use uia::{control_id, AutomationId};
pub use visual::{
    chevron_points_left, chevron_segments, light_glass_tint_in_range, omnibar_text_rgb,
    ACCENT_EMERALD_RGB, ACTIVE_TAB_ACCENT_H_DIP, ACTIVE_TAB_ACCENT_W_DIP, BRAND_MARK_DIP,
    ESSENTIAL_ICON_DIP, LIGHT_GLASS_CARD_ALPHA, LIGHT_GLASS_PILL_ALPHA, LIGHT_GLASS_SHADOW_ALPHA,
    LIGHT_GLASS_TINT_MAX, LIGHT_GLASS_TINT_MIN, MODAL_GLASS_RADIUS_DIP, OMNIBAR_TEXT_DARK_RGB,
    OMNIBAR_TEXT_LIGHT_RGB, SPLIT_ACTIVE_INDICATOR_DIP, SPLIT_DIVIDER_GLASS_DIP,
};
