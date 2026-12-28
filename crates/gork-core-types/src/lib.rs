//! Platform-independent Gork Browser types.
//!
//! This crate is intentionally free of Win32, WebKit, HTTP clients, and
//! telemetry SDKs so it can be tested on Linux and Windows.

pub mod ask_gork;
pub mod atomic_fs;
pub mod autocomplete;
pub mod bookmarks;
pub mod boosts;
pub mod chrome_events;
pub mod cli;
pub mod command_palette;
pub mod compact;
pub mod containers;
pub mod crash_meta;
pub mod downloads;
pub mod feedback;
pub mod feeds;
pub mod gork_ui;
pub mod history;
pub mod import;
pub mod layout;
pub mod library;
pub mod live_folders;
pub mod omnibar;
pub mod passwords;
pub mod save_login;
pub mod session_store;
pub mod settings;
pub mod shortcuts;
pub mod shutdown;
pub mod sidebar;
pub mod site_origin;
pub mod tab_sleep;
pub mod tabs;
pub mod telemetry;
pub mod totp;
pub mod uia;
pub mod visual;
pub mod windows;

pub use ask_gork::{
    ask_gork_button_rects, ask_gork_dispatch_after_clipboard, ask_gork_visible_button_overlap,
    build_question_prompt, build_summarize_prompt, find_grok_tab, grok_handoff_status,
    grok_prompt_url, parse_session_record, plan_grok_handoff, session_record_json, truncate_chars,
    url_is_grok, AskGorkButtonRects, AskGorkDispatchResult, AskGorkMode, AskGorkState,
    AskGorkSubmitError, AskGorkSubmitKind, GrokAuthState, GrokHandoffPlan, GrokSessionRecord,
    PageContext, ASK_GORK_CALLBACK_TAB_ID, ASK_GORK_CLIPBOARD_ERROR, ASK_GORK_MAX_PAGE_CHARS,
    ASK_GORK_SESSION_FILE, GROK_QUERY_URL_MAX_BYTES, GROK_SIGN_IN_URL,
};
pub use autocomplete::{
    suggest, AutocompleteKind, AutocompleteState, AutocompleteSuggestion, AUTOCOMPLETE_LIMIT,
};
pub use bookmarks::{load_bookmarks, save_bookmarks, Bookmark, BookmarkFolder, BookmarkStore};
pub use boosts::{
    boost_applies_to_frame, boost_applies_to_page, boost_clear_script, boost_injection_script,
    load_boosts, save_boosts, Boost, BoostStore, BOOSTS_FILE,
};
pub use chrome_events::{
    awake_visible_tabs, on_window_activate, reload_bypass_cache, sleep_event_for_tab,
    tab_index_for_vertical_click, tick_visible_awake_tab, ViewVisibilityAction,
};
pub use cli::{parse_cli, CliArgs, CliError};
pub use command_palette::{
    fuzzy_score, palette_items, CommandPaletteState, PaletteAction, PaletteItem, PaletteKind,
};
pub use compact::{
    clamp_edge_zone_dip, CompactEscape, CompactEvent, CompactHolds, CompactReveal, CompactState,
    COMPACT_EDGE_ZONE_DEFAULT_DIP, COMPACT_HIDE_ANIM_MS, COMPACT_HIDE_GRACE_MS,
    COMPACT_REVEAL_ANIM_MS, COMPACT_SIDEBAR_EXIT_KEEP_DIP,
};
pub use containers::{
    load_containers, sanitize_container_id, save_containers, ContainerDef, ContainerStore,
    PersistencePolicy, CONTAINERS_FILE, DEFAULT_CONTAINER_ID,
};
pub use crash_meta::{
    read_crash_metadata, take_crash_metadata, utc_iso8601_from_unix, utc_iso8601_now,
    write_crash_metadata, CrashMetadata,
};
pub use downloads::{
    bind_runtime_download_id, download_row_action, download_row_at, is_risky_download,
    runtime_id_for_store, sanitize_download_filename, unique_download_path, DownloadRecord,
    DownloadRowAction, DownloadState, DownloadStore, DOWNLOADS_CAP, DOWNLOADS_FILE,
};
pub use feedback::{
    build_crash_payload, build_feedback_payload, redact_text, CrashReportDraft, EnvironmentInfo,
    FeedbackCategory, FeedbackDraft, FeedbackPayload, ReportKind, SendIntent,
};
pub use feeds::{live_folder_refresh_allowed, parse_feed, FeedItem, FeedParseError, ParsedFeed};
pub use gork_ui::{gork_ui_sender_allowed, GorkUiModal};
pub use history::{
    load_history, save_history, should_record_history, HistoryEntry, HistoryStore, HISTORY_CAP,
};
pub use import::{
    apply_imported_bookmarks, check_import_bytes, parse_chromium_bookmarks,
    parse_netscape_bookmarks, parse_password_csv, safe_import_path, ImportError, ImportedBookmark,
    ImportedPassword, IMPORT_MAX_BYTES,
};
pub use layout::{
    clamp_split_ratio, glance_layout, multi_split_layout, rect_contains, split_layout,
    ChromeLayout, ContentRect, GlanceLayout, MultiSplitLayout, SidebarMode, SplitDivider,
    SplitLayout, TabLayout, WindowMetrics,
};
pub use library::{
    library_apply_script, LibraryPasswordRow, LibraryState, LibraryTab, LIBRARY_CALLBACK_TAB_ID,
};
pub use live_folders::{
    load_live_folders, save_live_folders, LiveFolder, LiveFolderItem, LiveFolderStore,
    LIVE_FOLDERS_FILE,
};
pub use omnibar::{domain_emphasis, resolve_omnibar, OmnibarResolution, KAGI_SEARCH_TEMPLATE};
pub use passwords::{
    redirect_origin_changed, url_is_https, PasswordDropdownRow, PasswordDropdownState,
};
pub use save_login::{
    bind_native_login_origin, decide_save_login, load_never_save, save_never_save, LoginSubmission,
    NeverSaveStore, SaveLoginDecision, SavedLogin,
};
pub use session_store::{
    clear_session, load_session, load_session_or_default, save_session, should_restore_session,
    SessionCompactRecord, SessionEssentialRecord, SessionFolderRecord, SessionSnapshot,
    SessionSplitRecord, SessionTabRecord, SessionWorkspaceRecord, SESSION_VERSION,
};
pub use settings::{
    AppearanceMode, BrowserSettings, GlassBackdrop, SidebarModeSerde, TabLayoutSerde,
};
pub use shortcuts::{
    load_shortcuts, save_shortcuts, KeyChord, ShortcutCommand, ShortcutConflict, ShortcutStore,
    SHORTCUTS_FILE,
};
pub use shutdown::{
    d2d_target_outliving_hwnd_is_unsafe, hwnd_still_valid, may_create_d2d_hwnd_target,
    may_create_optical_glass, may_disconnect_all_uia_providers, may_return_uia_provider,
    may_unload_backend, must_notify_uia_provider_removed, must_release_d2d_hwnd_target,
    must_release_optical_glass, HwndTeardownPhase,
};
pub use sidebar::{
    action_slot_centers, clamp_tab_scroll, drop_target_at, hit_test_liquid_sidebar,
    hit_test_sidebar, rail_icon_layout, sidebar_rows, tab_list_max_scroll, LiquidSidebarHit,
    SidebarHit, SidebarRow,
};
pub use site_origin::{
    is_exact_origin_key, normalized_site_origin, site_origin, site_origins_match,
    url_is_http_or_https, SiteOrigin,
};
pub use tab_sleep::{TabSleepEvent, TabSleepPolicy, TabSleepState};
pub use tabs::{
    clamp_zoom, should_sync_omnibar, BrowserSession, DropTarget, Essential, GlancePreview,
    LiveNavUpdate, SplitLayoutKind, SplitPair, SplitPane, Tab, TabFolder, TabId, Workspace,
    ESSENTIALS_CAP, FOLDER_DEPTH_CAP, GLANCE_CALLBACK_TAB_ID, WORKSPACE_ICONS, ZOOM_MAX, ZOOM_MIN,
    ZOOM_STEP,
};
pub use totp::{parse_otpauth_or_base32, totp_now, TotpCode, TotpParams};
pub use uia::{control_id, AutomationId};
pub use visual::{
    ask_gork_popover_rect, chevron_points_left, chevron_segments, clamp_rect_inside,
    contrast_ratio, light_glass_tint_in_range, modal_fill_rgb, omnibar_fill_rgb, omnibar_text_rgb,
    opaque_fallback_allowed, passwords_popover_rect, popover_below_omnibar, primary_ink_rgb,
    rects_intersect, relative_luminance, secondary_ink_rgb, settings_modal_button_rects,
    settings_modal_buttons_overlap, settings_modal_rect, split_layout_is_usable,
    split_pane_visibility, SettingsModalButtonRects, SplitPaneVisibility, ACCENT_EMERALD_RGB,
    ACTIVE_TAB_ACCENT_H_DIP, ACTIVE_TAB_ACCENT_W_DIP, ASK_GORK_HEIGHT_DIP,
    BRAND_ACCENT_DARK_BRIGHT_RGB, BRAND_ACCENT_DARK_RGB, BRAND_ACCENT_LIGHT_BRIGHT_RGB,
    BRAND_ACCENT_LIGHT_RGB, BRAND_MARK_DIP, CAPTION_HOVER_OPACITY, CAPTION_IDLE_OPACITY,
    DARK_ACTIVE_TAB_ALPHA, DARK_GLASS_CARD_ALPHA, DARK_GLASS_TINT_ALPHA, DARK_GLASS_TINT_RGB,
    DARK_HAIRLINE_ALPHA, DARK_HOVER_PILL_ALPHA, DARK_PRIMARY_TEXT_ALPHA, DARK_SECONDARY_TEXT_ALPHA,
    DARK_TILE_FILL_ALPHA, DARK_TILE_HOVER_ALPHA, DCOMP_HWND_TARGET_TOPMOST, ESSENTIAL_ICON_DIP,
    INK_PRIMARY_DARK_RGB, INK_PRIMARY_LIGHT_RGB, INK_SECONDARY_DARK_RGB, INK_SECONDARY_LIGHT_RGB,
    LIGHT_ACTIVE_TAB_ALPHA, LIGHT_GLASS_CARD_ALPHA, LIGHT_GLASS_PILL_ALPHA,
    LIGHT_GLASS_PILL_WALLPAPER_ALPHA, LIGHT_GLASS_SHADOW_ALPHA, LIGHT_GLASS_SPECULAR_ALPHA,
    LIGHT_GLASS_TINT_MAX, LIGHT_GLASS_TINT_MIN, LIGHT_GLASS_TINT_RGB, LIGHT_HAIRLINE_ALPHA,
    LIGHT_HOVER_PILL_ALPHA, LIGHT_PRIMARY_TEXT_ALPHA, LIGHT_SECONDARY_TEXT_ALPHA,
    LIGHT_TILE_FILL_ALPHA, LIGHT_TILE_HOVER_ALPHA, MAIN_WINDOW_DCOMP_TARGET,
    MAIN_WINDOW_HBRBACKGROUND_NULL, MAIN_WINDOW_HWND_RENDER_TARGET, MAIN_WINDOW_LAYERED,
    MAIN_WINDOW_NOREDIRECTIONBITMAP, MAIN_WINDOW_PREMULTIPLIED_ALPHA, MODAL_BORDER_DARK_RGB,
    MODAL_BORDER_LIGHT_RGB, MODAL_EXTEND_DWM_GLASS, MODAL_FILL_DARK_ALPHA, MODAL_FILL_DARK_RGB,
    MODAL_FILL_LIGHT_ALPHA, MODAL_FILL_LIGHT_RGB, MODAL_GLASS_RADIUS_DIP, MODAL_WINDOW_INSET_DIP,
    OMNIBAR_EDIT_AUTOHSCROLL, OMNIBAR_EDIT_MULTILINE, OMNIBAR_FILL_DARK_RGB,
    OMNIBAR_FILL_LIGHT_RGB, OMNIBAR_TEXT_DARK_RGB, OMNIBAR_TEXT_LIGHT_RGB,
    OMNIBAR_URL_ELLIPSIS_TRIM, OMNIBAR_URL_NO_WRAP, PASSWORDS_HEIGHT_DIP,
    PILL_BUTTON_PRIMARY_FILL_RGB, PILL_BUTTON_PRIMARY_PRESSED_RGB, PILL_BUTTON_PRIMARY_TEXT_RGB,
    PILL_BUTTON_RADIUS_DIP, PILL_BUTTON_SECONDARY_BORDER_RGB, PILL_BUTTON_SECONDARY_FILL_RGB,
    PILL_BUTTON_SECONDARY_TEXT_RGB, PILL_GLASS_ALPHA, POPOVER_GAP_DIP, SETTINGS_ABOUT_BUTTON_ID,
    SETTINGS_CLEAR_PASSWORDS_MIN_WIDTH_DIP, SETTINGS_HEIGHT_DIP, SETTINGS_IMPORT_CSV_WIDTH_DIP,
    SETTINGS_SAVE_BUTTON_ID, SIDEBAR_GLASS_ALPHA, SPECULAR_LIGHT_ANGLE_DEG, SPECULAR_RIM_ALPHA,
    SPLIT_ACTIVE_INDICATOR_DIP, SPLIT_DIVIDER_GLASS_DIP, VIEWPORT_BACKDROP_DARK_RGB,
    VIEWPORT_BACKDROP_LIGHT_RGB, VIEWPORT_CONTENT_ALPHA,
};
pub use windows::{promote_little_gork, CloseOutcome, WindowKind, WindowRecord, WindowRegistry};
