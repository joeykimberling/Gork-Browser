use std::cell::RefCell;
use std::collections::HashMap;
use std::env;
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use gork_adblock::{AdblockRuntime, ShieldMode};
use gork_backend::{default_backend_candidates, Backend, BackendConfig, BackendLibrary};
use gork_backend_sys::GorkViewCallbacks;
use gork_core_types::ask_gork::{
    ask_gork_dispatch_after_clipboard, grok_handoff_status, plan_grok_handoff,
    AskGorkDispatchResult, AskGorkMode, AskGorkState, GrokAuthState, GrokHandoffPlan,
    ASK_GORK_CALLBACK_TAB_ID, ASK_GORK_CLIPBOARD_ERROR, GROK_SIGN_IN_URL,
};
use gork_core_types::chrome_events::{on_window_activate, ViewVisibilityAction};
use gork_core_types::layout::{
    SidebarMode, TabLayout, WindowMetrics, DEFAULT_ESSENTIALS, DEFAULT_WINDOW_HEIGHT_DIP,
    DEFAULT_WINDOW_WIDTH_DIP, MIN_WINDOW_HEIGHT_DIP, MIN_WINDOW_WIDTH_DIP, SIDEBAR_FOOTER_DIP,
    VIEWPORT_CLIP_RADIUS_DIP,
};
use gork_core_types::passwords::{PasswordDropdownRow, PasswordDropdownState};
use gork_core_types::settings::BrowserSettings;
use gork_core_types::sidebar::clamp_tab_scroll;
use gork_core_types::tabs::GLANCE_CALLBACK_TAB_ID;
use gork_core_types::uia::{control_id, AutomationId};
use gork_core_types::{
    apply_imported_bookmarks, boost_clear_script, boost_injection_script, clear_session,
    library_apply_script, load_bookmarks, load_boosts, load_history, load_live_folders,
    load_session, load_shortcuts, parse_chromium_bookmarks, parse_cli, parse_netscape_bookmarks,
    parse_password_csv, resolve_omnibar, save_bookmarks, save_boosts, save_history,
    save_live_folders, save_session, save_shortcuts, should_restore_session, should_sync_omnibar,
    AutocompleteState, BookmarkStore, Boost, BoostStore, BrowserSession, CliArgs, EnvironmentInfo,
    HistoryStore, KeyChord, LibraryPasswordRow, LibraryState, LibraryTab, LiveFolderStore,
    ShortcutCommand, ShortcutStore, SplitPane, TabId, WindowKind, WindowRegistry,
    LIBRARY_CALLBACK_TAB_ID, WORKSPACE_ICONS,
};
use gork_passwords::{
    detect_apple_passwords, normalized_https_origin, origins_match, zeroize_string,
    ApplePasswordsStatus, PasswordVault,
};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateRoundRectRgn, CreateSolidBrush, DeleteObject, EndPaint,
    InvalidateRect, RedrawWindow, SetWindowRgn, UpdateWindow, HBRUSH, HFONT, HRGN, PAINTSTRUCT,
    RDW_ALLCHILDREN, RDW_FRAME, RDW_INVALIDATE, RDW_UPDATENOW,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    VIRTUAL_KEY, VK_A, VK_B, VK_C, VK_CONTROL, VK_D, VK_DOWN, VK_E, VK_ESCAPE, VK_F, VK_G, VK_H,
    VK_J, VK_K, VK_L, VK_LEFT, VK_MENU, VK_N, VK_P, VK_Q, VK_R, VK_RETURN, VK_RIGHT, VK_S,
    VK_SHIFT, VK_T, VK_TAB, VK_U, VK_UP, VK_V, VK_W,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateAcceleratorTableW, CreateWindowExW, DefWindowProcW, DestroyAcceleratorTable,
    DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW, GetWindowRect, IsChild, IsIconic,
    IsWindowVisible, IsZoomed, KillTimer, LoadCursorW, MoveWindow, PeekMessageW, PostQuitMessage,
    RegisterClassW, SendMessageW, SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow,
    TranslateAcceleratorW, TranslateMessage, ACCEL, CREATESTRUCTW, CS_HREDRAW, CS_VREDRAW,
    CW_USEDEFAULT, FALT, FCONTROL, FSHIFT, FVIRTKEY, GWLP_USERDATA, HACCEL, HMENU, HTCLIENT,
    HTCLOSE, HTMAXBUTTON, HTMINBUTTON, IDC_ARROW, IDC_SIZENS, IDC_SIZEWE, MINMAXINFO, MSG,
    PM_REMOVE, SWP_FRAMECHANGED, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE,
    SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, SW_SHOW, WA_INACTIVE, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_ACTIVATE, WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND,
    WM_GETMINMAXINFO, WM_GETOBJECT, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_MOUSEWHEEL, WM_MOVE, WM_NCACTIVATE, WM_NCCALCSIZE, WM_NCCREATE, WM_NCDESTROY, WM_NCHITTEST,
    WM_NCPAINT, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR, WM_SETFONT, WM_SETTINGCHANGE, WM_SIZE,
    WM_TIMER, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
    WS_EX_TRANSPARENT, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_OVERLAPPEDWINDOW, WS_SYSMENU, WS_TABSTOP,
    WS_THICKFRAME, WS_VISIBLE, WS_VSCROLL,
};

use crate::ask_gork::{
    load_auth, save_auth, AskGorkDropdown, WM_ASK_GORK_CLOSED, WM_ASK_GORK_CONFIRM_SIGN_IN,
    WM_ASK_GORK_MODE_GENERAL, WM_ASK_GORK_MODE_THIS_PAGE, WM_ASK_GORK_SIGN_IN, WM_ASK_GORK_SUBMIT,
    WM_ASK_GORK_SUMMARIZE,
};
use crate::backend_ffi::{autofill_credentials, extract_page_context};
use crate::chrome::{ChromePainter, HoverTarget};
use crate::crash_handler;
use crate::crash_ui::{
    clear_crash_marker, previous_session_crashed, show_dialog, write_crash_marker, CrashOpen,
    WM_CRASH_FRESH, WM_CRASH_NEVER, WM_CRASH_RESTORE,
};
use crate::credentials::load_token;
use crate::feedback_ui::{FeedbackModal, FeedbackOpen};
use crate::glance::{GlanceChrome, WM_GLANCE_CLOSE, WM_GLANCE_EXPAND, WM_GLANCE_SPLIT};
use crate::icon::apply_window_icons;
use crate::layout::{
    compute_view_placement, content_rect_to_view, dip_rect_contains_px, px_to_dip,
    split_ratio_from_pointer,
};
use crate::library_ui::{pick_import_file, LibraryWindow};
use crate::little_gork::{
    LittleGorkWindow, PromotePayload, WM_LITTLE_GORK_CLOSED, WM_LITTLE_GORK_PROMOTE,
};
use crate::live_folder_http::{
    LiveFolderFetch, LiveFolderPayload, WM_LIVE_FOLDER_DONE, WM_LIVE_FOLDER_ERROR,
};
use crate::omnibar_modal::{OmnibarModal, WM_OMNIBAR_CLOSED, WM_OMNIBAR_NAVIGATE};
use crate::optical_glass::OpticalGlass;
use crate::passwords_ui::{
    PasswordsDropdown, WM_PASSWORDS_AUTOFILL_TOTP, WM_PASSWORDS_CLOSED, WM_PASSWORDS_COPY_TOTP,
    WM_PASSWORDS_MOVE, WM_PASSWORDS_SELECT,
};
use crate::settings_ui::{
    SettingsWindow, WM_ADBLOCK_UPDATED, WM_PASSWORDS_VAULT_CLEARED, WM_SETTINGS_SAVED,
};
use crate::sidebar::{hit_test_sidebar_px, hover_target_px, SidebarClick};
use crate::theme::Theme;
use crate::titlebar::{apply_backdrop, handle_ncactivate, handle_nccalcsize, hit_test, scale};
use crate::ui_assets::{
    ask_gork_page_url, library_page_url, parse_gork_ui, query_get, settings_page_url,
    write_bundled_ui, SETTINGS_CALLBACK_TAB_ID,
};
use crate::uia::handle_getobject;
use crate::winutil::{read_hwnd_text, set_hwnd_text};
use crate::workspace_rename::{WorkspaceRename, WM_WORKSPACE_RENAME, WM_WORKSPACE_RENAME_CLOSED};

const CLASS: PCWSTR = w!("GorkBrowserWindow");
/// Win11 / Server 2025 DWM Acrylic ignores `WS_POPUP` and falls back to opaque gray.
/// `WS_OVERLAPPEDWINDOW` keeps `WS_CAPTION` so the compositor attaches; `WM_NCCALCSIZE`
/// still strips the standard frame.
const MAIN_WINDOW_STYLE: WINDOW_STYLE = WINDOW_STYLE(
    WS_OVERLAPPEDWINDOW.0
        | WS_CAPTION.0
        | WS_THICKFRAME.0
        | WS_MINIMIZEBOX.0
        | WS_MAXIMIZEBOX.0
        | WS_SYSMENU.0
        | WS_CLIPCHILDREN.0
        | WS_CLIPSIBLINGS.0
        | WS_VISIBLE.0,
);
const WM_MOUSELEAVE: u32 = 0x02A3;
const OVERLAY_CLASS: PCWSTR = w!("GorkSidebarOverlay");
const IDLE_TIMER: usize = 1;
const COMPACT_TIMER: usize = 2;
const SESSION_TIMER: usize = 3;
const WM_FIND_COUNT: u32 = 0x8052;
const WM_LOADING_CHANGED: u32 = 0x8006;
const WM_URL_CHANGED: u32 = 0x8016;
const WM_TITLE_CHANGED: u32 = 0x8017;
const WM_PHASE10_LOGIN: u32 = 0x8066;
const WM_PHASE10_SELECTION: u32 = 0x8067;

thread_local! {
    static BROWSER_WINDOWS: RefCell<Vec<(isize, *mut App)>> = const { RefCell::new(Vec::new()) };
    static WINDOW_REGISTRY: RefCell<WindowRegistry> = RefCell::new(WindowRegistry::new());
    static ACCEL_TABLE: RefCell<HACCEL> = const { RefCell::new(HACCEL(std::ptr::null_mut())) };
    static LAST_APP: RefCell<*mut App> = const { RefCell::new(std::ptr::null_mut()) };
    static CURRENT_SHORTCUTS: RefCell<ShortcutStore> = RefCell::new(ShortcutStore::defaults());
}

struct NavTextPayload {
    tab_id: u64,
    view: usize,
    text: String,
}

struct LoginCapturePayload {
    origin: String,
    body: String,
}

struct App {
    hwnd: HWND,
    args: CliArgs,
    session: BrowserSession,
    settings: BrowserSettings,
    adblock: AdblockRuntime,
    shield_ui: Option<crate::shield_ui::ShieldPopover>,
    shield_cycling: bool,
    theme: Theme,
    painter: ChromePainter,
    optical: OpticalGlass,
    omnibar: HWND,
    vertical_strip: HWND,
    horizontal_strip: HWND,
    backend_lib: Option<BackendLibrary>,
    backend: Option<Backend>,
    views: HashMap<TabId, ViewHandleWrap>,
    user_data_dir: PathBuf,
    feedback: Option<FeedbackModal>,
    omnibar_modal: Option<OmnibarModal>,
    workspace_rename: Option<WorkspaceRename>,
    settings_ui: Option<SettingsWindow>,
    overlay: HWND,
    compact_ui: Option<crate::compact_overlay::CompactOverlay>,
    toast: Option<crate::toast::ToastOverlay>,
    find_bar: Option<crate::find_bar::FindBar>,
    find_active: u32,
    webkit_resize_calls: u32,
    loading: bool,
    shutdown_done: bool,
    callback_ctxs: HashMap<TabId, *mut ViewCallbackCtx>,
    glance_view: Option<ViewHandleWrap>,
    glance_ctx: *mut ViewCallbackCtx,
    glance_container: String,
    glance_private: bool,
    glance_chrome: Option<GlanceChrome>,
    split_dragging: bool,
    split_drag_vertical: bool,
    command_palette: Option<crate::command_palette_modal::CommandPaletteModal>,
    downloads: gork_core_types::DownloadStore,
    downloads_ui: Option<crate::downloads_popup::DownloadsPopup>,
    download_runtime_ids: HashMap<u64, u64>,
    pip: Option<crate::pip_window::PipWindow>,
    pip_view: Option<ViewHandleWrap>,
    pip_ctx: *mut ViewCallbackCtx,
    pip_source: Option<TabId>,
    pip_muted_source: bool,
    media_tab: Option<TabId>,
    phase9_ctx: *mut Phase9Ctx,
    hover: HoverTarget,
    tab_scroll: i32,
    ui_font: HFONT,
    edit_brush: HBRUSH,
    tracking_mouse: bool,
    ask_gork: AskGorkState,
    ask_gork_ui: Option<AskGorkDropdown>,
    grok_view: Option<ViewHandleWrap>,
    grok_ctx: *mut ViewCallbackCtx,
    grok_session_open: bool,
    settings_view: Option<ViewHandleWrap>,
    settings_ctx: *mut ViewCallbackCtx,
    ask_gork_view: Option<ViewHandleWrap>,
    ask_gork_view_ctx: *mut ViewCallbackCtx,
    passwords: PasswordDropdownState,
    passwords_ui: Option<PasswordsDropdown>,
    passwords_vault: Option<PasswordVault>,
    password_match_indices: Vec<usize>,
    history: HistoryStore,
    bookmarks: BookmarkStore,
    autocomplete: AutocompleteState,
    autocomplete_ui: Option<crate::autocomplete_ui::AutocompleteOverlay>,
    session_dirty: bool,
    drag_tab: Option<TabId>,
    drag_start: (i32, i32),
    dragging: bool,
    find_cb_ctx: *mut FindCountCtx,
    find_generation: u32,
    find_tab: Option<TabId>,
    persistence: gork_core_types::PersistencePolicy,
    security: crate::security_runtime::SecurityRuntime,
    https_first_upgrades: HashMap<TabId, String>,
    containers: gork_core_types::ContainerStore,
    never_save: gork_core_types::NeverSaveStore,
    save_login_ui: Option<crate::save_login_ui::SaveLoginPopup>,
    pending_login: Option<gork_core_types::LoginSubmission>,
    ask_memory: gork_core_types::ask_gork::AskGorkMemory,
    ask_stream: Option<crate::ask_gork_http::AskGorkStream>,
    ask_stream_generation: u64,
    ask_stream_tab: Option<TabId>,
    phase10_ctx: *mut Phase10Ctx,
    security_ctx: *mut Phase10Ctx,
    library: LibraryState,
    library_ui: Option<LibraryWindow>,
    library_view: Option<ViewHandleWrap>,
    library_ctx: *mut ViewCallbackCtx,
    boosts: BoostStore,
    shortcuts: ShortcutStore,
    live_folders: LiveFolderStore,
    live_fetch: Option<LiveFolderFetch>,
    little_gork: Option<LittleGorkWindow>,
    little_gork_id: Option<u64>,
    window_id: u64,
}

struct Phase10Ctx {
    hwnd: HWND,
}

struct FindCountCtx {
    hwnd: HWND,
}

struct ViewCallbackCtx {
    hwnd: HWND,
    tab_id: AtomicU64,
    view: AtomicUsize,
}

struct Phase9Ctx {
    hwnd: HWND,
}

const WM_GLANCE_REQUEST: u32 = 0x8018;
const WM_DOWNLOAD_EVENT: u32 = 0x8019;
const WM_SECURITY_EVENT: u32 = 0x8075;
const WM_MEDIA_EVENT: u32 = 0x8020;

struct GlanceRequestPayload {
    url: String,
    view: usize,
}

struct MediaEventPayload {
    view: usize,
    audible: i32,
    muted: i32,
}

struct DownloadEventPayload {
    id: u64,
    state: i32,
    url: String,
    filename: String,
    path: String,
    received: u64,
    total: u64,
}

#[derive(Clone, Copy)]
struct ViewHandleWrap(gork_backend::ViewHandle);

pub fn run() -> windows::core::Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    let args = parse_cli(env::args().skip(1)).unwrap_or_else(|err| {
        eprintln!("{err}");
        std::process::exit(2);
    });

    let user_data_dir = args
        .user_data_dir
        .clone()
        .unwrap_or_else(default_user_data_dir);
    let _ = std::fs::create_dir_all(&user_data_dir);
    let dump_dir = args
        .crash_dump_dir
        .clone()
        .unwrap_or_else(|| user_data_dir.join("crashes"));
    crash_handler::install(
        dump_dir,
        user_data_dir.clone(),
        args.qa_mode,
        args.private_window,
    );

    if args.qa_crash_ui {
        crash_handler::trigger_qa_crash("qa-crash-ui");
    }

    if let Some(report) = args.qa_adblock_verify.clone() {
        let code = crate::qa_adblock::run(&report, &user_data_dir);
        std::process::exit(code);
    }

    unsafe {
        register_class()?;
        register_overlay()?;
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS,
            if args.private_window {
                w!("Gork Browser (Private)")
            } else {
                w!("Gork Browser")
            },
            MAIN_WINDOW_STYLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            DEFAULT_WINDOW_WIDTH_DIP,
            DEFAULT_WINDOW_HEIGHT_DIP,
            HWND::default(),
            HMENU::default(),
            GetModuleHandleW(None)?,
            Some(&args as *const CliArgs as *const _),
        )?;

        let mut app = Box::new(App::new(hwnd, args.clone(), user_data_dir)?);
        app.window_id = WINDOW_REGISTRY.with(|registry| {
            registry.borrow_mut().open(
                if args.private_window {
                    WindowKind::Private
                } else {
                    WindowKind::Main
                },
                args.private_window,
                "personal",
            )
        });
        let raw = Box::into_raw(app);
        set_app(hwnd, raw);
        register_browser_window(hwnd, raw);
        if let Some(app) = app_mut(hwnd) {
            app.bootstrap()?;
        }

        let _ = ShowWindow(hwnd, SW_SHOW);
        // DWM Acrylic turns opaque #C5C5C6 while the HWND is inactive. Force
        // foreground/active before capture and re-apply the backdrop.
        let _ = SetForegroundWindow(hwnd);
        if let Some(app) = app_mut(hwnd) {
            apply_backdrop(hwnd, app.theme.dark, app.settings.glass_backdrop);
        }
        if let Some(app) = app_mut(hwnd) {
            CURRENT_SHORTCUTS.with(|slot| *slot.borrow_mut() = app.shortcuts.clone());
        }
        let accel = create_accelerators();
        ACCEL_TABLE.with(|slot| *slot.borrow_mut() = accel);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).into() {
            let target = browser_hwnd_for_message(&msg).unwrap_or(hwnd);
            let focus = GetFocus();
            let for_main = msg.hwnd == target
                || IsChild(target, msg.hwnd).as_bool()
                || focus == target
                || (!focus.0.is_null() && IsChild(target, focus).as_bool());
            if msg.message == WM_KEYDOWN && msg.wParam.0 as u16 == VK_ESCAPE.0 {
                if let Some(app) = app_mut(target) {
                    if app.passwords.open && passwords_escape_scope(target, &msg, app) {
                        app.dismiss_passwords();
                        continue;
                    }
                    if app.ask_gork.open && ask_gork_escape_scope(target, &msg, app) {
                        app.dismiss_ask_gork();
                        continue;
                    }
                    if app.session.glance.is_some() && glance_escape_scope(target, &msg, app) {
                        app.dismiss_glance();
                        continue;
                    }
                    if app.settings_ui.is_some() {
                        app.close_settings_view();
                        continue;
                    }
                    if app.library.open {
                        app.close_library();
                        continue;
                    }
                }
            }
            if msg.message == WM_KEYDOWN {
                if let Some(app) = app_mut(target) {
                    if app.passwords.open && passwords_escape_scope(target, &msg, app) {
                        match msg.wParam.0 as u16 {
                            vk if vk == VK_DOWN.0 => {
                                app.move_passwords_selection(true);
                                continue;
                            }
                            vk if vk == VK_UP.0 => {
                                app.move_passwords_selection(false);
                                continue;
                            }
                            vk if vk == VK_RETURN.0 => {
                                app.autofill_selected_password();
                                continue;
                            }
                            _ => {}
                        }
                    }
                }
            }
            let accel = ACCEL_TABLE.with(|slot| *slot.borrow());
            if for_main
                && !accel.0.is_null()
                && TranslateAcceleratorW(target, accel, &msg as *const MSG) != 0
            {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        ACCEL_TABLE.with(|slot| {
            let accel = *slot.borrow();
            if !accel.0.is_null() {
                let _ = DestroyAcceleratorTable(accel);
            }
        });
        crate::uia::disconnect_all_providers();
        let leftover = BROWSER_WINDOWS.with(|windows| windows.borrow().clone());
        for (hwnd_bits, ptr) in leftover {
            let hwnd = HWND(hwnd_bits as *mut _);
            set_app(hwnd, std::ptr::null_mut());
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
            }
        }
        BROWSER_WINDOWS.with(|windows| windows.borrow_mut().clear());
        LAST_APP.with(|slot| {
            let ptr = *slot.borrow();
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
                *slot.borrow_mut() = ptr::null_mut();
            }
        });
    }
    Ok(())
}

impl Drop for App {
    fn drop(&mut self) {
        self.shutdown();
        self.painter.begin_shutdown();
        self.optical.begin_shutdown();
        self.release_gdi();
        // Drop the backend before the library: App field order would otherwise
        // unload gork_backend.dll while Backend::drop still needs its exports.
        // HWND is already gone here; D2D/UIA were released while it was valid.
        debug_assert!(gork_core_types::may_unload_backend(
            gork_core_types::HwndTeardownPhase::AfterLoop
        ));
        self.backend.take();
        self.backend_lib.take();
        if !self.phase10_ctx.is_null() {
            unsafe {
                drop(Box::from_raw(self.phase10_ctx));
            }
            self.phase10_ctx = ptr::null_mut();
        }
        if !self.security_ctx.is_null() {
            unsafe {
                drop(Box::from_raw(self.security_ctx));
            }
            self.security_ctx = ptr::null_mut();
        }
    }
}

impl App {
    fn new(hwnd: HWND, args: CliArgs, user_data_dir: PathBuf) -> windows::core::Result<Self> {
        let private_window = args.private_window;
        let mut settings =
            BrowserSettings::load_from_path(&BrowserSettings::settings_path(&user_data_dir));
        settings.feedback_webhook_token = load_token(&user_data_dir);
        let mut session = BrowserSession::default();
        session.chrome.tab_layout = settings.tab_layout.into();
        session.chrome.sidebar = settings.sidebar_mode.into();
        session.chrome.sidebar_width_dip = settings.sidebar_width_dip;
        session
            .compact
            .set_edge_zone_dip(settings.compact_edge_zone_dip);
        session.compact.hide_sidebar = settings.compact_hide_sidebar;
        session.compact.hide_top_toolbar = settings.compact_hide_top_toolbar;
        if settings.compact_mode {
            session.enable_compact_mode();
        }
        let crashed = previous_session_crashed(&user_data_dir);
        if !private_window
            && should_restore_session(args.qa_mode, args.url.as_deref(), &user_data_dir, crashed)
        {
            if let Some(snapshot) = load_session(&user_data_dir) {
                snapshot.apply_to(&mut session);
            }
        }
        if let Some(url) = &args.url {
            if let Some(tab) = session.active_tab_mut() {
                tab.url = url.clone();
                tab.title = url.clone();
            }
        }
        let history = load_history(&user_data_dir);
        let bookmarks = load_bookmarks(&user_data_dir);
        session.live_folders = load_live_folders(&user_data_dir);
        let grok_auth = load_auth(&user_data_dir);
        Ok(Self {
            hwnd,
            args,
            session,
            theme: Theme::resolve(
                settings.glass_clarity,
                settings.glass_backdrop,
                settings.appearance,
            ),
            settings,
            painter: ChromePainter::new()?,
            optical: OpticalGlass::start(hwnd),
            omnibar: HWND::default(),
            vertical_strip: HWND::default(),
            horizontal_strip: HWND::default(),
            backend_lib: None,
            backend: None,
            views: HashMap::new(),
            user_data_dir: user_data_dir.clone(),
            feedback: None,
            omnibar_modal: None,
            workspace_rename: None,
            settings_ui: None,
            adblock: AdblockRuntime::load(&user_data_dir, private_window),
            shield_ui: None,
            shield_cycling: false,
            overlay: HWND::default(),
            compact_ui: None,
            toast: None,
            find_bar: None,
            find_active: 0,
            webkit_resize_calls: 0,
            loading: false,
            shutdown_done: false,
            callback_ctxs: HashMap::new(),
            glance_view: None,
            glance_ctx: ptr::null_mut(),
            glance_container: String::new(),
            glance_private: false,
            glance_chrome: None,
            split_dragging: false,
            split_drag_vertical: true,
            command_palette: None,
            downloads: crate::downloads_store::load(&user_data_dir),
            downloads_ui: None,
            download_runtime_ids: HashMap::new(),
            pip: None,
            pip_view: None,
            pip_ctx: ptr::null_mut(),
            pip_source: None,
            pip_muted_source: false,
            media_tab: None,
            phase9_ctx: ptr::null_mut(),
            hover: HoverTarget::None,
            tab_scroll: 0,
            ui_font: HFONT::default(),
            edit_brush: HBRUSH::default(),
            tracking_mouse: false,
            ask_gork: {
                let mut state = AskGorkState::default();
                state.set_auth(grok_auth);
                state
            },
            ask_gork_ui: None,
            grok_view: None,
            grok_ctx: ptr::null_mut(),
            grok_session_open: false,
            settings_view: None,
            settings_ctx: ptr::null_mut(),
            ask_gork_view: None,
            ask_gork_view_ctx: ptr::null_mut(),
            passwords: PasswordDropdownState::default(),
            passwords_ui: None,
            passwords_vault: None,
            password_match_indices: Vec::new(),
            history,
            bookmarks,
            autocomplete: AutocompleteState::default(),
            autocomplete_ui: None,
            session_dirty: false,
            drag_tab: None,
            drag_start: (0, 0),
            dragging: false,
            find_cb_ctx: ptr::null_mut(),
            find_generation: 0,
            find_tab: None,
            security: crate::security_runtime::SecurityRuntime::load(
                &user_data_dir,
                private_window,
            ),
            https_first_upgrades: HashMap::new(),
            persistence: if private_window {
                gork_core_types::PersistencePolicy::private()
            } else {
                gork_core_types::PersistencePolicy::normal()
            },
            containers: gork_core_types::load_containers(&user_data_dir),
            never_save: gork_core_types::load_never_save(&user_data_dir),
            save_login_ui: None,
            pending_login: None,
            ask_memory: gork_core_types::ask_gork::AskGorkMemory::default(),
            ask_stream: None,
            ask_stream_generation: 0,
            ask_stream_tab: None,
            phase10_ctx: ptr::null_mut(),
            security_ctx: ptr::null_mut(),
            library: LibraryState::default(),
            library_ui: None,
            library_view: None,
            library_ctx: ptr::null_mut(),
            boosts: load_boosts(&user_data_dir),
            shortcuts: load_shortcuts(&user_data_dir),
            live_folders: load_live_folders(&user_data_dir),
            live_fetch: None,
            little_gork: None,
            little_gork_id: None,
            window_id: 0,
        })
    }

    fn bootstrap(&mut self) -> windows::core::Result<()> {
        apply_window_icons(self.hwnd);
        apply_backdrop(self.hwnd, self.theme.dark, self.settings.glass_backdrop);
        self.create_ui_font();
        self.create_chrome_children()?;
        let _ = write_bundled_ui(&self.user_data_dir);
        // Feedback-flow F9 relaunches a crashed profile in --qa-mode with no URL
        // and requires GorkCrashRecoveryBanner. Tier A cycles pass a fixture URL,
        // so skip the banner there and keep the harness on the main window.
        let skip_crash_banner = self.args.qa_mode && self.args.url.is_some();
        if previous_session_crashed(&self.user_data_dir)
            && !skip_crash_banner
            && !self.persistence.private_window
        {
            let _ = show_dialog(self.hwnd, self.crash_open());
        }
        self.load_backend();
        self.sync_omnibar();
        self.layout_children();
        unsafe {
            let _ = SetTimer(self.hwnd, IDLE_TIMER, 1000, None);
            let _ = SetTimer(self.hwnd, COMPACT_TIMER, 40, None);
            let _ = SetTimer(self.hwnd, SESSION_TIMER, 400, None);
        }
        self.autocomplete_ui = crate::autocomplete_ui::AutocompleteOverlay::create(self.hwnd);
        if self.persistence.may_write_session() {
            write_crash_marker(&self.user_data_dir);
            let _ = save_session(&self.user_data_dir, &self.session);
        }
        self.painter.private_window = self.persistence.private_window;
        if self.args.qa_crash_web {
            if let Some(lib) = &self.backend_lib {
                let dump = self
                    .args
                    .crash_dump_dir
                    .clone()
                    .unwrap_or_else(|| self.user_data_dir.join("crashes"));
                let _ = lib.write_minidump(&dump, true);
            }
            crash_handler::trigger_qa_crash("qa-crash-web");
        }
        Ok(())
    }

    fn create_ui_font(&mut self) {
        unsafe {
            self.ui_font = CreateFontW(
                -16,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                w!("Segoe UI Variable Text"),
            );
            if self.ui_font.0.is_null() {
                self.ui_font =
                    CreateFontW(-16, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, w!("Segoe UI"));
            }
            self.edit_brush = CreateSolidBrush(self.theme.omnibar_fill());
        }
    }

    fn create_chrome_children(&mut self) -> windows::core::Result<()> {
        unsafe {
            self.omnibar = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("EDIT"),
                w!(""),
                crate::winutil::child_style(
                    // Single-line URL field: ES_AUTOHSCROLL keeps long addresses
                    // on one line. The multiline edit style is intentionally omitted.
                    windows::Win32::UI::WindowsAndMessaging::ES_AUTOHSCROLL as u32,
                ),
                0,
                0,
                100,
                28,
                self.hwnd,
                crate::winutil::ctrl_id(control_id::OMNIBAR_INPUT),
                None,
                None,
            )?;
            if !self.ui_font.0.is_null() {
                let _ = SendMessageW(
                    self.omnibar,
                    WM_SETFONT,
                    windows::Win32::Foundation::WPARAM(self.ui_font.0 as usize),
                    windows::Win32::Foundation::LPARAM(1),
                );
            }
            crate::uia::attach_automation_id(self.omnibar, AutomationId::OmnibarInput);
            crate::winutil::untheme_control(self.omnibar);
            // QA GetDlgItem(1002) looks up this child. Keep it alive and hidden so
            // the Direct2D tab list never paints the literal "VerticalTabStrip" label.
            self.vertical_strip = CreateWindowExW(
                WS_EX_TRANSPARENT,
                w!("STATIC"),
                w!(""),
                WS_CHILD,
                0,
                80,
                214,
                400,
                self.hwnd,
                crate::winutil::ctrl_id(control_id::VERTICAL_TAB_STRIP),
                None,
                None,
            )?;
            crate::uia::attach_automation_id(self.vertical_strip, AutomationId::VerticalTabStrip);
            self.horizontal_strip = CreateWindowExW(
                WS_EX_TRANSPARENT,
                w!("STATIC"),
                w!(""),
                WS_CHILD,
                0,
                0,
                400,
                36,
                self.hwnd,
                crate::winutil::ctrl_id(control_id::HORIZONTAL_TAB_STRIP),
                None,
                None,
            )?;
            crate::uia::attach_automation_id(
                self.horizontal_strip,
                AutomationId::HorizontalTabStrip,
            );
            create_hidden_button(self.hwnd, control_id::SIDEBAR_TOGGLE)?;
            create_hidden_button(self.hwnd, control_id::BACK_BUTTON)?;
            create_hidden_button(self.hwnd, control_id::FORWARD_BUTTON)?;
            create_hidden_button(self.hwnd, control_id::RELOAD_BUTTON)?;
            create_hidden_button(self.hwnd, control_id::NEW_TAB_BUTTON)?;
            create_hidden_button(self.hwnd, control_id::TAB_LAYOUT_TOGGLE)?;
            crate::uia::create_feedback_button(self.hwnd, control_id::FEEDBACK_BUTTON)?;
            create_hidden_button(self.hwnd, control_id::SETTINGS_BUTTON)?;
            create_hidden_button(self.hwnd, control_id::PIN_ESSENTIAL)?;
            create_hidden_button(self.hwnd, control_id::ASK_GORK_BUTTON)?;
            if let Ok(new_tab) = windows::Win32::UI::WindowsAndMessaging::GetDlgItem(
                self.hwnd,
                control_id::NEW_TAB_BUTTON,
            ) {
                crate::uia::attach_automation_id(new_tab, AutomationId::NewTabButton);
            }
            if let Ok(toggle) = windows::Win32::UI::WindowsAndMessaging::GetDlgItem(
                self.hwnd,
                control_id::TAB_LAYOUT_TOGGLE,
            ) {
                crate::uia::attach_automation_id(toggle, AutomationId::TabLayoutToggle);
            }
            let grid = self.session.chrome.essentials_grid_rect();
            let grid_hwnd = CreateWindowExW(
                WS_EX_TRANSPARENT,
                w!("STATIC"),
                w!(""),
                WS_CHILD,
                grid.x,
                grid.y,
                grid.width,
                grid.height,
                self.hwnd,
                crate::winutil::ctrl_id(control_id::ESSENTIALS_GRID),
                None,
                None,
            )?;
            crate::uia::attach_automation_id(grid_hwnd, AutomationId::EssentialsGrid);
        }
        Ok(())
    }

    fn load_backend(&mut self) {
        let exe_dir = env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        match BackendLibrary::load_from_candidates(&default_backend_candidates(&exe_dir)) {
            Ok(lib) => {
                let config = BackendConfig {
                    user_data_dir: Some(self.user_data_dir.clone()),
                    crash_dump_dir: self.args.crash_dump_dir.clone(),
                    qa_mode: self.args.qa_mode,
                    initial_url: self.session.active_tab().map(|t| t.url.clone()),
                };
                // Keep the library in its final App slot before Backend records
                // pointers into it. Moving the library afterwards used to dangle
                // those pointers and crash on the next engine call.
                self.backend_lib = Some(lib);
                let created = self
                    .backend_lib
                    .as_ref()
                    .map(|lib| lib.create(&config))
                    .unwrap_or(Err(gork_backend::BackendError::CreateFailed));
                match created {
                    Ok(backend) => {
                        let url = self
                            .session
                            .active_tab()
                            .map(|t| t.url.clone())
                            .unwrap_or_else(|| "about:blank".into());
                        self.backend = Some(backend);
                        if let Some(backend) = &self.backend {
                            backend.set_private_mode(self.persistence.private_window);
                            backend.set_login_capture_enabled(
                                self.persistence.may_prompt_save_login(),
                            );
                            backend.set_security_flags(
                                self.settings.https_first,
                                self.settings.block_third_party_cookies,
                                self.settings.block_popups,
                            );
                        }
                        self.install_find_callback();
                        self.install_phase9_callbacks();
                        self.install_phase10_callbacks();
                        self.install_security_callback();
                        self.sync_adblock();
                        if let Some(id) = self.session.active {
                            if let Err(err) = self.ensure_tab_view(id, &url) {
                                self.report_backend_error(&err);
                            }
                        }
                    }
                    Err(err) => self.report_backend_error(&err.to_string()),
                }
            }
            Err(err) => self.report_backend_error(&err.to_string()),
        }
    }

    fn report_backend_error(&self, message: &str) {
        if self.args.qa_mode {
            eprintln!("backend: {message}");
            return;
        }
        let wide: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                self.hwnd,
                PCWSTR(wide.as_ptr()),
                w!("Gork Browser"),
                Default::default(),
            );
        }
    }

    fn metrics(&self) -> (u32, WindowMetrics, RECT) {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) };
        let mut client = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut client);
        }
        let metrics = WindowMetrics {
            width_dip: ((client.right as i64 * 96) / dpi.max(1) as i64) as i32,
            height_dip: ((client.bottom as i64 * 96) / dpi.max(1) as i64) as i32,
        };
        (dpi, metrics, client)
    }

    fn layout_children(&mut self) {
        self.session.chrome.maximized = unsafe { IsZoomed(self.hwnd).as_bool() };
        let (dpi, metrics, client) = self.metrics();
        self.tab_scroll = clamp_tab_scroll(self.tab_scroll, &self.session, metrics);
        let omni = self.session.chrome.omnibar_rect(metrics);
        let rail = self.session.chrome.sidebar == SidebarMode::Rail;
        unsafe {
            let _ = MoveWindow(
                self.omnibar,
                scale(omni.x + 32, dpi),
                scale(omni.y + 6, dpi),
                scale((omni.width - 42).max(24), dpi),
                scale((omni.height - 12).max(16), dpi),
                true,
            );
            let omnibar_allowed = self.session.chrome.tab_layout == TabLayout::Vertical
                && !rail
                && self.session.chrome.sidebar != SidebarMode::Hidden
                || self.session.chrome.tab_layout == TabLayout::Horizontal;
            // Unfocused URL is painted by Direct2D with locked ink. The EDIT
            // stays alive for UIA / QA and is shown only while focused.
            show(
                self.omnibar,
                omnibar_allowed && self.omnibar_is_being_edited(),
            );
            let vertical = self.session.chrome.tab_layout == TabLayout::Vertical;
            let sidebar = scale(self.session.chrome.sidebar_width(), dpi);
            let show_sidebar = vertical && sidebar > 0;
            show(self.vertical_strip, false);
            show(self.horizontal_strip, false);
            let _ = show_sidebar;
            let strip_y = self
                .session
                .chrome
                .vertical_tab_strip_y(!self.session.essentials.is_empty());
            let _ = MoveWindow(
                self.vertical_strip,
                0,
                scale(strip_y, dpi),
                sidebar.max(1),
                (client.bottom - scale(strip_y + SIDEBAR_FOOTER_DIP, dpi)).max(1),
                true,
            );
            let _ = MoveWindow(
                self.horizontal_strip,
                0,
                0,
                client.right,
                scale(self.session.chrome.header_height_dip().max(1), dpi),
                true,
            );
            if let Ok(grid_hwnd) = windows::Win32::UI::WindowsAndMessaging::GetDlgItem(
                self.hwnd,
                control_id::ESSENTIALS_GRID,
            ) {
                let grid = self.session.chrome.essentials_grid_rect();
                let show_grid = show_sidebar && !self.session.essentials.is_empty();
                let _ = MoveWindow(
                    grid_hwnd,
                    scale(grid.x, dpi),
                    scale(grid.y, dpi),
                    scale(grid.width, dpi),
                    scale(grid.height, dpi),
                    true,
                );
                show(grid_hwnd, false);
                let _ = show_grid;
            }
            for id in [
                control_id::SIDEBAR_TOGGLE,
                control_id::BACK_BUTTON,
                control_id::FORWARD_BUTTON,
                control_id::RELOAD_BUTTON,
                control_id::NEW_TAB_BUTTON,
                control_id::TAB_LAYOUT_TOGGLE,
                control_id::SETTINGS_BUTTON,
                control_id::PIN_ESSENTIAL,
                control_id::ASK_GORK_BUTTON,
            ] {
                place_button(self.hwnd, id, 0, 0, 1, 1, false);
            }
            let footer_y = client.bottom - scale(SIDEBAR_FOOTER_DIP, dpi);
            let feedback_x = if show_sidebar {
                scale(
                    self.session.chrome.sidebar_card_rect(metrics).right() - 42,
                    dpi,
                )
            } else {
                client.right - scale(48, dpi)
            };
            place_button(
                self.hwnd,
                control_id::FEEDBACK_BUTTON,
                feedback_x,
                footer_y + scale(8, dpi),
                scale(24, dpi),
                scale(24, dpi),
                true,
            );
            let _ = client;
        }
        self.layout_web_views(dpi, metrics);
        self.sync_view_visibility();
        self.layout_settings_modal();
        self.log_split_diagnostics();
        self.sync_compact_overlay();
    }

    fn layout_settings_modal(&mut self) {
        let Some(parent) = self.settings_ui.as_ref().map(|ui| ui.hwnd()) else {
            return;
        };
        unsafe {
            crate::modal::place_settings_modal(parent, self.hwnd);
        }
        if let Some(view) = self.settings_view {
            self.layout_modal_view(parent, view.0);
        }
    }

    fn log_split_diagnostics(&self) {
        if !self.args.qa_mode {
            return;
        }
        let Some(split) = self.session.split.as_ref() else {
            return;
        };
        let pane_ids = split.pane_ids();
        for (index, id) in pane_ids.iter().copied().enumerate() {
            let label = match index {
                0 => "left",
                1 => "right",
                2 => "third",
                _ => "fourth",
            };
            let tab = self.session.tab(id);
            let url = tab.map(|t| t.url.as_str()).unwrap_or("");
            let title = tab.map(|t| t.title.as_str()).unwrap_or("");
            let hwnd = self
                .views
                .get(&id)
                .map(|v| HWND(v.0.as_raw()))
                .unwrap_or_default();
            let mut rect = RECT::default();
            let mut client = RECT::default();
            let mut parent = HWND::default();
            let mut z = 0i32;
            let visible = unsafe {
                if hwnd.0.is_null() {
                    false
                } else {
                    let _ = GetWindowRect(hwnd, &mut rect);
                    let _ =
                        windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client);
                    parent = windows::Win32::UI::WindowsAndMessaging::GetParent(hwnd)
                        .unwrap_or_default();
                    let mut walk = hwnd;
                    while let Ok(prev) = windows::Win32::UI::WindowsAndMessaging::GetWindow(
                        walk,
                        windows::Win32::UI::WindowsAndMessaging::GW_HWNDPREV,
                    ) {
                        if prev.0.is_null() {
                            break;
                        }
                        z += 1;
                        walk = prev;
                        if z > 64 {
                            break;
                        }
                    }
                    IsWindowVisible(hwnd).as_bool()
                }
            };
            let loading = self
                .views
                .get(&id)
                .and_then(|view| self.backend.as_ref().map(|b| b.view_is_loading(view.0)))
                .unwrap_or(false);
            eprintln!(
                "qa-split {label} tab_id={} url={} title={} load_finished={} hwnd={:?} parent_hwnd={:?} visible={} window_rect=({},{} {}x{}) client_rect={}x{} z={}",
                id.0,
                url,
                title,
                !loading,
                hwnd.0,
                parent.0,
                visible,
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                client.right,
                client.bottom,
                z
            );
        }
        eprintln!(
            "qa-split left_tab_id={} right_tab_id={}",
            split.left_tab_id.0, split.right_tab_id.0
        );
    }

    fn layout_web_views(&mut self, dpi: u32, metrics: WindowMetrics) {
        let placement = compute_view_placement(
            self.session.chrome,
            metrics,
            self.session.split.as_ref(),
            self.session.glance.is_some(),
        );
        if self.backend.is_some() {
            if let Some(split) = placement.split {
                if let Some(pair) = self.session.split.clone() {
                    for id in pair.pane_ids() {
                        let url = self
                            .session
                            .tab(id)
                            .map(|t| t.url.clone())
                            .unwrap_or_else(|| "about:blank".into());
                        let _ = self.ensure_tab_view(id, &url);
                    }
                    self.place_view(pair.left_tab_id, split.left, dpi);
                    self.place_view(pair.right_tab_id, split.right, dpi);
                    if let Some(multi) = placement.multi {
                        if pair.layout != gork_core_types::SplitLayoutKind::Vertical
                            || pair.pane_count() != 2
                        {
                            for (index, id) in pair.pane_ids().into_iter().enumerate() {
                                self.place_view(id, multi.panes[index], dpi);
                            }
                        }
                    }
                    self.reveal_split_panes(pair.left_tab_id, pair.right_tab_id);
                    for id in pair.pane_ids() {
                        if id != pair.left_tab_id && id != pair.right_tab_id {
                            self.reveal_split_panes(id, id);
                        }
                    }
                }
            } else if let Some(id) = self.session.active {
                self.place_view(id, placement.content, dpi);
            }
            let visible = self.session.visible_tab_ids();
            for (id, view) in &self.views {
                if visible.contains(id) {
                    Self::show_view_hwnd(*view);
                } else {
                    Self::hide_view_hwnd(*view);
                }
            }
            if let (Some(glance), Some(view)) = (placement.glance, self.glance_view) {
                if let Some(backend) = &self.backend {
                    backend.resize_view(view.0, content_rect_to_view(glance.body, dpi));
                }
                clip_round_hwnd(HWND(view.0.as_raw()), dpi);
            }
        }
        let glance_title = self.session.glance.as_ref().map(|g| g.title.clone());
        if let (Some(chrome), Some(title)) = (&self.glance_chrome, glance_title.as_deref()) {
            chrome.layout(&self.session, metrics, dpi, title);
        } else if let Some(chrome) = &self.glance_chrome {
            chrome.hide();
        }
        if let Some(view) = self.glance_view {
            crate::glance::raise(HWND(view.0.as_raw()));
        }
        if let Some(chrome) = &self.glance_chrome {
            crate::glance::raise(chrome.header);
        }
        self.layout_grok_view();
    }

    fn place_view(&mut self, id: TabId, rect: gork_core_types::layout::ContentRect, dpi: u32) {
        let Some(view) = self.views.get(&id).copied() else {
            return;
        };
        let live = if let Some(backend) = &self.backend {
            if backend.view_is_sleeping(view.0) {
                backend.wake_view(view.0)
            } else {
                backend.live_view(view.0)
            }
        } else {
            view.0
        };
        self.views.insert(id, ViewHandleWrap(live));
        if let Some(backend) = &self.backend {
            self.webkit_resize_calls = self.webkit_resize_calls.saturating_add(1);
            backend.resize_view(live, content_rect_to_view(rect, dpi));
        }
        self.reapply_tab_zoom(id);
        let hwnd = HWND(live.as_raw());
        unsafe {
            if !hwnd.0.is_null() {
                // Drop any stale region from the previous full-width layout before
                // resizing. A leftover rounded region on a shrunk WKView leaves the
                // left split pane as an unpainted #D3D3D3 HWND.
                let _ = SetWindowRgn(hwnd, HRGN::default(), true);
                let view = content_rect_to_view(rect, dpi);
                let _ = SetWindowPos(
                    hwnd,
                    HWND::default(),
                    view.x,
                    view.y,
                    view.width,
                    view.height,
                    SWP_NOZORDER | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
                );
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = SendMessageW(
                    hwnd,
                    WM_SIZE,
                    windows::Win32::Foundation::WPARAM(0),
                    windows::Win32::Foundation::LPARAM(
                        ((view.height as u32) << 16 | (view.width as u32 & 0xFFFF)) as isize,
                    ),
                );
                let _ = InvalidateRect(hwnd, None, true);
                let _ = UpdateWindow(hwnd);
                let _ = RedrawWindow(
                    hwnd,
                    None,
                    None,
                    RDW_INVALIDATE | RDW_UPDATENOW | RDW_FRAME | RDW_ALLCHILDREN,
                );
            }
        }
        // Never clip WKView with SetWindowRgn: a leftover/rounded region after the
        // full-width -> half-width Split View resize leaves the left pane unpainted
        // and the parent Acrylic (#FAF6F4 when R/B were swapped) shows through.
        unsafe {
            if !hwnd.0.is_null() {
                let _ = SetWindowRgn(hwnd, HRGN::default(), true);
            }
        }
        let _ = dpi;
    }

    fn reveal_split_panes(&mut self, left: TabId, right: TabId) {
        let vis = gork_core_types::split_pane_visibility(true);
        debug_assert!(vis.left_visible && vis.right_visible);
        debug_assert!(!vis.left_sleeping && !vis.right_sleeping);
        for id in [left, right] {
            if let Some(view) = self.views.get(&id).copied() {
                if let Some(backend) = &self.backend {
                    if backend.view_is_sleeping(view.0) {
                        let live = backend.wake_view(view.0);
                        self.views.insert(id, ViewHandleWrap(live));
                    }
                }
                if let Some(view) = self.views.get(&id).copied() {
                    Self::show_view_hwnd(view);
                    unsafe {
                        let hwnd = HWND(view.0.as_raw());
                        if !hwnd.0.is_null() {
                            // Keep the pane visible. Hide/show drops the WebKit2
                            // backing store and the left Split View HWND never
                            // rebuilds, so main_hwnd Acrylic shows through.
                            let _ = ShowWindow(hwnd, SW_SHOW);
                            let _ = SetWindowPos(
                                hwnd,
                                HWND::default(),
                                0,
                                0,
                                0,
                                0,
                                SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
                            );
                            let _ = SetWindowRgn(hwnd, HRGN::default(), true);
                            let _ = InvalidateRect(hwnd, None, true);
                            let _ = UpdateWindow(hwnd);
                            let _ = RedrawWindow(
                                hwnd,
                                None,
                                None,
                                RDW_INVALIDATE | RDW_UPDATENOW | RDW_FRAME | RDW_ALLCHILDREN,
                            );
                        }
                    }
                }
            }
        }
    }

    fn sync_omnibar(&self) {
        if let Some(tab) = self.session.active_tab() {
            set_hwnd_text(self.omnibar, &tab.url);
        }
    }

    fn omnibar_is_being_edited(&self) -> bool {
        unsafe { GetFocus() == self.omnibar }
    }

    fn repaint_tab_strips(&self) {
        unsafe {
            let _ = InvalidateRect(self.hwnd, None, true);
            if !self.vertical_strip.0.is_null() {
                let _ = InvalidateRect(self.vertical_strip, None, true);
            }
            if !self.horizontal_strip.0.is_null() {
                let _ = InvalidateRect(self.horizontal_strip, None, true);
            }
        }
        // Direct2D chrome is painted on the main HWND; discard so the next
        // WM_PAINT rebuilds tab titles from the live session state.
    }

    fn apply_live_url(&mut self, id: TabId, view: usize, url: &str) {
        if url.starts_with("gork-ui://") {
            self.handle_gork_ui(view, url);
            return;
        }
        if id.0 == GLANCE_CALLBACK_TAB_ID
            || id.0 == ASK_GORK_CALLBACK_TAB_ID
            || id.0 == SETTINGS_CALLBACK_TAB_ID
            || id.0 == LIBRARY_CALLBACK_TAB_ID
        {
            return;
        }
        if url.is_empty() {
            return;
        }
        let previous = self.session.tab(id).map(|tab| tab.url.clone());
        let Some(update) = self.session.apply_tab_url(id, url) else {
            return;
        };
        if self.media_tab == Some(id) && previous.as_deref() != Some(url) {
            self.clear_media_tab();
        }
        if update.is_active {
            if self.passwords.open {
                self.dismiss_passwords();
            }
            if should_sync_omnibar(self.omnibar_is_being_edited(), self.omnibar_modal.is_some()) {
                self.sync_omnibar();
            }
        }
        let title = self
            .session
            .tab(id)
            .map(|tab| tab.title.clone())
            .unwrap_or_default();
        if self.persistence.may_write_history() {
            self.history.record(url, &title);
            let _ = save_history(&self.user_data_dir, &self.history);
        }
        self.apply_boost_for_tab(id, url);
        self.mark_session_dirty();
        self.repaint_tab_strips();
        self.sync_adblock();
    }

    fn apply_live_title(&mut self, id: TabId, title: &str) {
        if id.0 == GLANCE_CALLBACK_TAB_ID
            || id.0 == ASK_GORK_CALLBACK_TAB_ID
            || id.0 == SETTINGS_CALLBACK_TAB_ID
            || id.0 == LIBRARY_CALLBACK_TAB_ID
        {
            return;
        }
        if !self.session.apply_tab_title(id, title) {
            return;
        }
        self.repaint_tab_strips();
    }

    fn persist_session(&self) -> bool {
        if self.persistence.private_window || !self.persistence.may_write_session() {
            return false;
        }
        let session_ok = save_session(&self.user_data_dir, &self.session).is_ok();
        if self.persistence.may_write_history() {
            let _ = save_history(&self.user_data_dir, &self.history);
        }
        if self.persistence.may_write_bookmarks() {
            let _ = save_bookmarks(&self.user_data_dir, &self.bookmarks);
        }
        session_ok
    }

    fn mark_session_dirty(&mut self) {
        self.session_dirty = true;
    }

    fn flush_session_if_dirty(&mut self) {
        if self.session_dirty {
            let _ = self.persist_session();
            self.session_dirty = false;
        }
    }

    fn active_view(&self) -> Option<ViewHandleWrap> {
        let id = self.session.active?;
        self.views.get(&id).copied()
    }

    fn refresh_live_view(&mut self) {
        let ids = self.session.visible_tab_ids();
        for id in ids {
            if let (Some(backend), Some(view)) = (&self.backend, self.views.get(&id).copied()) {
                self.views
                    .insert(id, ViewHandleWrap(backend.live_view(view.0)));
            }
        }
    }

    fn hide_view_hwnd(view: ViewHandleWrap) {
        unsafe {
            let hwnd = HWND(view.0.as_raw());
            if !hwnd.0.is_null() {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
    }

    fn show_view_hwnd(view: ViewHandleWrap) {
        unsafe {
            let hwnd = HWND(view.0.as_raw());
            if !hwnd.0.is_null() {
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = InvalidateRect(hwnd, None, true);
                let _ = UpdateWindow(hwnd);
            }
        }
    }

    fn sync_view_visibility(&self) {
        let visible = self.session.visible_tab_ids();
        for (id, view) in &self.views {
            if visible.contains(id) {
                Self::show_view_hwnd(*view);
            } else {
                Self::hide_view_hwnd(*view);
            }
        }
        if let Some(view) = self.glance_view {
            if self.session.glance.is_some() {
                Self::show_view_hwnd(view);
            } else {
                Self::hide_view_hwnd(view);
            }
        }
    }

    fn blur_view(&mut self, id: TabId) {
        if let (Some(backend), Some(view)) = (&self.backend, self.views.get(&id).copied()) {
            let _ = backend.set_view_focused(view.0, false);
        }
    }

    fn hide_all_views(&self) {
        for view in self.views.values() {
            Self::hide_view_hwnd(*view);
        }
        if let Some(view) = self.glance_view {
            Self::hide_view_hwnd(view);
        }
        if let Some(view) = self.grok_view {
            Self::hide_view_hwnd(view);
        }
    }

    fn blur_active_view(&mut self) {
        for id in self.session.visible_tab_ids() {
            self.blur_view(id);
        }
    }

    fn focus_view(&mut self, id: TabId) {
        if let (Some(backend), Some(view)) = (&self.backend, self.views.get(&id).copied()) {
            let live = backend.set_view_focused(view.0, true);
            self.views.insert(id, ViewHandleWrap(live));
            Self::show_view_hwnd(ViewHandleWrap(live));
        }
    }

    fn ensure_tab_view(&mut self, id: TabId, url: &str) -> Result<(), String> {
        if self.views.contains_key(&id) {
            return Ok(());
        }
        if self.backend.is_none() {
            return Ok(());
        }
        let ctx = Box::into_raw(Box::new(ViewCallbackCtx {
            hwnd: self.hwnd,
            tab_id: AtomicU64::new(id.0),
            view: AtomicUsize::new(0),
        }));
        self.callback_ctxs.insert(id, ctx);
        let callbacks = GorkViewCallbacks {
            on_title_changed: Some(on_title_changed),
            on_url_changed: Some(on_url_changed),
            on_loading_changed: Some(on_loading_changed),
            user: ctx as *mut _,
        };
        let created = {
            let backend = self.backend.as_ref().expect("backend");
            let container = self
                .session
                .tab(id)
                .map(|tab| tab.container_id.clone())
                .unwrap_or_else(|| "personal".into());
            unsafe {
                backend.create_view_ex(
                    self.hwnd.0 as *mut _,
                    url,
                    Some(&callbacks),
                    &container,
                    self.persistence.private_window,
                )
            }
        };
        match created {
            Ok(view) => {
                unsafe {
                    (*ctx).view.store(view.as_raw() as usize, Ordering::SeqCst);
                }
                self.views.insert(id, ViewHandleWrap(view));
                self.sync_adblock();
                Ok(())
            }
            Err(err) => {
                self.drop_callback_ctx(id);
                Err(err.to_string())
            }
        }
    }

    fn drop_callback_ctx(&mut self, id: TabId) {
        if let Some(ctx) = self.callback_ctxs.remove(&id) {
            if !ctx.is_null() {
                unsafe {
                    drop(Box::from_raw(ctx));
                }
            }
        }
    }

    fn destroy_tab_view(&mut self, id: TabId) {
        if let (Some(backend), Some(view)) = (&self.backend, self.views.remove(&id)) {
            backend.destroy_view(view.0);
        }
        self.drop_callback_ctx(id);
    }

    fn close_tab_ui(&mut self, id: TabId, force: bool) {
        if self.pip_source == Some(id) {
            self.close_pip();
        }
        if self.media_tab == Some(id) {
            self.clear_media_tab();
        }
        self.destroy_tab_view(id);
        if force {
            self.session.close_tab_force(id);
        } else {
            self.session.close_tab(id);
        }
        self.ask_memory.clear_tab(id);
        self.cancel_ask_stream();
        self.mark_session_dirty();
        self.activate_current_tab();
    }

    fn unload_tab_ui(&mut self, id: TabId) {
        if self.pip_source == Some(id) {
            self.close_pip();
        }
        if self.media_tab == Some(id) {
            self.clear_media_tab();
        }
        self.destroy_tab_view(id);
        self.session.unload_tab(id);
        self.ask_memory.clear_tab(id);
        self.mark_session_dirty();
        self.layout_children();
        self.repaint_tab_strips();
    }

    fn destroy_all_views(&mut self) {
        self.close_pip();
        self.destroy_glance_view();
        self.destroy_grok_view();
        if let Some(backend) = &self.backend {
            for view in self.views.values() {
                backend.destroy_view(view.0);
            }
        }
        self.views.clear();
        self.drain_nav_messages();
        let ids: Vec<TabId> = self.callback_ctxs.keys().copied().collect();
        for id in ids {
            self.drop_callback_ctx(id);
        }
    }

    fn drain_phase10_messages(&mut self) {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(
                &mut msg,
                self.hwnd,
                WM_PHASE10_LOGIN,
                WM_PHASE10_SELECTION,
                PM_REMOVE,
            )
            .as_bool()
            {
                if msg.lParam.0 == 0 {
                    continue;
                }
                if msg.message == WM_PHASE10_LOGIN {
                    drop(Box::from_raw(msg.lParam.0 as *mut LoginCapturePayload));
                } else {
                    drop(Box::from_raw(msg.lParam.0 as *mut String));
                }
            }
        }
    }

    fn drain_nav_messages(&mut self) {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(
                &mut msg,
                self.hwnd,
                WM_URL_CHANGED,
                WM_TITLE_CHANGED,
                PM_REMOVE,
            )
            .as_bool()
            {
                if msg.lParam.0 == 0 {
                    continue;
                }
                let payload = Box::from_raw(msg.lParam.0 as *mut NavTextPayload);
                if msg.message == WM_URL_CHANGED {
                    self.apply_live_url(TabId(payload.tab_id), payload.view, &payload.text);
                } else if msg.message == WM_TITLE_CHANGED {
                    self.apply_live_title(TabId(payload.tab_id), &payload.text);
                }
            }
        }
    }

    fn focus_active_view(&mut self) {
        if self.session.active.is_none() {
            return;
        }
        for visible in self.session.visible_tab_ids() {
            let url = self
                .session
                .tab(visible)
                .map(|t| t.url.clone())
                .unwrap_or_else(|| "about:blank".into());
            let _ = self.ensure_tab_view(visible, &url);
        }
        let visible = self.session.visible_tab_ids();
        let known: Vec<TabId> = self.views.keys().copied().collect();
        for tab_id in known {
            if !visible.contains(&tab_id) {
                self.blur_view(tab_id);
            }
        }
        for tab_id in visible {
            self.focus_view(tab_id);
        }
        self.sync_view_visibility();
        if let Some(split) = self.session.split.clone() {
            self.reveal_split_panes(split.left_tab_id, split.right_tab_id);
        }
        self.layout_children();
    }

    fn activate_current_tab(&mut self) {
        self.dismiss_passwords();
        self.focus_active_view();
        self.sync_omnibar();
        self.persist_session();
        self.sync_adblock();
    }

    fn navigate_to(&mut self, url: &str) {
        self.dismiss_passwords();
        let host = gork_core_types::site_origin(url)
            .map(|origin| origin.host)
            .unwrap_or_default();
        let hsts = self
            .security
            .hsts
            .requires_https(&host, gork_security::hsts::now_unix());
        let decided = gork_security::upgrade_http_url(
            url,
            self.settings.https_first,
            &self.security.https_session,
            hsts,
        );
        let decided_url = match &decided {
            gork_security::HttpsFirstDecision::Navigate(next)
            | gork_security::HttpsFirstDecision::Upgrade { to: next, .. } => next.clone(),
        };
        if let Some(id) = self.session.active {
            match &decided {
                gork_security::HttpsFirstDecision::Upgrade { from, .. } => {
                    self.https_first_upgrades.insert(id, from.clone());
                }
                gork_security::HttpsFirstDecision::Navigate(_) => {
                    self.https_first_upgrades.remove(&id);
                }
            }
        }
        let url = decided_url.as_str();
        if let Some(tab) = self.session.active_tab_mut() {
            tab.url = url.to_string();
            tab.title = url.to_string();
            tab.loading = true;
        }
        self.loading = true;
        if let Some(id) = self.session.active {
            if self.session.media_tab == Some(id) {
                self.clear_media_tab();
            }
            let _ = self.ensure_tab_view(id, url);
            if let (Some(backend), Some(view)) = (&self.backend, self.views.get(&id).copied()) {
                let live = if backend.view_is_sleeping(view.0) {
                    backend.wake_view(view.0)
                } else {
                    backend.live_view(view.0)
                };
                self.views.insert(id, ViewHandleWrap(live));
                self.reapply_tab_zoom(id);
                let _ = backend.load_url(live, url);
                self.loading = backend.view_is_loading(live);
            }
        }
        if let Some(tab) = self.session.active_tab_mut() {
            tab.loading = self.loading;
        }
        self.sync_omnibar();
        self.persist_session();
        self.sync_adblock();
    }

    fn navigate_from_omnibar(&mut self) {
        if !self.args.qa_mode
            && self.autocomplete.open
            && self.autocomplete.explicit
            && self.activate_autocomplete()
        {
            return;
        }
        let text = read_hwnd_text(self.omnibar);
        if let Some(url) = resolve_omnibar(&text).target_url() {
            self.navigate_to(url);
        }
        self.autocomplete.dismiss();
        if let Some(ui) = &self.autocomplete_ui {
            ui.hide();
        }
    }

    fn open_floating_omnibar(&mut self) {
        let current = self
            .session
            .active_tab()
            .map(|t| t.url.clone())
            .unwrap_or_default();
        self.omnibar_modal = OmnibarModal::open(
            self.hwnd,
            &current,
            &self.session,
            &self.history,
            &self.bookmarks,
        );
    }

    fn go_back(&mut self) {
        self.dismiss_passwords();
        if let (Some(backend), Some(view)) = (&self.backend, self.active_view()) {
            backend.go_back(view.0);
        }
    }

    fn go_forward(&mut self) {
        self.dismiss_passwords();
        if let (Some(backend), Some(view)) = (&self.backend, self.active_view()) {
            backend.go_forward(view.0);
        }
    }

    fn reload_or_stop(&mut self) {
        self.dismiss_passwords();
        if let (Some(backend), Some(view)) = (&self.backend, self.active_view()) {
            let live = backend.live_view(view.0);
            if let Some(id) = self.session.active {
                self.views.insert(id, ViewHandleWrap(live));
            }
            if self.loading || backend.view_is_loading(live) {
                backend.stop(live);
                self.loading = false;
                if let Some(tab) = self.session.active_tab_mut() {
                    tab.loading = false;
                }
            } else {
                self.loading = true;
                backend.reload(live, false);
            }
        }
    }

    fn hard_reload(&mut self) {
        self.dismiss_passwords();
        if let (Some(backend), Some(view)) = (&self.backend, self.active_view()) {
            let live = backend.live_view(view.0);
            if let Some(id) = self.session.active {
                self.views.insert(id, ViewHandleWrap(live));
            }
            self.loading = true;
            if let Some(tab) = self.session.active_tab_mut() {
                tab.loading = true;
            }
            backend.reload(live, true);
        }
    }

    fn environment(&self) -> EnvironmentInfo {
        let webkit = self
            .backend_lib
            .as_ref()
            .map(|lib| lib.webkit_version())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "WebKit PORT=Win".into());
        EnvironmentInfo {
            app_version: env!("CARGO_PKG_VERSION").into(),
            build_sha: option_env!("GORK_BUILD_SHA").unwrap_or("dev").into(),
            windows_version: "Windows".into(),
            webkit_version: webkit,
        }
    }

    fn resolved_endpoint(&self) -> Option<String> {
        if let Some(qa) = &self.args.feedback_endpoint {
            return Some(qa.clone());
        }
        if self.settings.feedback_webhook_url.trim().is_empty() {
            None
        } else {
            Some(self.settings.feedback_webhook_url.clone())
        }
    }

    fn crash_open(&self) -> CrashOpen {
        CrashOpen {
            endpoint: self.resolved_endpoint(),
            token: self.settings.feedback_webhook_token.clone(),
            qa_mode: self.args.qa_mode,
            environment: self.environment(),
            last_url: self
                .session
                .active_tab()
                .map(|t| t.url.clone())
                .unwrap_or_default(),
            dump_dir: self
                .args
                .crash_dump_dir
                .clone()
                .unwrap_or_else(|| self.user_data_dir.join("crashes")),
            user_data_dir: self.user_data_dir.clone(),
            hide_report: self.settings.never_send_crash_reports,
        }
    }

    fn open_feedback(&mut self) {
        self.reload_settings();
        let url = self
            .session
            .active_tab()
            .map(|t| t.url.clone())
            .unwrap_or_default();
        self.feedback = FeedbackModal::open(
            self.hwnd,
            FeedbackOpen {
                current_url: url,
                endpoint: self.resolved_endpoint(),
                token: self.settings.feedback_webhook_token.clone(),
                qa_mode: self.args.qa_mode,
                environment: self.environment(),
                log_tail: format!("session tabs={} ts={}", self.session.tabs.len(), now_secs()),
            },
        );
    }

    fn open_settings(&mut self) {
        self.reload_settings();
        self.close_settings_view();
        self.settings_ui = SettingsWindow::open(
            self.hwnd,
            self.user_data_dir.clone(),
            self.settings.clone(),
            self.persistence.private_window,
        );
        self.attach_settings_view();
    }

    fn attach_settings_view(&mut self) {
        let Some(parent) = self.settings_ui.as_ref().map(|ui| ui.hwnd()) else {
            return;
        };
        if self.backend.is_none() {
            return;
        }
        let _ = write_bundled_ui(&self.user_data_dir);
        let boot = crate::settings_ui::boot_script(
            &self.user_data_dir,
            &self.settings,
            self.theme.dark,
            &self.security.permissions,
            self.adblock.profile(),
        );
        let url = settings_page_url(&self.user_data_dir, &boot);
        let ctx = Box::into_raw(Box::new(ViewCallbackCtx {
            hwnd: self.hwnd,
            tab_id: AtomicU64::new(SETTINGS_CALLBACK_TAB_ID),
            view: AtomicUsize::new(0),
        }));
        self.settings_ctx = ctx;
        let callbacks = GorkViewCallbacks {
            on_title_changed: Some(on_title_changed),
            on_url_changed: Some(on_url_changed),
            on_loading_changed: Some(on_loading_changed),
            user: ctx as *mut _,
        };
        let created = {
            let backend = self.backend.as_ref().expect("backend");
            unsafe { backend.create_view(parent.0 as *mut _, &url, Some(&callbacks)) }
        };
        if let Ok(view) = created {
            unsafe {
                (*self.settings_ctx)
                    .view
                    .store(view.as_raw() as usize, Ordering::SeqCst);
            }
            self.settings_view = Some(ViewHandleWrap(view));
            self.layout_modal_view(parent, view);
        } else {
            self.close_settings_view();
        }
    }

    fn close_settings_view(&mut self) {
        if let (Some(backend), Some(view)) = (&self.backend, self.settings_view.take()) {
            backend.destroy_view(view.0);
        }
        if !self.settings_ctx.is_null() {
            unsafe {
                drop(Box::from_raw(self.settings_ctx));
            }
            self.settings_ctx = ptr::null_mut();
        }
        if let Some(ui) = self.settings_ui.take() {
            ui.close();
        }
    }

    fn layout_modal_view(&self, parent: HWND, view: gork_backend::ViewHandle) {
        unsafe {
            let mut client = RECT::default();
            let _ = GetClientRect(parent, &mut client);
            if let Some(backend) = &self.backend {
                backend.resize_view(
                    view,
                    content_rect_to_view(
                        gork_core_types::layout::ContentRect {
                            x: 0,
                            y: 0,
                            width: client.right.max(1),
                            height: client.bottom.max(1),
                        },
                        96,
                    ),
                );
            }
        }
    }

    fn gork_ui_sender(&self, view: usize) -> gork_core_types::GorkUiModal {
        if view == 0 {
            return gork_core_types::GorkUiModal::Other;
        }
        if self
            .settings_view
            .is_some_and(|item| item.0.as_raw() as usize == view)
        {
            return gork_core_types::GorkUiModal::Settings;
        }
        if self
            .ask_gork_view
            .is_some_and(|item| item.0.as_raw() as usize == view)
        {
            return gork_core_types::GorkUiModal::Ask;
        }
        if self
            .library_view
            .is_some_and(|item| item.0.as_raw() as usize == view)
        {
            return gork_core_types::GorkUiModal::Library;
        }
        gork_core_types::GorkUiModal::Other
    }

    fn handle_gork_ui(&mut self, view: usize, url: &str) {
        let Some((host, action, pairs)) = parse_gork_ui(url) else {
            return;
        };
        if host == "interstitial" || host == "permission" || host == "certs" {
            if !gork_core_types::gork_ui_sender_allowed(&host, self.gork_ui_sender(view)) {
                return;
            }
            match (host.as_str(), &self.security.pending) {
                (
                    "interstitial",
                    crate::security_runtime::PendingSecurityUi::Interstitial { .. },
                ) => {
                    self.handle_interstitial_action(&action);
                }
                ("permission", crate::security_runtime::PendingSecurityUi::Permission { .. }) => {
                    self.handle_permission_action(&action);
                }
                ("certs", crate::security_runtime::PendingSecurityUi::Certs { .. }) => {
                    self.handle_cert_action(&action, &pairs);
                }
                _ => {}
            }
            return;
        }
        if !gork_core_types::gork_ui_sender_allowed(&host, self.gork_ui_sender(view)) {
            return;
        }
        match host.as_str() {
            "library" => self.handle_library_action(&action, &pairs),
            "settings" => {
                if action == "library" || action == "import-browser" {
                    self.close_settings_view();
                    self.open_library(LibraryTab::Bookmarks);
                    return;
                }
                if let Some(ui) = &self.settings_ui {
                    let reload = crate::settings_ui::handle_action(ui.hwnd(), &action, &pairs);
                    if action == "close" || action == "save" {
                        self.close_settings_view();
                    } else if reload.is_some() {
                        self.reload_settings();
                        if let Some(view) = self.settings_view {
                            let boot = crate::settings_ui::boot_script(
                                &self.user_data_dir,
                                &self.settings,
                                self.theme.dark,
                                &self.security.permissions,
                                self.adblock.profile(),
                            );
                            let next = settings_page_url(&self.user_data_dir, &boot);
                            if let Some(backend) = &self.backend {
                                let _ = backend.load_url(view.0, &next);
                            }
                        }
                    }
                }
            }
            "ask" => match action.as_str() {
                "close" => self.dismiss_ask_gork(),
                "mode" => {
                    if query_get(&pairs, "value") == "general" {
                        self.set_ask_gork_mode(AskGorkMode::General);
                    } else {
                        self.set_ask_gork_mode(AskGorkMode::ThisPage);
                    }
                    self.reload_ask_gork_view();
                }
                "sign-in" => self.open_grok_sign_in(),
                "summarize" => self.submit_ask_gork(true),
                "submit" => {
                    if let Some(ui) = &self.ask_gork_ui {
                        ui.set_question(query_get(&pairs, "q").to_string());
                    }
                    self.submit_ask_gork(false);
                }
                "stop" => self.cancel_ask_stream(),
                "clear" => {
                    self.cancel_ask_stream();
                    if let Some(id) = self.session.active {
                        self.ask_memory.clear_tab(id);
                    }
                    self.ask_gork.response.clear();
                    self.ask_gork.status.clear();
                    self.push_ask_gork_state();
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn handle_interstitial_action(&mut self, action: &str) {
        match action {
            "back" => {
                if let Some(id) = self.session.active {
                    if let Some(backend) = &self.backend {
                        if let Some(view) = self.views.get(&id).copied() {
                            backend.go_back(view.0);
                        }
                    }
                }
            }
            "continue-http" => {
                let crate::security_runtime::PendingSecurityUi::Interstitial {
                    allow_http,
                    http_url,
                } = self.security.pending.clone()
                else {
                    return;
                };
                if !allow_http {
                    return;
                }
                let host = gork_core_types::site_origin(&http_url)
                    .map(|origin| origin.host)
                    .unwrap_or_default();
                if self
                    .security
                    .hsts
                    .requires_https(&host, gork_security::hsts::now_unix())
                {
                    return;
                }
                self.security
                    .https_session
                    .allow_http_this_session(&http_url);
                if let Some(backend) = &self.backend {
                    backend.allow_http_host(&host);
                }
                self.security.pending = crate::security_runtime::PendingSecurityUi::None;
                self.navigate_to(&http_url);
            }
            _ => {}
        }
    }

    fn handle_permission_action(&mut self, action: &str) {
        let crate::security_runtime::PendingSecurityUi::Permission {
            origin,
            kind,
            request_id,
        } = self.security.pending.clone()
        else {
            return;
        };
        let decision = if action == "allow" {
            gork_security::PermissionDecision::Allow
        } else {
            gork_security::PermissionDecision::Deny
        };
        self.finish_permission_decision(&origin, kind, request_id, decision);
    }

    fn finish_permission_decision(
        &mut self,
        origin: &str,
        kind: gork_security::PermissionKind,
        request_id: u64,
        decision: gork_security::PermissionDecision,
    ) {
        self.security.permissions.remember(origin, kind, decision);
        let _ = self
            .security
            .permissions
            .save(&self.user_data_dir, self.persistence.private_window);
        if let Some(backend) = &self.backend {
            let allow = i32::from(decision == gork_security::PermissionDecision::Allow);
            let _ = backend.security_respond(request_id, allow, "");
        }
        self.security.pending = crate::security_runtime::PendingSecurityUi::None;
    }

    fn handle_cert_action(&mut self, action: &str, pairs: &[(String, String)]) {
        let crate::security_runtime::PendingSecurityUi::Certs {
            origin,
            certs,
            request_id,
            mtls_available,
        } = self.security.pending.clone()
        else {
            return;
        };
        if action == "cancel" {
            if request_id != 0 {
                if let Some(backend) = &self.backend {
                    let _ = backend.security_respond(request_id, 0, "");
                }
            }
            self.security.pending = crate::security_runtime::PendingSecurityUi::None;
            return;
        }
        if action == "select" {
            let thumb = crate::ui_assets::query_get(pairs, "thumb");
            let normalized = gork_certs::normalize_sha1_thumbprint(thumb);
            if let (Some(thumbprint), Some(_cert)) = (
                normalized.as_deref(),
                normalized
                    .as_deref()
                    .and_then(|value| gork_security::cert_by_thumbprint(&certs, value)),
            ) {
                self.security.cert_cache.remember(
                    &origin,
                    thumbprint,
                    self.persistence.private_window,
                );
                if request_id != 0 {
                    if let Some(backend) = &self.backend {
                        let decision = i32::from(mtls_available);
                        let _ = backend.security_respond(request_id, decision, thumbprint);
                    }
                }
            } else if request_id != 0 {
                if let Some(backend) = &self.backend {
                    let _ = backend.security_respond(request_id, 0, "");
                }
            }
            self.security.pending = crate::security_runtime::PendingSecurityUi::None;
        }
    }

    fn show_security_interstitial(&mut self, html: String, base_url: &str) {
        if let Some(id) = self.session.active {
            if let (Some(backend), Some(view)) = (&self.backend, self.views.get(&id).copied()) {
                let _ = backend.load_html(view.0, &html, base_url);
            }
        }
    }

    fn attach_ask_gork_view(&mut self) {
        let Some(parent) = self.ask_gork_ui.as_ref().map(|ui| ui.hwnd()) else {
            return;
        };
        if self.backend.is_none() {
            return;
        }
        self.close_ask_gork_view();
        let _ = write_bundled_ui(&self.user_data_dir);
        let url = ask_gork_page_url(&self.user_data_dir);
        let ctx = Box::into_raw(Box::new(ViewCallbackCtx {
            hwnd: self.hwnd,
            tab_id: AtomicU64::new(ASK_GORK_CALLBACK_TAB_ID),
            view: AtomicUsize::new(0),
        }));
        self.ask_gork_view_ctx = ctx;
        let callbacks = GorkViewCallbacks {
            on_title_changed: Some(on_title_changed),
            on_url_changed: Some(on_url_changed),
            on_loading_changed: Some(on_loading_changed),
            user: ctx as *mut _,
        };
        let created = {
            let backend = self.backend.as_ref().expect("backend");
            unsafe { backend.create_view(parent.0 as *mut _, &url, Some(&callbacks)) }
        };
        if let Ok(view) = created {
            unsafe {
                (*self.ask_gork_view_ctx)
                    .view
                    .store(view.as_raw() as usize, Ordering::SeqCst);
            }
            self.ask_gork_view = Some(ViewHandleWrap(view));
            self.layout_modal_view(parent, view);
            self.push_ask_gork_state();
        }
    }

    fn push_ask_gork_state(&mut self) {
        let Some(view) = self.ask_gork_view else {
            return;
        };
        let history = self
            .session
            .active
            .map(|tab| self.ask_memory.history(tab).to_vec())
            .unwrap_or_default();
        let script = gork_core_types::ask_gork::ask_gork_apply_script(
            &self.ask_gork,
            &history,
            self.theme.dark,
        );
        if let Some(backend) = &self.backend {
            unsafe {
                let _ = backend.evaluate_javascript_async(
                    view.0,
                    &script,
                    Some(ignore_js_result),
                    ptr::null_mut(),
                );
            }
        }
    }

    fn reload_ask_gork_view(&mut self) {
        self.push_ask_gork_state();
    }

    fn close_ask_gork_view(&mut self) {
        if let (Some(backend), Some(view)) = (&self.backend, self.ask_gork_view.take()) {
            backend.destroy_view(view.0);
        }
        if !self.ask_gork_view_ctx.is_null() {
            unsafe {
                drop(Box::from_raw(self.ask_gork_view_ctx));
            }
            self.ask_gork_view_ctx = ptr::null_mut();
        }
    }

    fn reload_settings(&mut self) {
        let mut settings =
            BrowserSettings::load_from_path(&BrowserSettings::settings_path(&self.user_data_dir));
        settings.feedback_webhook_token = load_token(&self.user_data_dir);
        self.theme = Theme::resolve(
            settings.glass_clarity,
            settings.glass_backdrop,
            settings.appearance,
        );
        apply_backdrop(self.hwnd, self.theme.dark, settings.glass_backdrop);
        self.session
            .compact
            .set_edge_zone_dip(settings.compact_edge_zone_dip);
        if settings.compact_mode && !self.session.compact.enabled {
            self.session.enable_compact_mode();
        } else if !settings.compact_mode && self.session.compact.enabled {
            self.session.disable_compact_mode();
        }
        self.settings = settings;
        if self.persistence.private_window {
            if let Some(profile) = crate::settings_ui::take_private_profile() {
                *self.adblock.profile_mut() = profile;
                self.adblock.rebuild();
            }
        } else {
            self.adblock = AdblockRuntime::load(&self.user_data_dir, false);
            if !self.settings.shield_mode.trim().is_empty() {
                self.adblock.profile_mut().global_mode =
                    ShieldMode::parse(&self.settings.shield_mode);
                self.adblock.rebuild();
            }
        }
        self.painter.discard();
        self.sync_adblock();
        if let Some(backend) = &self.backend {
            backend.set_security_flags(
                self.settings.https_first,
                self.settings.block_third_party_cookies,
                self.settings.block_popups,
            );
        }
        self.layout_children();
        self.sync_compact_overlay();
    }

    fn sync_adblock(&self) {
        let mode = if !self.settings.adblock_enabled {
            ShieldMode::Off
        } else {
            self.adblock.profile().global_mode
        };
        if let Some(backend) = &self.backend {
            backend.set_adblock_enabled(mode.enabled());
            backend.set_adblock_shield_mode(mode.as_ffi());
            let _ = backend.set_adblock_domains(&self.adblock.domain_fallback_list());
            if let Ok(json) = self.adblock.content_blocker_json(mode) {
                let _ = backend.set_content_blocker_json(&json);
            }
            let ids: Vec<_> = self.views.keys().copied().collect();
            for id in ids {
                let Some(view) = self.views.get(&id).copied() else {
                    continue;
                };
                let url = self
                    .session
                    .tab(id)
                    .map(|tab| tab.url.clone())
                    .unwrap_or_default();
                let site_mode = if mode.enabled() {
                    self.adblock.effective_mode(&url)
                } else {
                    ShieldMode::Off
                };
                let css = if site_mode.enabled() {
                    self.adblock.cosmetic_css(&url)
                } else {
                    String::new()
                };
                let script = if site_mode.enabled() {
                    self.adblock.cosmetic_script(&url)
                } else {
                    String::new()
                };
                let _ = backend.set_view_adblock(view.0, site_mode.as_ffi(), &css, &script);
            }
        }
    }

    fn shield_popover_alive(&self) -> bool {
        self.shield_ui.as_ref().is_some_and(|ui| unsafe {
            windows::Win32::UI::WindowsAndMessaging::IsWindow(ui.hwnd).as_bool()
        })
    }

    fn close_shield(&mut self) {
        if let Some(ui) = self.shield_ui.take() {
            ui.close();
        }
    }

    fn open_shield(&mut self) {
        if !self.shield_popover_alive() {
            self.shield_ui = None;
        }
        match gork_adblock::shield_click_action(self.shield_ui.is_some()) {
            gork_adblock::ShieldClickAction::Cycle => {
                self.cycle_site_shield();
            }
            gork_adblock::ShieldClickAction::Open => {
                self.open_shield_fresh();
            }
        }
    }

    fn open_shield_fresh(&mut self) {
        let (mode, blocked, domains, host) = self.shield_snapshot();
        self.shield_ui =
            crate::shield_ui::ShieldPopover::open(self.hwnd, mode, blocked, domains, host);
    }

    fn shield_snapshot(&self) -> (i32, u32, String, String) {
        let url = self
            .session
            .active_tab()
            .map(|tab| tab.url.clone())
            .unwrap_or_default();
        let host = gork_adblock::extract_host(&url).unwrap_or_default();
        let mode = self.adblock.effective_mode(&url).as_ffi();
        let (blocked, domains) =
            if let (Some(backend), Some(tab)) = (&self.backend, self.session.active_tab()) {
                if let Some(view) = self.views.get(&tab.id).copied() {
                    (
                        backend.view_blocked_count(view.0),
                        backend.view_blocked_domains(view.0),
                    )
                } else {
                    (0, String::new())
                }
            } else {
                (0, String::new())
            };
        (mode, blocked, domains, host)
    }

    fn cycle_site_shield(&mut self) {
        let Some(tab) = self.session.active_tab() else {
            return;
        };
        let url = tab.url.clone();
        let host = gork_adblock::extract_host(&url).unwrap_or_default();
        if host.is_empty() {
            return;
        }
        let Some(next) =
            gork_adblock::cycle_shield_once(self.shield_cycling, self.adblock.effective_mode(&url))
        else {
            return;
        };
        self.shield_cycling = true;
        self.adblock
            .profile_mut()
            .set_site_override(&host, Some(next));
        self.adblock.rebuild();
        if self.persistence.may_write_adblock() {
            let _ = self.adblock.persist(&self.user_data_dir);
        }
        self.sync_adblock();
        self.close_shield();
        self.open_shield_fresh();
        self.shield_cycling = false;
    }

    fn tick_idle(&mut self) {
        if let Some(backend) = &self.backend {
            backend.tick_idle(1000);
        }
        self.refresh_live_view();
        if let Some(backend) = &self.backend {
            let ids: Vec<TabId> = self.views.keys().copied().collect();
            for id in ids {
                if let Some(view) = self.views.get(&id).copied() {
                    let sleeping = backend.view_is_sleeping(view.0);
                    if let Some(tab) = self.session.tab_mut(id) {
                        tab.sleeping = sleeping;
                    }
                }
            }
        }
        if let (Some(backend), Some(view)) = (&self.backend, self.active_view()) {
            if backend.view_is_loading(view.0) {
                self.loading = true;
            } else if self.loading {
                self.loading = false;
                if let Some(tab) = self.session.active_tab_mut() {
                    tab.loading = false;
                }
            }
        }
    }

    fn show_overlay(&mut self) {
        if !self.session.compact.enabled {
            return;
        }
        if self.compact_ui.is_none() {
            self.compact_ui = crate::compact_overlay::CompactOverlay::create(self.hwnd).ok();
        }
        self.sync_compact_overlay();
    }

    fn hide_overlay(&mut self) {
        if let Some(ui) = self.compact_ui.as_mut() {
            ui.hide_all();
        }
        if !self.overlay.0.is_null() {
            unsafe {
                let _ = DestroyWindow(self.overlay);
            }
            self.overlay = HWND::default();
        }
        self.session.chrome.compact_overlay = false;
    }

    fn destroy_compact_overlay(&mut self) {
        if let Some(mut ui) = self.compact_ui.take() {
            ui.destroy();
        }
        self.hide_overlay();
    }

    fn sync_compact_overlay(&mut self) {
        if !self.session.compact.enabled {
            if let Some(ui) = self.compact_ui.as_ref() {
                ui.hide_all();
            }
            return;
        }
        if self.compact_ui.is_none() {
            self.compact_ui = crate::compact_overlay::CompactOverlay::create(self.hwnd).ok();
        }
        let show = self.session.compact.sidebar_visible();
        if let Some(ui) = self.compact_ui.as_ref() {
            ui.layout(
                self.hwnd,
                self.session.compact.edge_zone_dip,
                self.session.chrome.sidebar_width_dip,
                show,
            );
        }
        if show {
            let text = read_hwnd_text(self.omnibar);
            if let Some(ui) = self.compact_ui.as_mut() {
                ui.paint_sidebar(
                    &self.session,
                    &self.theme,
                    &text,
                    self.hover,
                    self.tab_scroll,
                );
            }
        }
        self.session.chrome.compact_overlay = show;
    }

    fn tick_compact(&mut self) {
        if !self.session.compact.enabled {
            return;
        }
        let now = now_ms();
        crate::compact_overlay::apply_pointer(&mut self.session, self.hwnd, now);
        if self.session.compact.sidebar_visible() {
            self.show_overlay();
        } else {
            self.sync_compact_overlay();
        }
        let _ = crate::compact_overlay::animations_enabled();
    }

    fn install_phase9_callbacks(&mut self) {
        let ctx = Box::into_raw(Box::new(Phase9Ctx { hwnd: self.hwnd }));
        self.phase9_ctx = ctx;
        if let Some(backend) = &self.backend {
            unsafe {
                backend.set_glance_callback(Some(on_glance_request), ctx as *mut _);
                backend.set_download_callback(Some(on_download_event), ctx as *mut _);
                backend.set_media_callback(Some(on_media_event), ctx as *mut _);
            }
        }
    }

    fn open_command_palette(&mut self) {
        if let Some(modal) = self.command_palette.take() {
            modal.close();
        }
        self.command_palette =
            crate::command_palette_modal::CommandPaletteModal::open(self.hwnd, &self.session);
    }

    fn open_downloads_popup(&mut self) {
        if let Some(ui) = self.downloads_ui.take() {
            ui.close();
        }
        self.downloads_ui =
            crate::downloads_popup::DownloadsPopup::open(self.hwnd, &self.downloads);
    }

    fn apply_palette_action(&mut self, action: gork_core_types::PaletteAction) {
        use gork_core_types::PaletteAction::*;
        match action {
            NewTab => {
                self.session.open_tab("about:blank");
                self.activate_current_tab();
            }
            CloseTab => {
                if let Some(id) = self.session.active {
                    self.close_tab_ui(id, false);
                }
            }
            ReopenClosedTab => {
                self.session.reopen_closed();
                self.activate_current_tab();
            }
            UnloadTab => {
                if let Some(id) = self.session.active {
                    self.unload_tab_ui(id);
                }
            }
            UnloadOtherTabs => {
                let keep = self.session.active;
                let ids: Vec<TabId> = self
                    .session
                    .tabs
                    .iter()
                    .map(|t| t.id)
                    .filter(|id| Some(*id) != keep)
                    .collect();
                for id in ids {
                    self.unload_tab_ui(id);
                }
            }
            ToggleCompactMode => self.toggle_compact_mode(),
            SplitVertical => {
                self.session.split_vertical();
                self.toggle_split_view_refresh();
            }
            SplitHorizontal => {
                self.session.split_horizontal();
                self.toggle_split_view_refresh();
            }
            SplitGrid => {
                self.session.split_grid();
                self.toggle_split_view_refresh();
            }
            SwapPanes => {
                self.session.swap_split_panes();
                self.activate_current_tab();
            }
            Unsplit => {
                self.session.unsplit();
                self.activate_current_tab();
            }
            CopyCurrentUrl => self.copy_current_url(),
            ToggleBookmark => self.toggle_bookmark_active(),
            OpenDownloads => self.open_downloads_popup(),
            OpenSettings => self.open_settings(),
            OpenShield => self.open_shield(),
            AskGork => self.open_ask_gork(),
            SendFeedback => self.open_feedback(),
            ToggleMuteActiveTab => self.toggle_active_mute(),
            PictureInPicture => self.open_pip(),
            SwitchWorkspace(index) => {
                self.session.switch_workspace(index);
                self.activate_current_tab();
            }
            CreateWorkspace => {
                self.session.add_workspace("Workspace");
                self.activate_current_tab();
            }
            RenameWorkspace => {
                let current = self.session.workspace_name().to_string();
                self.workspace_rename = WorkspaceRename::open(self.hwnd, &current);
            }
            JumpTab {
                tab_id,
                workspace_index,
            } => {
                self.session.switch_workspace(workspace_index);
                self.session.activate(TabId(tab_id));
                self.activate_current_tab();
            }
            NewPersonalTab => self.open_container_tab("personal"),
            NewWorkTab => self.open_container_tab("work"),
            NewShoppingTab => self.open_container_tab("shopping"),
            NewPrivateWindow => self.open_private_window(),
            AskGorkAboutSelection => self.ask_gork_about_selection(),
            OpenLibrary => self.open_library(LibraryTab::Bookmarks),
            OpenHistory => self.open_library(LibraryTab::History),
            NewWindow => self.open_new_window(),
            OpenBoosts => self.open_library(LibraryTab::Boosts),
            OpenShortcuts => self.open_library(LibraryTab::Shortcuts),
        }
    }

    fn show_container_picker(&mut self) {
        unsafe {
            let menu =
                windows::Win32::UI::WindowsAndMessaging::CreatePopupMenu().unwrap_or_default();
            if menu.0.is_null() {
                return;
            }
            let append = |id: u32, label: windows::core::PCWSTR| {
                let _ = windows::Win32::UI::WindowsAndMessaging::AppendMenuW(
                    menu,
                    windows::Win32::UI::WindowsAndMessaging::MF_STRING,
                    id as usize,
                    label,
                );
            };
            append(5201, w!("New Personal Tab"));
            append(5202, w!("New Work Tab"));
            append(5203, w!("New Shopping Tab"));
            append(5204, w!("New Private Window"));
            let mut pt = windows::Win32::Foundation::POINT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt);
            let cmd = windows::Win32::UI::WindowsAndMessaging::TrackPopupMenuEx(
                menu,
                (windows::Win32::UI::WindowsAndMessaging::TPM_RETURNCMD
                    | windows::Win32::UI::WindowsAndMessaging::TPM_RIGHTBUTTON)
                    .0,
                pt.x,
                pt.y,
                self.hwnd,
                None,
            );
            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyMenu(menu);
            match cmd.0 as u32 {
                5201 => self.open_container_tab("personal"),
                5202 => self.open_container_tab("work"),
                5203 => self.open_container_tab("shopping"),
                5204 => self.open_private_window(),
                _ => {}
            }
        }
    }

    fn copy_selected_totp(&mut self) {
        let selected = self.passwords.selected;
        let Some(row) = self.passwords.rows.get(selected) else {
            return;
        };
        if row.totp_code.is_empty() {
            return;
        }
        let _ = crate::http::copy_to_clipboard(self.hwnd, &row.totp_code);
        self.show_toast("Copied TOTP");
    }

    fn autofill_selected_totp(&mut self) {
        let selected = self.passwords.selected;
        let Some(&vault_index) = self.password_match_indices.get(selected) else {
            return;
        };
        let active_url = self
            .session
            .active_tab()
            .map(|tab| tab.url.clone())
            .unwrap_or_default();
        let Some(expected_origin) = normalized_https_origin(&active_url) else {
            return;
        };
        let entry_origin = self.passwords_vault.as_ref().and_then(|vault| {
            vault
                .credential_at(vault_index)
                .and_then(|entry| normalized_https_origin(&entry.url))
        });
        if entry_origin.as_deref() != Some(expected_origin.as_str()) {
            return;
        }
        let code = self.passwords_vault.as_ref().and_then(|vault| {
            vault.credential_at(vault_index).and_then(|entry| {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                gork_core_types::totp_now(entry.totp_material(), now).map(|item| item.code)
            })
        });
        let Some(code) = code else {
            return;
        };
        let live_url = self
            .session
            .active_tab()
            .map(|tab| tab.url.clone())
            .unwrap_or_default();
        if normalized_https_origin(&live_url).as_deref() != Some(expected_origin.as_str()) {
            return;
        }
        if let (Some(backend), Some(view)) = (&self.backend, self.active_view()) {
            let _ = backend.autofill_totp(view.0, &code, &expected_origin);
        }
        self.dismiss_passwords();
    }

    fn open_container_tab(&mut self, container_id: &str) {
        self.blur_active_view();
        self.session
            .open_tab_in_container("about:blank", container_id);
        let name = self.containers.display_name(container_id);
        self.show_toast(&format!("New {name} tab"));
        self.activate_current_tab();
    }

    fn reopen_in_container(&mut self, tab: Option<TabId>, container_id: &str) {
        let Some(id) = tab.or(self.session.active) else {
            return;
        };
        if let Some(created) = self.session.reopen_tab_in_container(id, container_id) {
            let _ = created;
            self.activate_current_tab();
        }
    }

    fn open_private_window(&mut self) {
        let Ok(exe) = env::current_exe() else {
            return;
        };
        let mut cmd = std::process::Command::new(exe);
        cmd.arg("--private");
        cmd.arg(format!("--user-data-dir={}", self.user_data_dir.display()));
        if self.args.qa_mode {
            cmd.arg("--qa-mode");
        }
        let _ = cmd.spawn();
    }

    fn cancel_ask_stream(&mut self) {
        if let Some(mut stream) = self.ask_stream.take() {
            stream.cancel();
        }
        self.ask_gork.streaming = false;
        self.ask_stream_tab = None;
    }

    fn install_phase10_callbacks(&mut self) {
        let ctx = Box::into_raw(Box::new(Phase10Ctx { hwnd: self.hwnd }));
        self.phase10_ctx = ctx;
        if let Some(backend) = &self.backend {
            unsafe {
                backend.set_script_message_callback(Some(on_script_message), ctx as *mut _);
            }
        }
    }

    fn install_security_callback(&mut self) {
        let ctx = Box::into_raw(Box::new(Phase10Ctx { hwnd: self.hwnd }));
        self.security_ctx = ctx;
        if let Some(backend) = &self.backend {
            unsafe {
                backend.set_security_callback(Some(on_security_event), ctx as *mut _);
            }
        }
    }

    fn handle_security_event(&mut self, kind: i32, payload: &str) {
        match kind {
            1 => {
                let mut lines = payload.split('\n');
                let origin = lines.next().unwrap_or(payload).to_string();
                let request_id = lines
                    .next()
                    .and_then(|value| value.parse::<u64>().ok())
                    .unwrap_or(0);
                let issuer_hints: Vec<String> = lines
                    .next()
                    .unwrap_or("")
                    .split(';')
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(ToOwned::to_owned)
                    .collect();
                let mtls_available = lines.next() != Some("0");
                let cache_key = origin.trim().to_ascii_lowercase();
                if request_id != 0 {
                    if self.security.cert_cache_attempted.contains(&cache_key) {
                        self.security
                            .cert_cache
                            .forget(&origin, self.persistence.private_window);
                        self.security.cert_cache_attempted.remove(&cache_key);
                    } else if let Some(thumb) = self
                        .security
                        .cert_cache
                        .lookup(&origin, self.persistence.private_window)
                    {
                        self.security.cert_cache_attempted.insert(cache_key);
                        if let Some(backend) = &self.backend {
                            let decision = i32::from(mtls_available);
                            let _ = backend.security_respond(request_id, decision, thumb);
                        }
                        return;
                    }
                }
                let certs = gork_security::filter_client_certificates(
                    &gork_certs::enumerate_personal_client_certificates(),
                    &gork_security::ClientCertFilter {
                        now_unix: gork_security::hsts::now_unix() as i64,
                        issuer_dn: None,
                        subject_dn: None,
                        issuer_hints,
                    },
                );
                self.security.pending = crate::security_runtime::PendingSecurityUi::Certs {
                    origin: origin.clone(),
                    certs: certs.clone(),
                    request_id,
                    mtls_available,
                };
                let chosen = if self.args.qa_mode {
                    None
                } else {
                    prompt_client_certificate(self.hwnd, &origin, &certs)
                };
                if let Some(thumbprint) = chosen {
                    self.security.cert_cache.remember(
                        &origin,
                        &thumbprint,
                        self.persistence.private_window,
                    );
                    self.security.cert_cache_attempted.insert(cache_key);
                    if request_id != 0 {
                        if let Some(backend) = &self.backend {
                            let decision = i32::from(mtls_available);
                            let _ = backend.security_respond(request_id, decision, &thumbprint);
                        }
                    }
                } else if request_id != 0 {
                    if let Some(backend) = &self.backend {
                        let _ = backend.security_respond(request_id, 0, "");
                    }
                }
                self.security.pending = crate::security_runtime::PendingSecurityUi::None;
            }
            2 => {
                let Some((kind, origin, request_id)) =
                    gork_security::parse_permission_event(payload)
                else {
                    return;
                };
                if let Some(decision) = self.security.permissions.decision(&origin, kind) {
                    self.finish_permission_decision(&origin, kind, request_id, decision);
                    if payload.starts_with("user-media\n") {
                        self.security.permissions.remember(
                            &origin,
                            gork_security::PermissionKind::Microphone,
                            decision,
                        );
                    }
                    return;
                }
                self.security.pending = crate::security_runtime::PendingSecurityUi::Permission {
                    origin: origin.clone(),
                    kind,
                    request_id,
                };
                let allow = if self.args.qa_mode {
                    false
                } else {
                    prompt_site_permission(self.hwnd, &origin, kind.as_str())
                };
                let decision = if allow {
                    gork_security::PermissionDecision::Allow
                } else {
                    gork_security::PermissionDecision::Deny
                };
                self.finish_permission_decision(&origin, kind, request_id, decision);
                if payload.starts_with("user-media\n") {
                    self.security.permissions.remember(
                        &origin,
                        gork_security::PermissionKind::Microphone,
                        decision,
                    );
                    let _ = self
                        .security
                        .permissions
                        .save(&self.user_data_dir, self.persistence.private_window);
                }
            }
            3 => {
                if let Some(id) = self.session.active {
                    self.https_first_upgrades.remove(&id);
                }
                self.security.pending = crate::security_runtime::PendingSecurityUi::Interstitial {
                    allow_http: false,
                    http_url: String::new(),
                };
                self.show_security_interstitial(
                    gork_security::tls_interstitial_html(
                        payload,
                        "The certificate could not be validated.",
                        "",
                        "",
                        "",
                    ),
                    "gork-ui://interstitial/",
                );
            }
            4 => {
                if matches!(
                    self.security.pending,
                    crate::security_runtime::PendingSecurityUi::Interstitial {
                        allow_http: false,
                        ..
                    }
                ) {
                    return;
                }
                let http = payload.replacen("https://", "http://", 1);
                let host = gork_core_types::site_origin(payload)
                    .map(|origin| origin.host)
                    .unwrap_or_default();
                let hsts = self
                    .security
                    .hsts
                    .requires_https(&host, gork_security::hsts::now_unix());
                let upgraded = self
                    .session
                    .active
                    .is_some_and(|id| self.https_first_upgrades.contains_key(&id));
                let allow_http = gork_security::https_http_fallback_allowed(hsts, upgraded, false);
                self.security.pending = crate::security_runtime::PendingSecurityUi::Interstitial {
                    allow_http,
                    http_url: http.clone(),
                };
                self.show_security_interstitial(
                    gork_security::https_fallback_html_with_http(&http, allow_http),
                    "gork-ui://interstitial/",
                );
            }
            5 => {
                let current = self
                    .session
                    .active_tab()
                    .map(|tab| tab.url.clone())
                    .unwrap_or_default();
                if gork_security::navigation_decision(&gork_security::NavigationRequest {
                    current_url: &current,
                    target_url: payload,
                    is_main_frame: true,
                    is_popup: true,
                }) == gork_security::NavigationDecision::BlockInternal
                {
                    return;
                }
                if gork_security::is_gork_ui(payload) || gork_security::is_file_url(payload) {
                    return;
                }
                self.session.open_tab(payload);
                self.activate_current_tab();
            }
            _ => {}
        }
    }

    fn handle_login_message(&mut self, native_origin: &str, body: &str) {
        if !self.persistence.may_prompt_save_login() {
            return;
        }
        let Some(submission) = gork_core_types::bind_native_login_origin(body, native_origin)
        else {
            return;
        };
        let saved = self
            .passwords_vault
            .as_ref()
            .map(|vault| {
                vault
                    .entries()
                    .iter()
                    .map(|entry| gork_core_types::SavedLogin {
                        origin: entry.url.clone(),
                        username: entry.username.clone(),
                        password: entry.password.clone(),
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if self.passwords_vault.is_none() {
            let _ = self.ensure_passwords_vault();
        }
        match gork_core_types::decide_save_login(
            self.persistence,
            &submission,
            &saved,
            &self.never_save,
        ) {
            gork_core_types::SaveLoginDecision::PromptSave
            | gork_core_types::SaveLoginDecision::PromptUpdate => {
                let update = matches!(
                    gork_core_types::decide_save_login(
                        self.persistence,
                        &submission,
                        &saved,
                        &self.never_save
                    ),
                    gork_core_types::SaveLoginDecision::PromptUpdate
                );
                if let Some(ui) = self.save_login_ui.take() {
                    ui.close();
                }
                self.save_login_ui = crate::save_login_ui::SaveLoginPopup::open(
                    self.hwnd,
                    &submission.origin,
                    &submission.username,
                    update,
                );
                self.pending_login = Some(submission);
            }
            _ => {}
        }
    }

    fn accept_save_login(&mut self) {
        let Some(pending) = self.pending_login.take() else {
            return;
        };
        if self.ensure_passwords_vault() {
            if let Some(vault) = self.passwords_vault.as_mut() {
                let _ = vault.save_login(&pending.origin, &pending.username, &pending.password);
            }
        }
        if let Some(ui) = self.save_login_ui.take() {
            ui.close();
        }
    }

    fn never_save_login(&mut self) {
        if let Some(pending) = self.pending_login.take() {
            gork_core_types::save_login::add_never_save_origin(
                &mut self.never_save,
                &pending.origin,
            );
            if self.persistence.may_write_session() {
                let _ = gork_core_types::save_never_save(&self.user_data_dir, &self.never_save);
            }
        }
        if let Some(ui) = self.save_login_ui.take() {
            ui.close();
        }
    }

    fn dismiss_save_login(&mut self) {
        self.pending_login = None;
        if let Some(ui) = self.save_login_ui.take() {
            ui.close();
        }
    }

    fn ask_gork_about_selection(&mut self) {
        let Some(view) = self.active_view() else {
            self.open_ask_gork();
            return;
        };
        let ctx = Box::into_raw(Box::new(Phase10Ctx { hwnd: self.hwnd }));
        if let Some(backend) = &self.backend {
            unsafe {
                let _ = backend.evaluate_javascript_async(
                    view.0,
                    "String(window.getSelection()||'')",
                    Some(on_js_selection),
                    ctx as *mut _,
                );
            }
        }
    }

    fn apply_selection_context(&mut self, selected: String) {
        self.open_ask_gork();
        self.ask_gork.attach_selection(&selected);
        if self.ask_gork.question.trim().is_empty() {
            self.ask_gork
                .set_question("Explain the selected text.".to_string());
        }
        self.refresh_ask_gork_ui();
    }

    fn toggle_split_view_refresh(&mut self) {
        if let Some(split) = self.session.split.clone() {
            for id in split.pane_ids() {
                let url = self
                    .session
                    .tab(id)
                    .map(|t| t.url.clone())
                    .unwrap_or_else(|| "about:blank".into());
                let _ = self.ensure_tab_view(id, &url);
            }
            self.activate_current_tab();
            self.layout_children();
            for id in split.pane_ids() {
                if let (Some(backend), Some(view)) = (&self.backend, self.views.get(&id).copied()) {
                    let live = backend.live_view(view.0);
                    self.views.insert(id, ViewHandleWrap(live));
                    backend.present_view(live);
                }
            }
            self.log_split_diagnostics();
        } else {
            self.activate_current_tab();
        }
    }

    fn toggle_active_mute(&mut self) {
        let Some(id) = self.session.active else {
            return;
        };
        if let (Some(backend), Some(view)) = (&self.backend, self.views.get(&id).copied()) {
            let muted = backend.view_is_muted(view.0);
            backend.set_view_muted(view.0, !muted);
        }
    }

    fn open_pip(&mut self) {
        if self.pip.is_some() {
            self.close_pip();
            return;
        }
        let source = self.media_tab.or(self.session.active);
        self.pip_source = source;
        self.pip = crate::pip_window::PipWindow::open(self.hwnd);
        let url = source
            .and_then(|id| self.session.tab(id).map(|t| t.url.clone()))
            .or_else(|| self.session.active_tab().map(|t| t.url.clone()))
            .unwrap_or_else(|| "about:blank".into());
        if let (Some(backend), Some(view)) = (
            &self.backend,
            source.and_then(|id| self.views.get(&id).copied()),
        ) {
            if !backend.view_is_muted(view.0) {
                backend.set_view_muted(view.0, true);
                self.pip_muted_source = true;
            }
        }
        if let (Some(pip), Some(backend)) = (&self.pip, &self.backend) {
            let ctx = Box::into_raw(Box::new(ViewCallbackCtx {
                hwnd: self.hwnd,
                tab_id: AtomicU64::new(GLANCE_CALLBACK_TAB_ID),
                view: AtomicUsize::new(0),
            }));
            self.pip_ctx = ctx;
            let callbacks = GorkViewCallbacks {
                on_title_changed: Some(on_title_changed),
                on_url_changed: Some(on_url_changed),
                on_loading_changed: Some(on_loading_changed),
                user: ctx as *mut _,
            };
            let container = source
                .and_then(|id| self.session.tab(id).map(|tab| tab.container_id.clone()))
                .unwrap_or_else(|| "personal".into());
            if let Ok(view) = unsafe {
                backend.create_view_ex(
                    pip.hwnd.0 as *mut _,
                    &url,
                    Some(&callbacks),
                    &container,
                    self.persistence.private_window,
                )
            } {
                backend.resize_view(
                    view,
                    content_rect_to_view(
                        gork_core_types::layout::ContentRect {
                            x: 0,
                            y: 0,
                            width: 420,
                            height: 260,
                        },
                        96,
                    ),
                );
                unsafe {
                    (*self.pip_ctx)
                        .view
                        .store(view.as_raw() as usize, Ordering::SeqCst);
                }
                self.pip_view = Some(ViewHandleWrap(view));
            }
        }
    }

    fn resize_pip_view(&mut self) {
        let Some(pip) = &self.pip else {
            return;
        };
        let mut client = RECT::default();
        let dpi = unsafe {
            let _ = GetClientRect(pip.hwnd, &mut client);
            GetDpiForWindow(pip.hwnd)
        };
        if let (Some(backend), Some(view)) = (&self.backend, self.pip_view) {
            backend.resize_view(
                view.0,
                content_rect_to_view(
                    gork_core_types::layout::ContentRect {
                        x: 0,
                        y: 0,
                        width: px_to_dip(client.right.max(1), dpi),
                        height: px_to_dip(client.bottom.max(1), dpi),
                    },
                    dpi,
                ),
            );
        }
    }

    fn close_pip(&mut self) {
        if let (Some(backend), Some(view)) = (&self.backend, self.pip_view.take()) {
            backend.destroy_view(view.0);
        }
        if !self.pip_ctx.is_null() {
            unsafe {
                drop(Box::from_raw(self.pip_ctx));
            }
            self.pip_ctx = ptr::null_mut();
        }
        if self.pip_muted_source {
            if let (Some(id), Some(backend)) = (self.pip_source, &self.backend) {
                if let Some(view) = self.views.get(&id).copied() {
                    backend.set_view_muted(view.0, false);
                }
            }
            self.pip_muted_source = false;
        }
        self.pip_source = None;
        if let Some(pip) = self.pip.take() {
            pip.close();
        }
    }

    fn poll_media(&mut self) {
        let mut query: Vec<(TabId, ViewHandleWrap)> = self
            .session
            .visible_tab_ids()
            .into_iter()
            .filter_map(|id| self.views.get(&id).copied().map(|view| (id, view)))
            .collect();
        if let Some(id) = self.media_tab {
            if let Some(view) = self.views.get(&id).copied() {
                if !query.iter().any(|(tab, _)| *tab == id) {
                    query.push((id, view));
                }
            }
        }
        let mut live = None;
        let mut muted = false;
        let mut playing = false;
        if let Some(backend) = &self.backend {
            for (id, view) in &query {
                let _ = backend.refresh_media_state(view.0);
                if backend.view_is_audible(view.0) || backend.view_is_muted(view.0) {
                    live = Some(*id);
                    muted = backend.view_is_muted(view.0);
                    playing = backend.view_is_audible(view.0);
                }
            }
        }
        if let Some(id) = live {
            self.media_tab = Some(id);
            self.session.media_tab = Some(id);
            self.session.media_muted = muted;
            self.session.media_playing = playing;
        } else if let Some(id) = self.media_tab {
            if self.session.tab(id).is_some() {
                self.session.media_tab = Some(id);
                self.session.media_playing = false;
                if let (Some(backend), Some(view)) = (&self.backend, self.views.get(&id).copied()) {
                    self.session.media_muted = backend.view_is_muted(view.0);
                }
            } else {
                self.clear_media_tab();
            }
        }
    }

    fn handle_media_event(&mut self, payload: MediaEventPayload) {
        let tab = self
            .views
            .iter()
            .find_map(|(id, view)| (view.0.as_raw() as usize == payload.view).then_some(*id));
        if payload.audible != 0 || payload.muted != 0 {
            if let Some(id) = tab {
                self.media_tab = Some(id);
                self.session.media_tab = Some(id);
                self.session.media_muted = payload.muted != 0;
                self.session.media_playing = payload.audible != 0;
            }
        } else if tab == self.media_tab {
            self.session.media_playing = false;
            self.session.media_muted = payload.muted != 0;
        }
        self.invalidate_sidebar();
    }

    fn clear_media_tab(&mut self) {
        self.media_tab = None;
        self.session.media_tab = None;
        self.session.media_muted = false;
        self.session.media_playing = false;
        self.invalidate_sidebar();
    }

    fn invalidate_sidebar(&mut self) {
        self.painter.discard();
        let (dpi, metrics, _) = self.metrics();
        let card = self.session.chrome.sidebar_card_rect(metrics);
        let rect = RECT {
            left: scale(card.x, dpi),
            top: scale(card.y, dpi),
            right: scale(card.right(), dpi),
            bottom: scale(card.bottom(), dpi),
        };
        unsafe {
            let _ = InvalidateRect(self.hwnd, Some(&rect), false);
        }
    }

    fn media_play_pause(&mut self) {
        let Some(id) = self.media_tab.or(self.session.active) else {
            return;
        };
        if let (Some(backend), Some(view)) = (&self.backend, self.views.get(&id).copied()) {
            backend.media_play_pause(view.0);
            let _ = backend.refresh_media_state(view.0);
        }
    }

    fn media_toggle_mute(&mut self) {
        let Some(id) = self.media_tab.or(self.session.active) else {
            return;
        };
        if let (Some(backend), Some(view)) = (&self.backend, self.views.get(&id).copied()) {
            let muted = backend.view_is_muted(view.0);
            backend.set_view_muted(view.0, !muted);
            self.session.media_muted = !muted;
        }
    }

    fn media_jump_to_tab(&mut self) {
        if let Some(id) = self.media_tab {
            self.session.activate(id);
            self.activate_current_tab();
        }
    }

    fn handle_download_event(&mut self, payload: DownloadEventPayload) {
        use gork_core_types::{bind_runtime_download_id, DownloadRecord, DownloadState};
        let store_id =
            bind_runtime_download_id(&self.downloads, &mut self.download_runtime_ids, payload.id);
        let existed = self
            .downloads
            .entries
            .iter()
            .any(|item| item.id == store_id);
        let mut record = self
            .downloads
            .entries
            .iter()
            .find(|item| item.id == store_id)
            .cloned()
            .unwrap_or_else(|| {
                DownloadRecord::start(
                    store_id,
                    payload.url.clone(),
                    payload.filename.clone(),
                    &payload.path,
                )
            });
        record.filename = if payload.filename.is_empty() {
            record.filename
        } else {
            payload.filename
        };
        if !payload.path.is_empty() {
            record.path = payload.path;
        }
        record.receive(
            payload.received,
            (payload.total > 0).then_some(payload.total),
        );
        match payload.state {
            1 => {
                record.finish();
                crate::security_runtime::write_motw(
                    &record.path,
                    &record.url,
                    &record.url,
                    self.persistence.private_window,
                );
            }
            2 => record.fail("download failed"),
            3 => record.cancel(),
            _ => record.state = DownloadState::InProgress,
        }
        let persist = !existed || payload.state != 0;
        self.downloads.upsert(record);
        if persist && !self.persistence.private_window {
            crate::downloads_store::save(&self.user_data_dir, &self.downloads);
        }
        if let Some(ui) = &self.downloads_ui {
            ui.refresh_store(&self.downloads);
        }
    }

    fn handle_download_action(&mut self, action: crate::downloads_popup::DownloadUiAction) {
        match action {
            crate::downloads_popup::DownloadUiAction::Cancel(id) => {
                if let Some(rt_id) =
                    gork_core_types::runtime_id_for_store(&self.download_runtime_ids, id)
                {
                    if let Some(backend) = &self.backend {
                        backend.cancel_download(rt_id);
                    }
                }
                if let Some(item) = self.downloads.get_mut(id) {
                    item.cancel();
                }
                if !self.persistence.private_window {
                    crate::downloads_store::save(&self.user_data_dir, &self.downloads);
                }
            }
            crate::downloads_popup::DownloadUiAction::Open(path) => {
                open_download_path_checked(&path, false);
            }
            crate::downloads_popup::DownloadUiAction::Reveal(path) => {
                open_download_path(&path, true);
            }
            crate::downloads_popup::DownloadUiAction::Remove(id) => {
                self.downloads.remove(id);
                if !self.persistence.private_window {
                    crate::downloads_store::save(&self.user_data_dir, &self.downloads);
                }
            }
            crate::downloads_popup::DownloadUiAction::ClearCompleted => {
                self.downloads.clear_completed();
                if !self.persistence.private_window {
                    crate::downloads_store::save(&self.user_data_dir, &self.downloads);
                }
            }
        }
        if let Some(ui) = &self.downloads_ui {
            ui.refresh_store(&self.downloads);
        }
    }

    fn container_for_view(&self, view: usize) -> String {
        for (tab_id, handle) in &self.views {
            if handle.0.as_raw() as usize == view {
                if let Some(tab) = self.session.tab(*tab_id) {
                    return tab.container_id.clone();
                }
            }
        }
        if self
            .glance_view
            .is_some_and(|handle| handle.0.as_raw() as usize == view)
        {
            if !self.glance_container.is_empty() {
                return self.glance_container.clone();
            }
            if let Some(glance) = self.session.glance.as_ref() {
                if !glance.container_id.is_empty() {
                    return glance.container_id.clone();
                }
            }
            return "personal".into();
        }
        self.session
            .active_tab()
            .map(|tab| tab.container_id.clone())
            .unwrap_or_else(|| "personal".into())
    }

    fn glance_profile_matches(&self, container_id: &str) -> bool {
        self.glance_view.is_some()
            && self.glance_container == container_id
            && self.glance_private == self.persistence.private_window
    }

    fn present_glance(&mut self, url: &str, container_id: &str) {
        if let Some(glance) = self.session.glance.as_mut() {
            glance.container_id = container_id.to_string();
        }
        if self.glance_chrome.is_none() {
            self.glance_chrome = GlanceChrome::create(self.hwnd).ok();
        }
        if self.glance_view.is_some() && !self.glance_profile_matches(container_id) {
            if let (Some(backend), Some(view)) = (&self.backend, self.glance_view.take()) {
                backend.destroy_view(view.0);
            }
            self.drop_glance_ctx();
            self.glance_container.clear();
        }
        if self.glance_view.is_none() {
            let _ = self.ensure_glance_view(url);
        } else if let (Some(backend), Some(view)) = (&self.backend, self.glance_view) {
            let _ = backend.load_url(view.0, url);
        }
        self.layout_children();
        self.painter.discard();
    }

    fn open_glance_url(&mut self, url: &str, source_view: usize) {
        if !gork_core_types::tabs::GlancePreview::url_allowed(url) {
            return;
        }
        let container = self.container_for_view(source_view);
        self.session.open_glance(Some(url));
        self.present_glance(url, &container);
    }

    fn split_glance_with_current(&mut self) {
        let (url, container) = self
            .session
            .glance
            .as_ref()
            .map(|g| (g.url.clone(), g.container_id.clone()))
            .unwrap_or_default();
        self.dismiss_glance();
        if url.is_empty() {
            return;
        }
        let orig_active = self.session.active;
        let id = self.session.open_tab_in_container(url, &container);
        if let Some(active) = orig_active {
            if active != id {
                self.session.split_with_tab(active);
                self.session.split_with_tab(id);
            }
        }
        self.toggle_split_view_refresh();
    }

    fn toggle_split_view(&mut self) {
        self.session.toggle_split();
        if let Some(split) = self.session.split.clone() {
            for id in [split.left_tab_id, split.right_tab_id] {
                let url = self
                    .session
                    .tab(id)
                    .map(|t| t.url.clone())
                    .unwrap_or_else(|| "about:blank".into());
                let _ = self.ensure_tab_view(id, &url);
            }
            // Place both WKViews at the split rects first. The left pane is the
            // previously full-width visible tab; shrinking it drops presentation
            // unless the view stays in-window and is reloaded at the final size.
            self.activate_current_tab();
            self.layout_children();
            for id in [split.left_tab_id, split.right_tab_id] {
                if let (Some(backend), Some(view)) = (&self.backend, self.views.get(&id).copied()) {
                    let live = backend.live_view(view.0);
                    self.views.insert(id, ViewHandleWrap(live));
                    backend.present_view(live);
                    backend.reload(live, false);
                }
            }
            self.reveal_split_panes(split.left_tab_id, split.right_tab_id);
            self.log_split_diagnostics();
            return;
        }
        self.activate_current_tab();
    }

    fn focus_split(&mut self, pane: SplitPane) {
        if self.session.focus_split_pane(pane) {
            self.activate_current_tab();
        }
    }

    fn open_glance_preview(&mut self) {
        self.session.open_glance(None);
        let url = self
            .session
            .glance
            .as_ref()
            .map(|g| g.url.clone())
            .unwrap_or_else(|| "https://kagi.com".into());
        let container = self
            .session
            .active_tab()
            .map(|tab| tab.container_id.clone())
            .unwrap_or_else(|| "personal".into());
        self.present_glance(&url, &container);
    }

    fn ensure_glance_view(&mut self, url: &str) -> Result<(), String> {
        if self.glance_view.is_some() {
            return Ok(());
        }
        if self.backend.is_none() {
            return Ok(());
        }
        let ctx = Box::into_raw(Box::new(ViewCallbackCtx {
            hwnd: self.hwnd,
            tab_id: AtomicU64::new(GLANCE_CALLBACK_TAB_ID),
            view: AtomicUsize::new(0),
        }));
        self.glance_ctx = ctx;
        let callbacks = GorkViewCallbacks {
            on_title_changed: Some(on_title_changed),
            on_url_changed: Some(on_url_changed),
            on_loading_changed: Some(on_loading_changed),
            user: ctx as *mut _,
        };
        let container = self
            .session
            .glance
            .as_ref()
            .map(|glance| glance.container_id.clone())
            .or_else(|| {
                self.session
                    .active_tab()
                    .map(|tab| tab.container_id.clone())
            })
            .unwrap_or_else(|| "personal".into());
        let created = {
            let backend = self.backend.as_ref().expect("backend");
            unsafe {
                backend.create_view_ex(
                    self.hwnd.0 as *mut _,
                    url,
                    Some(&callbacks),
                    &container,
                    self.persistence.private_window,
                )
            }
        };
        match created {
            Ok(view) => {
                unsafe {
                    (*self.glance_ctx)
                        .view
                        .store(view.as_raw() as usize, Ordering::SeqCst);
                }
                self.glance_view = Some(ViewHandleWrap(view));
                self.glance_container = container;
                self.glance_private = self.persistence.private_window;
                Ok(())
            }
            Err(err) => {
                self.drop_glance_ctx();
                Err(err.to_string())
            }
        }
    }

    fn drop_glance_ctx(&mut self) {
        if !self.glance_ctx.is_null() {
            unsafe {
                drop(Box::from_raw(self.glance_ctx));
            }
            self.glance_ctx = ptr::null_mut();
        }
    }

    fn destroy_glance_view(&mut self) {
        if let (Some(backend), Some(view)) = (&self.backend, self.glance_view.take()) {
            backend.destroy_view(view.0);
        }
        self.drop_glance_ctx();
        self.glance_container.clear();
        self.glance_private = false;
        if let Some(chrome) = self.glance_chrome.take() {
            chrome.destroy();
        }
    }

    fn dismiss_glance(&mut self) {
        self.session.dismiss_glance();
        self.destroy_glance_view();
        self.layout_children();
        self.painter.discard();
    }

    fn open_ask_gork(&mut self) {
        if self.ask_gork.open {
            self.refresh_ask_gork_ui();
            return;
        }
        self.ask_gork.open_dropdown();
        if self.ask_gork.should_extract_page_context() {
            self.extract_this_page_context();
        }
        self.ask_gork_ui = AskGorkDropdown::open(
            self.hwnd,
            &self.ask_gork,
            self.grok_session_open,
            self.session.chrome,
        );
        self.attach_ask_gork_view();
        self.refresh_ask_gork_ui();
    }

    fn dismiss_ask_gork(&mut self) {
        if !self.ask_gork.open && self.ask_gork_ui.is_none() {
            return;
        }
        self.destroy_grok_view();
        self.close_ask_gork_view();
        if let Some(ui) = self.ask_gork_ui.take() {
            ui.close();
        }
        self.ask_gork.dismiss();
        self.grok_session_open = false;
        self.cancel_ask_stream();
    }

    fn set_ask_gork_mode(&mut self, mode: AskGorkMode) {
        self.sync_ask_gork_question();
        self.ask_gork.set_mode(mode);
        if self.ask_gork.should_extract_page_context() {
            self.extract_this_page_context();
        }
        self.refresh_ask_gork_ui();
    }

    fn sync_ask_gork_question(&mut self) {
        if let Some(ui) = &self.ask_gork_ui {
            self.ask_gork.set_question(ui.question());
        }
    }

    fn extract_this_page_context(&mut self) {
        if self.ask_gork.mode != AskGorkMode::ThisPage {
            return;
        }
        let (title, url) = self
            .session
            .active_tab()
            .map(|tab| (tab.title.clone(), tab.url.clone()))
            .unwrap_or_else(|| ("New Tab".into(), "about:blank".into()));
        let excerpt = match (&self.backend, self.active_view()) {
            (Some(backend), Some(view)) => extract_page_context(backend, view.0),
            _ => String::new(),
        };
        self.ask_gork.attach_page_context(&title, &url, &excerpt);
    }

    fn submit_ask_gork(&mut self, summarize: bool) {
        self.sync_ask_gork_question();
        if self.ask_gork.mode == AskGorkMode::ThisPage {
            self.extract_this_page_context();
        }
        let result = if summarize {
            self.ask_gork.try_summarize_page()
        } else {
            self.ask_gork.try_submit_question()
        };
        match result {
            Ok(prompt) => {
                if !self.settings.ask_gork_endpoint.trim().is_empty() {
                    self.start_ask_gork_stream(&prompt);
                } else {
                    self.dispatch_ask_gork_prompt(&prompt);
                }
            }
            Err(err) => {
                self.ask_gork.status = err.message().to_string();
            }
        }
        self.refresh_ask_gork_ui();
    }

    fn start_ask_gork_stream(&mut self, prompt: &str) {
        self.cancel_ask_stream();
        let Some(tab) = self.session.active else {
            return;
        };
        self.ask_stream_generation = self.ask_stream_generation.saturating_add(1);
        self.ask_stream_tab = Some(tab);
        self.ask_gork.streaming = true;
        self.ask_gork.response.clear();
        self.ask_gork.status = "Streaming…".into();
        let history = self.ask_memory.history(tab).to_vec();
        self.ask_stream = Some(crate::ask_gork_http::AskGorkStream::start(
            self.hwnd,
            self.settings.ask_gork_endpoint.clone(),
            prompt.to_string(),
            history,
            self.ask_stream_generation,
        ));
        self.refresh_ask_gork_ui();
    }

    fn apply_ask_delta(&mut self, generation: u64, delta: String) {
        if generation != self.ask_stream_generation {
            return;
        }
        if self.ask_stream_tab != self.session.active {
            return;
        }
        self.ask_gork.response.push_str(&delta);
        self.ask_gork.status = self.ask_gork.response.clone();
        self.refresh_ask_gork_ui();
    }

    fn finish_ask_stream(&mut self, generation: u64) {
        if generation != self.ask_stream_generation {
            return;
        }
        self.ask_gork.streaming = false;
        if let (Some(tab), Some(prompt)) = (self.ask_stream_tab, self.ask_gork.last_prompt.clone())
        {
            if self.session.active == Some(tab) {
                self.ask_memory
                    .push_turn(tab, &prompt, &self.ask_gork.response);
            }
        }
        self.ask_stream_tab = None;
        self.refresh_ask_gork_ui();
    }

    fn dispatch_ask_gork_prompt(&mut self, prompt: &str) {
        if !self.ask_gork.auth.is_signed_in() {
            return;
        }
        let copied = crate::http::copy_to_clipboard(self.hwnd, prompt);
        match ask_gork_dispatch_after_clipboard(copied) {
            AskGorkDispatchResult::ClipboardFailed => {
                self.ask_gork.status = ASK_GORK_CLIPBOARD_ERROR.to_string();
            }
            AskGorkDispatchResult::HandedOff => {
                let plan = plan_grok_handoff(&self.session, prompt);
                match plan {
                    GrokHandoffPlan::Reuse { tab_id } => {
                        if self.session.active != Some(tab_id) {
                            self.blur_active_view();
                            self.session.activate(tab_id);
                            self.activate_current_tab();
                        }
                    }
                    GrokHandoffPlan::Open { ref url } => {
                        self.blur_active_view();
                        self.session.open_tab(url);
                        self.activate_current_tab();
                    }
                }
                self.ask_gork.last_prompt = Some(prompt.to_string());
                self.ask_gork.status = grok_handoff_status(&plan).to_string();
                self.dismiss_ask_gork();
            }
        }
    }

    fn ensure_passwords_vault(&mut self) -> bool {
        match PasswordVault::open(&self.user_data_dir) {
            Ok(vault) => {
                self.passwords_vault = Some(vault);
                true
            }
            Err(_) => {
                self.passwords_vault = None;
                false
            }
        }
    }

    fn open_passwords(&mut self) {
        if self.passwords.open {
            self.refresh_passwords_ui();
            return;
        }
        let _ = detect_apple_passwords();
        let url = self
            .session
            .active_tab()
            .map(|tab| tab.url.clone())
            .unwrap_or_else(|| "about:blank".into());
        let mut rows = Vec::new();
        self.password_match_indices.clear();
        if self.ensure_passwords_vault() {
            if let Some(vault) = &self.passwords_vault {
                let apple = detect_apple_passwords();
                for hit in vault.matching_for_url(&url) {
                    self.password_match_indices.push(hit.index);
                    let source = match apple {
                        ApplePasswordsStatus::Installed { .. } => {
                            format!("{} · iCloud for Windows", hit.source)
                        }
                        ApplePasswordsStatus::NotInstalled
                        | ApplePasswordsStatus::UnsupportedPlatform => hit.source,
                    };
                    let (totp_code, totp_remaining) = vault
                        .credential_at(hit.index)
                        .and_then(|entry| {
                            let now = SystemTime::now()
                                .duration_since(UNIX_EPOCH)
                                .map(|d| d.as_secs())
                                .unwrap_or(0);
                            gork_core_types::totp_now(entry.totp_material(), now)
                        })
                        .map(|code| (code.code, code.remaining_secs))
                        .unwrap_or_else(|| (String::new(), 0));
                    rows.push(PasswordDropdownRow {
                        username: hit.username,
                        site_label: hit.site_label,
                        source,
                        totp_code,
                        totp_remaining,
                    });
                }
            }
        }
        self.passwords = PasswordDropdownState::open_for_url(&url, rows);
        self.passwords_ui =
            PasswordsDropdown::open(self.hwnd, &self.passwords, self.session.chrome);
        self.refresh_passwords_ui();
    }

    fn refresh_passwords_ui(&mut self) {
        if let Some(ui) = &self.passwords_ui {
            ui.refresh(&self.passwords);
        }
    }

    fn dismiss_passwords(&mut self) {
        if let Some(ui) = self.passwords_ui.take() {
            ui.close();
        }
        self.passwords.dismiss();
        self.password_match_indices.clear();
    }

    fn move_passwords_selection(&mut self, down: bool) {
        if down {
            self.passwords.move_down();
        } else {
            self.passwords.move_up();
        }
        self.refresh_passwords_ui();
    }

    fn autofill_selected_password(&mut self) {
        if !self.passwords.can_autofill() {
            return;
        }
        let selected = self.passwords.selected;
        let Some(&vault_index) = self.password_match_indices.get(selected) else {
            return;
        };
        let creds = self.passwords_vault.as_ref().and_then(|vault| {
            vault.credential_at(vault_index).map(|entry| {
                (
                    entry.username.clone(),
                    entry.password.clone(),
                    entry.url.clone(),
                )
            })
        });
        let Some((username, mut password, credential_url)) = creds else {
            return;
        };
        let active_url = self
            .session
            .active_tab()
            .map(|tab| tab.url.clone())
            .unwrap_or_default();
        let Some(expected_origin) = normalized_https_origin(&active_url) else {
            self.dismiss_passwords();
            return;
        };
        if !origins_match(&active_url, &credential_url) {
            self.dismiss_passwords();
            return;
        }
        if let (Some(backend), Some(view)) = (&self.backend, self.active_view()) {
            let _ = autofill_credentials(backend, view.0, &username, &password, &expected_origin);
        }
        zeroize_string(&mut password);
        self.dismiss_passwords();
    }

    fn select_password_row(&mut self, index: usize) {
        if index < self.passwords.rows.len() {
            self.passwords.selected = index;
            self.autofill_selected_password();
        }
    }

    fn open_grok_sign_in(&mut self) {
        self.ensure_grok_session_view(GROK_SIGN_IN_URL);
        self.grok_session_open = true;
        self.ask_gork.status =
            "Sign in at grok.com, then click I've signed in. Passwords are never stored.".into();
        self.refresh_ask_gork_ui();
        self.layout_grok_view();
    }

    fn confirm_grok_sign_in(&mut self) {
        self.ask_gork.mark_signed_in();
        save_auth(&self.user_data_dir, GrokAuthState::SignedIn);
        self.refresh_ask_gork_ui();
    }

    fn refresh_ask_gork_ui(&mut self) {
        if let Some(ui) = &self.ask_gork_ui {
            ui.refresh(&self.ask_gork, self.grok_session_open);
        }
        self.reload_ask_gork_view();
        self.layout_grok_view();
    }

    fn ensure_grok_session_view(&mut self, url: &str) {
        if self.grok_view.is_some() {
            if let (Some(backend), Some(view)) = (&self.backend, self.grok_view) {
                let _ = backend.load_url(view.0, url);
            }
            return;
        }
        if self.backend.is_none() {
            return;
        }
        let parent = self
            .ask_gork_ui
            .as_ref()
            .map(|ui| ui.hwnd())
            .unwrap_or(self.hwnd);
        let ctx = Box::into_raw(Box::new(ViewCallbackCtx {
            hwnd: self.hwnd,
            tab_id: AtomicU64::new(ASK_GORK_CALLBACK_TAB_ID),
            view: AtomicUsize::new(0),
        }));
        self.grok_ctx = ctx;
        let callbacks = GorkViewCallbacks {
            on_title_changed: Some(on_title_changed),
            on_url_changed: Some(on_url_changed),
            on_loading_changed: Some(on_loading_changed),
            user: ctx as *mut _,
        };
        let created = {
            let backend = self.backend.as_ref().expect("backend");
            unsafe { backend.create_view(parent.0 as *mut _, url, Some(&callbacks)) }
        };
        match created {
            Ok(view) => {
                unsafe {
                    (*self.grok_ctx)
                        .view
                        .store(view.as_raw() as usize, Ordering::SeqCst);
                }
                self.grok_view = Some(ViewHandleWrap(view));
            }
            Err(_) => self.drop_grok_ctx(),
        }
    }

    fn layout_grok_view(&mut self) {
        let Some(view) = self.grok_view else {
            return;
        };
        let Some(ui) = &self.ask_gork_ui else {
            return;
        };
        let Some((x, y, w, h)) = ui.session_rect_px() else {
            return;
        };
        if let Some(backend) = &self.backend {
            backend.resize_view(
                view.0,
                gork_backend_sys::GorkViewRect {
                    x,
                    y,
                    width: w,
                    height: h,
                },
            );
            Self::show_view_hwnd(view);
        }
    }

    fn drop_grok_ctx(&mut self) {
        if !self.grok_ctx.is_null() {
            unsafe {
                drop(Box::from_raw(self.grok_ctx));
            }
            self.grok_ctx = ptr::null_mut();
        }
    }

    fn destroy_grok_view(&mut self) {
        if let (Some(backend), Some(view)) = (&self.backend, self.grok_view.take()) {
            backend.destroy_view(view.0);
        }
        self.drop_grok_ctx();
        self.grok_session_open = false;
    }

    fn expand_glance_to_tab(&mut self) {
        let Some(glance) = self.session.glance.clone() else {
            return;
        };
        let view = self.glance_view.take();
        let ctx = self.glance_ctx;
        self.glance_ctx = ptr::null_mut();
        if let Some(chrome) = self.glance_chrome.take() {
            chrome.destroy();
        }
        let Some(tab_id) = self.session.promote_glance_to_tab() else {
            self.session.glance = Some(glance);
            self.glance_view = view;
            self.glance_ctx = ctx;
            return;
        };
        if let Some(tab) = self.session.tab_mut(tab_id) {
            tab.url = glance.url;
            tab.title = glance.title;
        }
        if let Some(view) = view {
            self.views.insert(tab_id, view);
        }
        if !ctx.is_null() {
            unsafe {
                (*ctx).tab_id.store(tab_id.0, Ordering::SeqCst);
            }
            self.callback_ctxs.insert(tab_id, ctx);
        }
        if view.is_none() {
            let url = self
                .session
                .tab(tab_id)
                .map(|t| t.url.clone())
                .unwrap_or_else(|| "about:blank".into());
            let _ = self.ensure_tab_view(tab_id, &url);
        }
        self.activate_current_tab();
    }

    fn create_folder_from_active(&mut self) {
        self.session.create_folder_from_active();
        self.layout_children();
        self.persist_session();
        self.painter.discard();
    }

    fn handle_command(&mut self, id: i32) {
        match id {
            control_id::BACK_BUTTON => self.go_back(),
            control_id::FORWARD_BUTTON => self.go_forward(),
            control_id::RELOAD_BUTTON => self.reload_or_stop(),
            control_id::SIDEBAR_TOGGLE => {
                self.session.toggle_sidebar_rail();
                self.layout_children();
            }
            control_id::NEW_TAB_BUTTON => {
                self.blur_active_view();
                self.session.open_tab("about:blank");
                self.activate_current_tab();
            }
            control_id::PIN_ESSENTIAL => {
                self.session.pin_active_to_essentials();
                self.layout_children();
            }
            control_id::TAB_LAYOUT_TOGGLE => {
                self.session.toggle_tab_layout();
                self.layout_children();
            }
            control_id::FEEDBACK_BUTTON => self.open_feedback(),
            control_id::SETTINGS_BUTTON => self.open_settings(),
            control_id::ASK_GORK_BUTTON => self.open_ask_gork(),
            control_id::PASSWORDS_BUTTON => self.open_passwords(),
            _ => {}
        }
    }

    fn text_input_focused(&self) -> bool {
        if self.omnibar_is_being_edited() || self.omnibar_modal.is_some() || self.find_bar.is_some()
        {
            return true;
        }
        if self.settings_ui.is_some() || self.feedback.is_some() {
            return true;
        }
        false
    }

    fn persist_compact_settings(&mut self) {
        self.settings.compact_mode = self.session.compact.enabled;
        self.settings.compact_hide_sidebar = self.session.compact.hide_sidebar;
        self.settings.compact_hide_top_toolbar = self.session.compact.hide_top_toolbar;
        self.settings.compact_edge_zone_dip = self.session.compact.edge_zone_dip;
        if self.session.compact.enabled {
            self.settings.sidebar_mode = self.session.compact.previous_sidebar.into();
        } else {
            self.settings.sidebar_mode = self.session.chrome.sidebar.into();
        }
        let _ = self
            .settings
            .save_to_path(&BrowserSettings::settings_path(&self.user_data_dir));
    }

    fn toggle_compact_mode(&mut self) {
        self.session.toggle_compact_mode();
        self.persist_compact_settings();
        self.layout_children();
        self.sync_compact_overlay();
    }

    fn show_toast(&mut self, text: &str) {
        if let Some(mut toast) = self.toast.take() {
            toast.close();
        }
        self.toast = crate::toast::ToastOverlay::show(self.hwnd, text);
    }

    fn install_find_callback(&mut self) {
        if self.find_cb_ctx.is_null() {
            self.find_cb_ctx = Box::into_raw(Box::new(FindCountCtx { hwnd: self.hwnd }));
        }
        if let Some(backend) = &self.backend {
            unsafe {
                backend.set_find_count_callback(Some(on_find_count), self.find_cb_ctx as *mut _);
            }
        }
    }

    fn toggle_bookmark_active(&mut self) {
        let Some(tab) = self.session.active_tab() else {
            return;
        };
        let url = tab.url.clone();
        let title = tab.title.clone();
        let added = self.bookmarks.toggle(&url, &title);
        if self.persistence.may_write_bookmarks() {
            let _ = save_bookmarks(&self.user_data_dir, &self.bookmarks);
        }
        self.show_toast(if added {
            "Bookmarked"
        } else {
            "Bookmark removed"
        });
        self.repaint_tab_strips();
    }

    fn refresh_autocomplete(&mut self) {
        if self.args.qa_mode {
            self.autocomplete.dismiss();
            if let Some(ui) = &self.autocomplete_ui {
                ui.hide();
            }
            return;
        }
        let query = read_hwnd_text(self.omnibar);
        self.autocomplete
            .refresh(&query, &self.session, &self.history, &self.bookmarks);
        self.sync_autocomplete_popup();
    }

    fn sync_autocomplete_popup(&self) {
        let (_, metrics, _) = self.metrics();
        let omni = self.session.chrome.omnibar_rect(metrics);
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(1);
        if let Some(ui) = &self.autocomplete_ui {
            if self.autocomplete.open && self.omnibar_is_being_edited() {
                ui.set_items(self.autocomplete.items.clone(), self.autocomplete.selected);
                ui.show_below(
                    self.hwnd,
                    scale(omni.x, dpi),
                    scale(omni.bottom() + 4, dpi),
                    scale(omni.width, dpi),
                    self.autocomplete.items.len(),
                );
            } else {
                ui.hide();
            }
        }
    }

    fn activate_autocomplete(&mut self) -> bool {
        let Some(item) = self.autocomplete.selected_item().cloned() else {
            return false;
        };
        self.autocomplete.dismiss();
        if let Some(ui) = &self.autocomplete_ui {
            ui.hide();
        }
        match item.kind {
            gork_core_types::AutocompleteKind::OpenTab => {
                if let Some(index) = item.workspace_index {
                    if index != self.session.active_workspace {
                        self.blur_active_view();
                        self.session.switch_workspace(index);
                    }
                }
                if let Some(id) = item.tab_id {
                    self.session.activate(id);
                    self.activate_current_tab();
                }
            }
            _ => self.navigate_to(&item.url),
        }
        true
    }

    fn show_workspace_menu(&mut self) {
        unsafe {
            let menu =
                windows::Win32::UI::WindowsAndMessaging::CreatePopupMenu().unwrap_or_default();
            if menu.0.is_null() {
                return;
            }
            let append = |id: u32, label: windows::core::PCWSTR| {
                let _ = windows::Win32::UI::WindowsAndMessaging::AppendMenuW(
                    menu,
                    windows::Win32::UI::WindowsAndMessaging::MF_STRING,
                    id as usize,
                    label,
                );
            };
            append(5201, w!("New Workspace"));
            append(5202, w!("Rename Workspace"));
            append(5203, w!("Change Icon"));
            append(5204, w!("Move Left"));
            append(5205, w!("Move Right"));
            append(5206, w!("Delete Workspace"));
            let mut pt = windows::Win32::Foundation::POINT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt);
            let cmd = windows::Win32::UI::WindowsAndMessaging::TrackPopupMenuEx(
                menu,
                (windows::Win32::UI::WindowsAndMessaging::TPM_RETURNCMD
                    | windows::Win32::UI::WindowsAndMessaging::TPM_RIGHTBUTTON)
                    .0,
                pt.x,
                pt.y,
                self.hwnd,
                None,
            );
            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyMenu(menu);
            match cmd.0 as u32 {
                5201 => {
                    let name = format!("Workspace {}", self.session.workspaces.len() + 1);
                    self.session.add_workspace(name);
                    self.activate_current_tab();
                }
                5202 => {
                    if let Some(existing) = self.workspace_rename.take() {
                        existing.close();
                    }
                    let current = self.session.workspace_name().to_string();
                    self.workspace_rename = WorkspaceRename::open(self.hwnd, &current);
                }
                5203 => self.cycle_workspace_icon(),
                5204 => {
                    let index = self.session.active_workspace;
                    if index > 0 {
                        self.session.reorder_workspace(index, index - 1);
                    }
                }
                5205 => {
                    let index = self.session.active_workspace;
                    self.session.reorder_workspace(index, index + 1);
                }
                5206 => {
                    let index = self.session.active_workspace;
                    let doomed: Vec<TabId> = self.session.tabs.iter().map(|tab| tab.id).collect();
                    if self.session.delete_workspace(index) {
                        self.ask_memory.clear_tabs(doomed);
                        self.destroy_all_views();
                        self.activate_current_tab();
                    }
                }
                _ => {}
            }
        }
        self.mark_session_dirty();
        self.layout_children();
    }

    fn cycle_workspace_icon(&mut self) {
        let current = self.session.workspace_icon().to_string();
        let pos = WORKSPACE_ICONS
            .iter()
            .position(|icon| *icon == current)
            .unwrap_or(0);
        let next = WORKSPACE_ICONS[(pos + 1) % WORKSPACE_ICONS.len()];
        let index = self.session.active_workspace;
        self.session.set_workspace_icon(index, next);
        self.show_toast(next);
    }

    fn switch_workspace_from_footer(&mut self, x: i32, dpi: u32, metrics: WindowMetrics) {
        let footer = self.session.chrome.footer_rect(metrics);
        let count = self.session.workspaces.len().max(1);
        let dots_cx = footer.x + footer.width / 2;
        let total_w = (count as i32 - 1) * 12;
        let start = dots_cx - total_w / 2;
        let xd = px_to_dip(x, dpi);
        let mut best = self.session.active_workspace;
        let mut best_d = i32::MAX;
        for i in 0..count {
            let cx = start + i as i32 * 12;
            let d = (xd - cx).abs();
            if d < best_d {
                best_d = d;
                best = i;
            }
        }
        if best != self.session.active_workspace {
            self.blur_active_view();
            self.session.switch_workspace(best);
            self.activate_current_tab();
        } else {
            self.show_workspace_menu();
        }
    }

    fn copy_current_url(&mut self) {
        let url = self
            .session
            .active_tab()
            .map(|t| t.url.clone())
            .unwrap_or_default();
        if url.is_empty() {
            return;
        }
        let _ = crate::http::copy_to_clipboard(self.hwnd, &url);
        self.show_toast("Copied URL");
    }

    fn active_zoom_view(&self) -> Option<gork_backend::ViewHandle> {
        let id = self.session.active?;
        self.views.get(&id).map(|v| v.0)
    }

    fn reapply_tab_zoom(&self, id: TabId) {
        let zoom = self.session.tab(id).map(|tab| tab.zoom).unwrap_or(1.0);
        if let (Some(backend), Some(view)) = (&self.backend, self.views.get(&id).copied()) {
            let _ = backend.set_page_zoom(view.0, zoom);
        }
    }

    fn apply_zoom(&mut self, zoom: f64) {
        let Some(id) = self.session.active else {
            return;
        };
        let zoom = self.session.set_tab_zoom(id, zoom);
        if let (Some(backend), Some(view)) = (&self.backend, self.active_zoom_view()) {
            let _ = backend.set_page_zoom(view, zoom);
        }
        self.show_toast(&format!("{}%", (zoom * 100.0).round() as i32));
    }

    fn nudge_zoom(&mut self, delta: f64) {
        let Some(id) = self.session.active else {
            return;
        };
        let zoom = self.session.nudge_tab_zoom(id, delta);
        self.apply_zoom(zoom);
    }

    fn open_find_bar(&mut self) {
        if self.find_bar.is_some() {
            return;
        }
        self.session
            .compact
            .handle(gork_core_types::CompactEvent::HoldPopup("find".into()));
        self.session.sync_compact_chrome();
        self.find_bar = crate::find_bar::FindBar::open(self.hwnd);
        self.sync_compact_overlay();
    }

    fn close_find_bar(&mut self) {
        if let Some(find) = self.find_bar.take() {
            find.close();
        }
        if let (Some(backend), Some(view)) = (&self.backend, self.active_zoom_view()) {
            self.find_generation = self.find_generation.wrapping_add(1).max(1);
            self.find_tab = None;
            backend.hide_find_ui(view);
        }
        self.session
            .compact
            .handle(gork_core_types::CompactEvent::ReleasePopup("find".into()));
        self.session.sync_compact_chrome();
        self.sync_compact_overlay();
    }

    fn apply_find_count(&mut self, total: u32, forward: bool) {
        if total > 0 {
            if self.find_active == 0 {
                self.find_active = 1;
            } else if forward {
                self.find_active = (self.find_active % total) + 1;
            } else if self.find_active <= 1 {
                self.find_active = total;
            } else {
                self.find_active -= 1;
            }
        } else {
            self.find_active = 0;
        }
        if let Some(find) = self.find_bar.as_ref() {
            find.set_count(self.find_active.min(total.max(1)), total);
        }
    }

    fn run_find(&mut self, forward: bool) {
        let Some(find) = self.find_bar.as_ref() else {
            return;
        };
        let query = find.query();
        if query.is_empty() {
            find.set_count(0, 0);
            self.find_active = 0;
            if let (Some(backend), Some(view)) = (&self.backend, self.active_zoom_view()) {
                self.find_generation = self.find_generation.wrapping_add(1).max(1);
                self.find_tab = None;
                backend.hide_find_ui(view);
            }
            return;
        }
        if let (Some(backend), Some(view)) = (&self.backend, self.active_zoom_view()) {
            self.find_generation = self.find_generation.wrapping_add(1).max(1);
            self.find_tab = self.session.active;
            let _ = backend.find_in_page(view, &query, forward, false);
            let total = backend.find_match_count(view);
            self.apply_find_count(total, forward);
        }
    }

    fn show_context_menu(&mut self, tab: Option<gork_core_types::TabId>) {
        self.session
            .compact
            .handle(gork_core_types::CompactEvent::HoldPopup(
                "context_menu".into(),
            ));
        self.session.sync_compact_chrome();
        self.sync_compact_overlay();
        unsafe {
            let menu =
                windows::Win32::UI::WindowsAndMessaging::CreatePopupMenu().unwrap_or_default();
            if menu.0.is_null() {
                return;
            }
            let append = |id: u32, label: windows::core::PCWSTR| {
                let wide = label;
                let _ = windows::Win32::UI::WindowsAndMessaging::AppendMenuW(
                    menu,
                    windows::Win32::UI::WindowsAndMessaging::MF_STRING,
                    id as usize,
                    wide,
                );
            };
            if let Some(id) = tab {
                append(5101, w!("New Tab"));
                append(5102, w!("Duplicate Tab"));
                let pinned = self.session.tab(id).map(|t| t.pinned).unwrap_or(false);
                append(
                    5103,
                    if pinned {
                        w!("Unpin Tab")
                    } else {
                        w!("Pin Tab")
                    },
                );
                append(5104, w!("Move to Split View"));
                append(5118, w!("Split with Tab"));
                append(5119, w!("Swap Panes"));
                append(5105, w!("Copy URL"));
                append(5106, w!("Close Tab"));
                if pinned {
                    append(5111, w!("Reset Pinned Tab"));
                    append(5115, w!("Close Pinned Tab"));
                }
                append(5112, w!("Unload Tab"));
                append(5113, w!("Unload Other Tabs"));
                append(5116, w!("New Folder"));
                append(5117, w!("Move to Folder"));
                let bookmarked = self
                    .session
                    .tab(id)
                    .map(|tab| self.bookmarks.is_bookmarked(&tab.url))
                    .unwrap_or(false);
                append(
                    5110,
                    if bookmarked {
                        w!("Remove Bookmark")
                    } else {
                        w!("Bookmark Tab")
                    },
                );
                append(5114, w!("Add to Essentials"));
                append(5120, w!("Reopen in Personal"));
                append(5121, w!("Reopen in Work"));
                append(5122, w!("Reopen in Shopping"));
                append(5123, w!("Ask Gork about selection"));
                append(5107, w!("Toggle Compact Mode"));
            } else {
                append(5101, w!("New Tab"));
                append(5108, w!("Copy Current URL"));
                append(5107, w!("Toggle Compact Mode"));
                append(5109, w!("Settings"));
            }
            let mut pt = windows::Win32::Foundation::POINT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt);
            let cmd = windows::Win32::UI::WindowsAndMessaging::TrackPopupMenuEx(
                menu,
                (windows::Win32::UI::WindowsAndMessaging::TPM_RETURNCMD
                    | windows::Win32::UI::WindowsAndMessaging::TPM_RIGHTBUTTON)
                    .0,
                pt.x,
                pt.y,
                self.hwnd,
                None,
            );
            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyMenu(menu);
            match cmd.0 as u32 {
                5101 => {
                    self.session.open_tab("about:blank");
                    self.activate_current_tab();
                }
                5102 => {
                    if let Some(id) = tab.or(self.session.active) {
                        if let Some(created) = self.session.duplicate_tab(id) {
                            self.activate_current_tab();
                            self.reapply_tab_zoom(created);
                        }
                    }
                }
                5103 => {
                    if let Some(id) = tab {
                        self.session.toggle_tab_pin(id);
                    }
                }
                5104 => {
                    if let Some(id) = tab {
                        self.session.activate(id);
                    }
                    self.toggle_split_view();
                }
                5118 => {
                    if let Some(id) = tab {
                        self.session.split_with_tab(id);
                        self.toggle_split_view_refresh();
                    }
                }
                5119 => {
                    self.session.swap_split_panes();
                    self.activate_current_tab();
                }
                5105 => {
                    if let Some(id) = tab {
                        if let Some(url) = self.session.tab(id).map(|t| t.url.clone()) {
                            let _ = crate::http::copy_to_clipboard(self.hwnd, &url);
                            self.show_toast("Copied URL");
                        }
                    }
                }
                5106 => {
                    if let Some(id) = tab {
                        self.close_tab_ui(id, false);
                    }
                }
                5110 => self.toggle_bookmark_active(),
                5111 => {
                    if let Some(id) = tab {
                        if let Some(url) = self.session.reset_pinned_tab(id) {
                            self.session.activate(id);
                            self.navigate_to(&url);
                        }
                    }
                }
                5112 => {
                    if let Some(id) = tab {
                        self.unload_tab_ui(id);
                    }
                }
                5113 => {
                    if let Some(id) = self.session.active {
                        self.session.unload_other_tabs(id);
                        let others: Vec<TabId> = self
                            .session
                            .tabs
                            .iter()
                            .filter(|tab| tab.id != id)
                            .map(|tab| tab.id)
                            .collect();
                        for other in others {
                            self.unload_tab_ui(other);
                        }
                        self.mark_session_dirty();
                    }
                }
                5114 => {
                    if let Some(id) = tab {
                        self.session.add_tab_to_essentials(id);
                        self.layout_children();
                        self.mark_session_dirty();
                    }
                }
                5120 => self.reopen_in_container(tab, "personal"),
                5121 => self.reopen_in_container(tab, "work"),
                5122 => self.reopen_in_container(tab, "shopping"),
                5123 => self.ask_gork_about_selection(),
                5115 => {
                    if let Some(id) = tab {
                        self.close_tab_ui(id, true);
                    }
                }
                5116 => self.create_folder_from_active(),
                5117 => {
                    if let Some(id) = tab {
                        if let Some(folder) = self.session.folders.first().map(|f| f.id) {
                            self.session.add_tab_to_folder(folder, id);
                            self.mark_session_dirty();
                        } else {
                            self.create_folder_from_active();
                        }
                    }
                }
                5107 => self.toggle_compact_mode(),
                5108 => self.copy_current_url(),
                5109 => self.open_settings(),
                _ => {}
            }
        }
        self.session
            .compact
            .handle(gork_core_types::CompactEvent::ReleasePopup(
                "context_menu".into(),
            ));
        self.session.sync_compact_chrome();
        self.layout_children();
    }

    fn handle_shortcut(&mut self, vk: VIRTUAL_KEY) -> bool {
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
        let alt = unsafe { GetKeyState(VK_MENU.0 as i32) } < 0;
        if alt && !ctrl {
            match vk {
                VK_LEFT => {
                    self.go_back();
                    return true;
                }
                VK_G => {
                    self.ask_gork_about_selection();
                    return true;
                }
                VK_RIGHT => {
                    self.go_forward();
                    return true;
                }
                VK_D => {
                    self.open_floating_omnibar();
                    return true;
                }
                _ => {}
            }
        }
        if vk == VK_ESCAPE {
            if self.find_bar.is_some() {
                self.close_find_bar();
                return true;
            }
            let escaped = self
                .session
                .compact
                .handle(gork_core_types::CompactEvent::Escape);
            if escaped.closed_popup.is_some() || escaped.dismissed_keyboard_pin {
                self.session.sync_compact_chrome();
                self.sync_compact_overlay();
                return true;
            }
            if self.passwords.open {
                self.dismiss_passwords();
                return true;
            }
            if self.ask_gork.open {
                self.dismiss_ask_gork();
                return true;
            }
            if self.command_palette.is_some() {
                if let Some(modal) = self.command_palette.take() {
                    modal.close();
                }
                return true;
            }
            if self.downloads_ui.is_some() {
                if let Some(ui) = self.downloads_ui.take() {
                    ui.close();
                }
                return true;
            }
            if self.pip.is_some() {
                self.close_pip();
                return true;
            }
            if self.session.glance.is_some() {
                self.dismiss_glance();
                return true;
            }
            if self.settings_ui.is_some() {
                self.close_settings_view();
                return true;
            }
            return false;
        }
        if !ctrl {
            return false;
        }
        if alt {
            match vk {
                VK_C => {
                    self.toggle_compact_mode();
                    return true;
                }
                VK_B => {
                    self.session.toggle_compact_pin();
                    self.sync_compact_overlay();
                    return true;
                }
                VK_S => {
                    self.toggle_split_view();
                    return true;
                }
                VK_V => {
                    self.session.split_vertical();
                    self.toggle_split_view_refresh();
                    return true;
                }
                VK_H => {
                    self.session.split_horizontal();
                    self.toggle_split_view_refresh();
                    return true;
                }
                VK_G => {
                    self.session.split_grid();
                    self.toggle_split_view_refresh();
                    return true;
                }
                VK_U => {
                    self.session.unsplit();
                    self.activate_current_tab();
                    return true;
                }
                VK_LEFT => {
                    self.focus_split(SplitPane::Left);
                    return true;
                }
                VK_RIGHT => {
                    self.focus_split(SplitPane::Right);
                    return true;
                }
                VK_F => {
                    self.create_folder_from_active();
                    return true;
                }
                VK_Q => {
                    self.blur_active_view();
                    self.session.cycle_workspace(-1);
                    self.activate_current_tab();
                    return true;
                }
                VK_E => {
                    self.blur_active_view();
                    self.session.cycle_workspace(1);
                    self.activate_current_tab();
                    return true;
                }
                VK_D => {
                    self.open_floating_omnibar();
                    return true;
                }
                _ => {}
            }
        }
        match vk {
            VK_L => {
                self.open_floating_omnibar();
                true
            }
            VK_K => {
                self.open_command_palette();
                true
            }
            VK_J => {
                self.open_downloads_popup();
                true
            }
            VK_T if !shift => {
                self.blur_active_view();
                self.session.open_tab("about:blank");
                self.activate_current_tab();
                true
            }
            VK_W => {
                if let Some(id) = self.session.active {
                    self.close_tab_ui(id, false);
                }
                true
            }
            VK_D if !alt => {
                self.toggle_bookmark_active();
                true
            }
            VK_TAB => {
                self.blur_active_view();
                self.session.cycle(if shift { -1 } else { 1 });
                self.activate_current_tab();
                true
            }
            VK_P if shift => {
                self.open_passwords();
                true
            }
            VK_B if !shift && !self.text_input_focused() => {
                self.toggle_compact_mode();
                true
            }
            VK_S if !shift && !alt && !self.text_input_focused() => {
                self.toggle_compact_mode();
                true
            }
            VK_C if shift => {
                self.copy_current_url();
                true
            }
            VK_F if !shift && !alt => {
                self.open_find_bar();
                true
            }
            _ if ctrl && matches!(vk.0, 0xBB | 0x6B) => {
                self.nudge_zoom(gork_core_types::ZOOM_STEP);
                true
            }
            _ if ctrl && matches!(vk.0, 0xBD | 0x6D) => {
                self.nudge_zoom(-gork_core_types::ZOOM_STEP);
                true
            }
            _ if ctrl && vk.0 == 0x30 => {
                self.apply_zoom(1.0);
                true
            }
            VK_V if shift => {
                self.session.toggle_tab_layout();
                self.layout_children();
                true
            }
            VK_S if shift => {
                self.toggle_split_view();
                true
            }
            VK_F if shift => {
                self.open_feedback();
                true
            }
            VK_A if shift => {
                self.open_ask_gork();
                true
            }
            VK_N if shift => {
                self.open_private_window();
                true
            }
            VK_G if shift => {
                self.open_glance_preview();
                true
            }
            VK_E if shift => {
                self.expand_glance_to_tab();
                true
            }
            VK_ESCAPE => {
                if self.passwords.open {
                    self.dismiss_passwords();
                    true
                } else if self.ask_gork.open {
                    self.dismiss_ask_gork();
                    true
                } else if self.session.glance.is_some() {
                    self.dismiss_glance();
                    true
                } else if self.settings_ui.is_some() {
                    self.close_settings_view();
                    true
                } else {
                    false
                }
            }
            VK_R if shift => {
                self.hard_reload();
                true
            }
            VK_R => {
                if let (Some(backend), Some(view)) = (&self.backend, self.active_view()) {
                    backend.reload(view.0, false);
                }
                true
            }
            _ => false,
        }
    }

    fn compact_hit_session(&self) -> BrowserSession {
        let mut session = self.session.clone();
        if session.compact.enabled {
            session.chrome.sidebar = match session.compact.previous_sidebar {
                SidebarMode::Hidden => SidebarMode::Expanded,
                other => other,
            };
            session.chrome.compact_overlay = true;
        }
        session
    }

    fn compact_overlay_metrics(&self) -> (u32, WindowMetrics) {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) }.max(1);
        let mut client = RECT::default();
        if let Some(ui) = self.compact_ui.as_ref() {
            unsafe {
                let _ = GetClientRect(ui.sidebar, &mut client);
            }
        }
        let metrics = WindowMetrics {
            width_dip: ((client.right as i64 * 96) / dpi as i64) as i32,
            height_dip: ((client.bottom as i64 * 96) / dpi as i64) as i32,
        };
        (dpi, metrics)
    }

    fn handle_compact_caption(&mut self, hit: u32) {
        unsafe {
            match hit {
                x if x == HTCLOSE => {
                    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                        self.hwnd,
                        WM_CLOSE,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
                x if x == HTMINBUTTON => {
                    let _ = ShowWindow(self.hwnd, SW_MINIMIZE);
                }
                x if x == HTMAXBUTTON => {
                    if IsZoomed(self.hwnd).as_bool() {
                        let _ = ShowWindow(self.hwnd, SW_RESTORE);
                    } else {
                        let _ = ShowWindow(self.hwnd, SW_MAXIMIZE);
                    }
                }
                _ => {}
            }
        }
    }

    fn handle_compact_nchittest(&self, lparam: LPARAM) -> LRESULT {
        let x = (lparam.0 & 0xFFFF) as i16 as i32;
        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
        let (dpi, metrics) = self.compact_overlay_metrics();
        let session = self.compact_hit_session();
        let xd = ((x as i64 * 96) / dpi as i64) as i32;
        let yd = ((y as i64 * 96) / dpi as i64) as i32;
        let buttons = session.chrome.caption_button_rects(metrics);
        if gork_core_types::layout::rect_contains(buttons[0], xd, yd) {
            return LRESULT(HTCLOSE as isize);
        }
        if gork_core_types::layout::rect_contains(buttons[1], xd, yd) {
            return LRESULT(HTMINBUTTON as isize);
        }
        if gork_core_types::layout::rect_contains(buttons[2], xd, yd) {
            return LRESULT(HTMAXBUTTON as isize);
        }
        LRESULT(HTCLIENT as isize)
    }

    fn handle_compact_input(&mut self, msg: u32, lparam: LPARAM) {
        let x = (lparam.0 & 0xFFFF) as i16 as i32;
        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
        let (dpi, metrics) = self.compact_overlay_metrics();
        match msg {
            WM_LBUTTONDOWN => {
                let hit = self.handle_compact_nchittest(lparam).0 as u32;
                if hit == HTCLOSE || hit == HTMINBUTTON || hit == HTMAXBUTTON {
                    self.handle_compact_caption(hit);
                } else {
                    self.handle_sidebar_click_in(x, y, dpi, metrics, true);
                }
            }
            WM_RBUTTONUP => {
                let session = self.compact_hit_session();
                let hit = crate::sidebar::hit_test_sidebar_px(
                    &session,
                    x,
                    y,
                    dpi,
                    metrics,
                    self.tab_scroll,
                );
                let tab = match hit {
                    Some(
                        crate::sidebar::SidebarClick::Tab(id)
                        | crate::sidebar::SidebarClick::TabClose(id),
                    ) => Some(id),
                    _ => None,
                };
                self.show_context_menu(tab);
            }
            WM_MOUSEMOVE => {
                let session = self.compact_hit_session();
                let hover = hover_target_px(&session, x, y, dpi, metrics, self.tab_scroll);
                if hover != self.hover {
                    self.hover = hover;
                }
                self.tick_compact();
            }
            WM_MOUSELEAVE => {
                self.hover = HoverTarget::None;
                self.tick_compact();
            }
            _ => {}
        }
        self.sync_compact_overlay();
    }

    fn handle_sidebar_click(&mut self, x: i32, y: i32, dpi: u32) {
        let (_, metrics, _) = self.metrics();
        self.handle_sidebar_click_in(x, y, dpi, metrics, false);
    }

    fn handle_sidebar_click_in(
        &mut self,
        x: i32,
        y: i32,
        dpi: u32,
        metrics: WindowMetrics,
        overlay: bool,
    ) {
        if self.session.chrome.tab_layout != TabLayout::Vertical {
            return;
        }
        let session = if overlay {
            self.compact_hit_session()
        } else {
            self.session.clone()
        };
        if let Some(action) = crate::sidebar::hit_test_media_player(&session, x, y, dpi, metrics) {
            match action {
                crate::sidebar::MediaPlayerClick::PlayPause => self.media_play_pause(),
                crate::sidebar::MediaPlayerClick::Mute => self.media_toggle_mute(),
                crate::sidebar::MediaPlayerClick::Jump => self.media_jump_to_tab(),
                crate::sidebar::MediaPlayerClick::Pip => self.open_pip(),
            }
            return;
        }
        match hit_test_sidebar_px(&session, x, y, dpi, metrics, self.tab_scroll) {
            Some(SidebarClick::Essential(i)) => {
                self.blur_active_view();
                if self.session.essentials.get(i).is_some() {
                    if self.session.activate_essential(i).is_some() {
                        self.activate_current_tab();
                    }
                } else if let Some((url, title)) = DEFAULT_ESSENTIALS.get(i) {
                    self.session.open_tab(*url);
                    if let Some(tab) = self.session.active_tab_mut() {
                        tab.title = (*title).to_string();
                    }
                    self.activate_current_tab();
                }
            }
            Some(SidebarClick::Folder(id)) => {
                self.session.toggle_folder_collapsed(id);
                self.layout_children();
                self.persist_session();
                self.painter.discard();
            }
            Some(SidebarClick::LiveFolder(id)) => {
                self.session.live_folders.toggle_collapsed(id);
                self.live_folders.toggle_collapsed(id);
                self.refresh_live_folder(id);
                self.layout_children();
                self.painter.discard();
            }
            Some(SidebarClick::LiveItem {
                folder_id,
                item_index,
            }) => {
                if let Some(url) = self
                    .live_folders
                    .folders
                    .iter()
                    .find(|folder| folder.id == folder_id)
                    .and_then(|folder| folder.items.get(item_index))
                    .map(|item| item.url.clone())
                {
                    self.navigate_to(&url);
                }
            }
            Some(SidebarClick::Tab(tab_id)) => {
                self.blur_active_view();
                self.session.activate(tab_id);
                self.activate_current_tab();
            }
            Some(SidebarClick::TabClose(tab_id)) => {
                self.close_tab_ui(tab_id, false);
            }
            Some(SidebarClick::WorkspaceCycle) => {
                self.switch_workspace_from_footer(x, dpi, metrics);
            }
            Some(SidebarClick::WorkspaceMenu) => self.show_workspace_menu(),
            Some(SidebarClick::AskGork) => self.open_ask_gork(),
            Some(SidebarClick::Back) => self.go_back(),
            Some(SidebarClick::Forward) => self.go_forward(),
            Some(SidebarClick::Reload) => self.reload_or_stop(),
            Some(SidebarClick::SidebarToggle) => {
                self.toggle_compact_mode();
            }
            Some(SidebarClick::Split) => self.toggle_split_view(),
            Some(SidebarClick::Menu) => self.open_settings(),
            Some(SidebarClick::NewTab) => {
                self.blur_active_view();
                self.session.open_tab("about:blank");
                self.activate_current_tab();
            }
            Some(SidebarClick::Settings) => self.open_settings(),
            Some(SidebarClick::Shield) => self.open_shield(),
            Some(SidebarClick::Feedback) => self.open_feedback(),
            Some(SidebarClick::Omnibar) => self.focus_omnibar(),
            None => {}
        }
    }

    fn paint(&mut self) {
        let phase = if self.shutdown_done {
            gork_core_types::HwndTeardownPhase::Close
        } else {
            gork_core_types::HwndTeardownPhase::Running
        };
        if !gork_core_types::may_create_d2d_hwnd_target(phase) {
            return;
        }
        self.optical.refresh();
        let text = read_hwnd_text(self.omnibar);
        let focused = self.omnibar_is_being_edited();
        if let Err(err) = self.painter.paint(
            self.hwnd,
            &self.session,
            &self.theme,
            &text,
            focused,
            self.hover,
            self.tab_scroll,
        ) {
            if err.code() == windows::core::HRESULT(0x8899_000C_u32 as i32) {
                self.painter.discard();
                let _ = self.painter.paint(
                    self.hwnd,
                    &self.session,
                    &self.theme,
                    &text,
                    focused,
                    self.hover,
                    self.tab_scroll,
                );
            }
        }
    }

    fn shutdown(&mut self) {
        if self.shutdown_done {
            return;
        }
        self.shutdown_done = true;
        crate::uia::begin_shutdown();
        self.painter.begin_shutdown();
        self.optical.begin_shutdown();
        unsafe {
            let _ = KillTimer(self.hwnd, IDLE_TIMER);
            let _ = KillTimer(self.hwnd, COMPACT_TIMER);
            let _ = KillTimer(self.hwnd, SESSION_TIMER);
        }
        self.destroy_compact_overlay();
        if let Some(mut toast) = self.toast.take() {
            toast.close();
        }
        if let Some(find) = self.find_bar.take() {
            find.close();
        }
        if let Some(modal) = self.omnibar_modal.take() {
            modal.close();
        }
        if let Some(modal) = self.command_palette.take() {
            modal.close();
        }
        if let Some(ui) = self.downloads_ui.take() {
            ui.close();
        }
        if !self.persistence.private_window {
            crate::downloads_store::save(&self.user_data_dir, &self.downloads);
        }
        if self.persistence.private_window {
            self.security.cert_cache.clear_private();
        } else {
            self.security.cert_cache.clear_all();
        }
        self.security.cert_cache_attempted.clear();
        self.security.https_session.clear();
        if let Some(backend) = &self.backend {
            backend.clear_http_hosts();
        }
        self.security
            .persist(&self.user_data_dir, self.persistence.private_window);
        self.close_pip();
        if let Some(rename) = self.workspace_rename.take() {
            rename.close();
        }
        if let Some(ui) = self.autocomplete_ui.take() {
            ui.close();
        }
        if let Some(backend) = &self.backend {
            unsafe {
                backend.set_find_count_callback(None, ptr::null_mut());
                backend.set_glance_callback(None, ptr::null_mut());
                backend.set_download_callback(None, ptr::null_mut());
                backend.set_media_callback(None, ptr::null_mut());
                backend.set_script_message_callback(None, ptr::null_mut());
            }
            backend.set_login_capture_enabled(false);
        }
        self.dismiss_ask_gork();
        self.close_settings_view();
        if let Some(ui) = self.shield_ui.take() {
            ui.close();
        }
        self.close_library();
        self.close_little_gork_registry();
        if let Some(little) = self.little_gork.take() {
            unsafe {
                if windows::Win32::UI::WindowsAndMessaging::IsWindow(little.hwnd).as_bool() {
                    let _ = DestroyWindow(little.hwnd);
                }
            }
        }
        if let Some(mut fetch) = self.live_fetch.take() {
            fetch.cancel();
        }
        self.dismiss_passwords();
        self.destroy_glance_view();
        self.destroy_all_views();
        self.drain_nav_messages();
        self.drain_phase10_messages();
        if !self.find_cb_ctx.is_null() {
            unsafe {
                drop(Box::from_raw(self.find_cb_ctx));
            }
            self.find_cb_ctx = ptr::null_mut();
        }
        if !self.phase9_ctx.is_null() {
            unsafe {
                drop(Box::from_raw(self.phase9_ctx));
            }
            self.phase9_ctx = ptr::null_mut();
        }
        self.cancel_ask_stream();
        self.dismiss_save_login();
        // Keep gork_backend.dll / gork_engine_wk.dll loaded until the main HWND
        // is destroyed. WebKit child WM_DESTROY can still call into those modules.
        self.painter.begin_shutdown();
        let saved = self.persist_session();
        if saved && !self.persistence.private_window {
            clear_crash_marker(&self.user_data_dir);
        }
        if !self.persistence.private_window {
            let _ = self
                .settings
                .save_to_path(&BrowserSettings::settings_path(&self.user_data_dir));
            let _ = self.adblock.persist(&self.user_data_dir);
        }
    }

    fn focus_omnibar(&mut self) {
        unsafe {
            let _ = ShowWindow(self.omnibar, SW_SHOW);
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(self.omnibar);
            let _ = InvalidateRect(self.hwnd, None, false);
        }
    }

    fn refresh_edit_brush(&mut self) {
        unsafe {
            if !self.edit_brush.0.is_null() {
                let _ = DeleteObject(self.edit_brush);
            }
            self.edit_brush = CreateSolidBrush(self.theme.omnibar_fill());
        }
    }

    fn release_gdi(&mut self) {
        unsafe {
            if !self.ui_font.0.is_null() {
                let _ = DeleteObject(self.ui_font);
                self.ui_font = HFONT::default();
            }
            if !self.edit_brush.0.is_null() {
                let _ = DeleteObject(self.edit_brush);
                self.edit_brush = HBRUSH::default();
            }
        }
    }
}

const ACCEL_OMNIBAR: u16 = 2001;
const ACCEL_NEW_TAB: u16 = 2002;
const ACCEL_CLOSE_TAB: u16 = 2003;
const ACCEL_SIDEBAR: u16 = 2004;
const ACCEL_LAYOUT: u16 = 2005;
const ACCEL_FEEDBACK: u16 = 2006;
const ACCEL_RELOAD: u16 = 2007;
const ACCEL_BACK: u16 = 2008;
const ACCEL_FORWARD: u16 = 2009;
const ACCEL_PASSWORDS: u16 = 2010;
const ACCEL_WS_PREV: u16 = 2011;
const ACCEL_WS_NEXT: u16 = 2012;
const ACCEL_COMPACT: u16 = 2013;
const ACCEL_NEXT_TAB: u16 = 2015;
const ACCEL_PREV_TAB: u16 = 2016;
const ACCEL_HARD_RELOAD: u16 = 2017;
const ACCEL_SPLIT: u16 = 2018;
const ACCEL_SPLIT_LEFT: u16 = 2019;
const ACCEL_SPLIT_RIGHT: u16 = 2020;
const ACCEL_GLANCE: u16 = 2021;
const ACCEL_GLANCE_EXPAND: u16 = 2022;
const ACCEL_NEW_FOLDER: u16 = 2023;
const ACCEL_ASK_GORK: u16 = 2024;
const ACCEL_FIND: u16 = 2025;
const ACCEL_ZOOM_IN: u16 = 2026;
const ACCEL_ZOOM_OUT: u16 = 2027;
const ACCEL_ZOOM_RESET: u16 = 2028;
const ACCEL_COPY_URL: u16 = 2029;
const ACCEL_BOOKMARK: u16 = 2030;
const ACCEL_COMMAND_PALETTE: u16 = 2033;
const ACCEL_DOWNLOADS: u16 = 2034;
const ACCEL_SPLIT_VERTICAL: u16 = 2035;
const ACCEL_SPLIT_HORIZONTAL: u16 = 2036;
const ACCEL_SPLIT_GRID: u16 = 2037;
const ACCEL_UNSPLIT: u16 = 2038;
const ACCEL_FIND_NEXT: u16 = 2031;
const ACCEL_FIND_PREV: u16 = 2032;
const ACCEL_WS_1: u16 = 2041;
const ACCEL_PRIVATE: u16 = 2042;
const ACCEL_ASK_SELECTION: u16 = 2043;
const ACCEL_NEW_WINDOW: u16 = 2044;
const ACCEL_LIBRARY: u16 = 2045;
const ACCEL_HISTORY: u16 = 2046;
const ACCEL_SETTINGS: u16 = 2047;

fn chord_accel(chord: &KeyChord, cmd: u16) -> ACCEL {
    let mut virt = FVIRTKEY;
    if chord.ctrl {
        virt |= FCONTROL;
    }
    if chord.shift {
        virt |= FSHIFT;
    }
    if chord.alt {
        virt |= FALT;
    }
    ACCEL {
        fVirt: virt,
        key: virtual_key_for(&chord.key),
        cmd,
    }
}

fn virtual_key_for(key: &str) -> u16 {
    match key {
        "Tab" | "TAB" => VK_TAB.0,
        "," => 0xBC,
        other if other.len() == 1 => other.as_bytes()[0] as u16,
        _ => 0,
    }
}

fn apply_store_accel(
    entries: &mut [ACCEL],
    store: &ShortcutStore,
    command: ShortcutCommand,
    cmd: u16,
) {
    if let Some(chord) = store.chord_for(command) {
        if let Some(slot) = entries.iter_mut().find(|entry| entry.cmd == cmd) {
            *slot = chord_accel(chord, cmd);
        }
    }
}

unsafe fn create_accelerators() -> HACCEL {
    let store = CURRENT_SHORTCUTS.with(|slot| slot.borrow().clone());
    let mut entries = [
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: VK_L.0,
            cmd: ACCEL_OMNIBAR,
        },
        ACCEL {
            fVirt: FVIRTKEY | FALT,
            key: VK_D.0,
            cmd: ACCEL_OMNIBAR,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: VK_T.0,
            cmd: ACCEL_NEW_TAB,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: VK_W.0,
            cmd: ACCEL_CLOSE_TAB,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FSHIFT,
            key: VK_V.0,
            cmd: ACCEL_LAYOUT,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FSHIFT,
            key: VK_F.0,
            cmd: ACCEL_FEEDBACK,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: VK_R.0,
            cmd: ACCEL_RELOAD,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FSHIFT,
            key: VK_R.0,
            cmd: ACCEL_HARD_RELOAD,
        },
        ACCEL {
            fVirt: FVIRTKEY | FALT,
            key: VK_LEFT.0,
            cmd: ACCEL_BACK,
        },
        ACCEL {
            fVirt: FVIRTKEY | FALT,
            key: VK_RIGHT.0,
            cmd: ACCEL_FORWARD,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FSHIFT,
            key: VK_P.0,
            cmd: ACCEL_PASSWORDS,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FALT,
            key: VK_Q.0,
            cmd: ACCEL_WS_PREV,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FALT,
            key: VK_E.0,
            cmd: ACCEL_WS_NEXT,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FALT,
            key: VK_C.0,
            cmd: ACCEL_COMPACT,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FALT,
            key: VK_S.0,
            cmd: ACCEL_SPLIT,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FSHIFT,
            key: VK_S.0,
            cmd: ACCEL_SPLIT,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FALT,
            key: VK_LEFT.0,
            cmd: ACCEL_SPLIT_LEFT,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FALT,
            key: VK_RIGHT.0,
            cmd: ACCEL_SPLIT_RIGHT,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FALT,
            key: VK_F.0,
            cmd: ACCEL_NEW_FOLDER,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FSHIFT,
            key: VK_G.0,
            cmd: ACCEL_GLANCE,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FSHIFT,
            key: VK_E.0,
            cmd: ACCEL_GLANCE_EXPAND,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FSHIFT,
            key: VK_A.0,
            cmd: ACCEL_ASK_GORK,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: VK_TAB.0,
            cmd: ACCEL_NEXT_TAB,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FSHIFT,
            key: VK_TAB.0,
            cmd: ACCEL_PREV_TAB,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: VK_F.0,
            cmd: ACCEL_FIND,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: 0xBB,
            cmd: ACCEL_ZOOM_IN,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: 0x6B,
            cmd: ACCEL_ZOOM_IN,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: 0xBD,
            cmd: ACCEL_ZOOM_OUT,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: 0x6D,
            cmd: ACCEL_ZOOM_OUT,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: 0x30,
            cmd: ACCEL_ZOOM_RESET,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: 0x60,
            cmd: ACCEL_ZOOM_RESET,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FSHIFT,
            key: VK_C.0,
            cmd: ACCEL_COPY_URL,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: VK_D.0,
            cmd: ACCEL_BOOKMARK,
        },
        ACCEL {
            fVirt: FVIRTKEY,
            key: 0x72,
            cmd: ACCEL_FIND_NEXT,
        },
        ACCEL {
            fVirt: FVIRTKEY | FSHIFT,
            key: 0x72,
            cmd: ACCEL_FIND_PREV,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: 0x31,
            cmd: ACCEL_WS_1,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: 0x32,
            cmd: ACCEL_WS_1 + 1,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: 0x33,
            cmd: ACCEL_WS_1 + 2,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: 0x34,
            cmd: ACCEL_WS_1 + 3,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: 0x35,
            cmd: ACCEL_WS_1 + 4,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: 0x36,
            cmd: ACCEL_WS_1 + 5,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: 0x37,
            cmd: ACCEL_WS_1 + 6,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: 0x38,
            cmd: ACCEL_WS_1 + 7,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: 0x39,
            cmd: ACCEL_WS_1 + 8,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: VK_K.0,
            cmd: ACCEL_COMMAND_PALETTE,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: VK_J.0,
            cmd: ACCEL_DOWNLOADS,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FALT,
            key: VK_V.0,
            cmd: ACCEL_SPLIT_VERTICAL,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FALT,
            key: VK_H.0,
            cmd: ACCEL_SPLIT_HORIZONTAL,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FALT,
            key: VK_G.0,
            cmd: ACCEL_SPLIT_GRID,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FALT,
            key: VK_U.0,
            cmd: ACCEL_UNSPLIT,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: VK_N.0,
            cmd: ACCEL_NEW_WINDOW,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FSHIFT,
            key: VK_N.0,
            cmd: ACCEL_PRIVATE,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL | FSHIFT,
            key: 0x4F,
            cmd: ACCEL_LIBRARY,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: VK_H.0,
            cmd: ACCEL_HISTORY,
        },
        ACCEL {
            fVirt: FVIRTKEY | FALT,
            key: VK_G.0,
            cmd: ACCEL_ASK_SELECTION,
        },
        ACCEL {
            fVirt: FVIRTKEY | FCONTROL,
            key: 0xBC,
            cmd: ACCEL_SETTINGS,
        },
    ];
    apply_store_accel(
        &mut entries,
        &store,
        ShortcutCommand::NewWindow,
        ACCEL_NEW_WINDOW,
    );
    apply_store_accel(
        &mut entries,
        &store,
        ShortcutCommand::NewPrivateWindow,
        ACCEL_PRIVATE,
    );
    apply_store_accel(
        &mut entries,
        &store,
        ShortcutCommand::Library,
        ACCEL_LIBRARY,
    );
    apply_store_accel(
        &mut entries,
        &store,
        ShortcutCommand::History,
        ACCEL_HISTORY,
    );
    apply_store_accel(
        &mut entries,
        &store,
        ShortcutCommand::Feedback,
        ACCEL_FEEDBACK,
    );
    apply_store_accel(
        &mut entries,
        &store,
        ShortcutCommand::AskSelection,
        ACCEL_ASK_SELECTION,
    );
    apply_store_accel(&mut entries, &store, ShortcutCommand::NewTab, ACCEL_NEW_TAB);
    apply_store_accel(
        &mut entries,
        &store,
        ShortcutCommand::CloseTab,
        ACCEL_CLOSE_TAB,
    );
    apply_store_accel(
        &mut entries,
        &store,
        ShortcutCommand::Omnibar,
        ACCEL_OMNIBAR,
    );
    apply_store_accel(&mut entries, &store, ShortcutCommand::Reload, ACCEL_RELOAD);
    apply_store_accel(&mut entries, &store, ShortcutCommand::Find, ACCEL_FIND);
    apply_store_accel(
        &mut entries,
        &store,
        ShortcutCommand::Bookmark,
        ACCEL_BOOKMARK,
    );
    apply_store_accel(
        &mut entries,
        &store,
        ShortcutCommand::Downloads,
        ACCEL_DOWNLOADS,
    );
    apply_store_accel(
        &mut entries,
        &store,
        ShortcutCommand::CommandPalette,
        ACCEL_COMMAND_PALETTE,
    );
    apply_store_accel(
        &mut entries,
        &store,
        ShortcutCommand::AskGork,
        ACCEL_ASK_GORK,
    );
    apply_store_accel(
        &mut entries,
        &store,
        ShortcutCommand::Passwords,
        ACCEL_PASSWORDS,
    );
    apply_store_accel(
        &mut entries,
        &store,
        ShortcutCommand::Settings,
        ACCEL_SETTINGS,
    );
    CreateAcceleratorTableW(&entries).unwrap_or_default()
}

impl App {
    fn handle_accel(&mut self, id: u16) -> bool {
        match id {
            ACCEL_OMNIBAR => self.open_floating_omnibar(),
            ACCEL_NEW_TAB => {
                self.blur_active_view();
                self.session.open_tab("about:blank");
                self.activate_current_tab();
            }
            ACCEL_CLOSE_TAB => {
                if let Some(tab) = self.session.active {
                    self.close_tab_ui(tab, false);
                }
            }
            ACCEL_SIDEBAR | ACCEL_COMPACT => {
                self.toggle_compact_mode();
            }
            ACCEL_LAYOUT => {
                self.session.toggle_tab_layout();
                self.layout_children();
            }
            ACCEL_FEEDBACK => self.open_feedback(),
            ACCEL_RELOAD => {
                if let (Some(backend), Some(view)) = (&self.backend, self.active_view()) {
                    backend.reload(view.0, false);
                }
            }
            ACCEL_HARD_RELOAD => self.hard_reload(),
            ACCEL_BACK => self.go_back(),
            ACCEL_FORWARD => self.go_forward(),
            ACCEL_PASSWORDS => self.open_passwords(),
            ACCEL_WS_PREV => {
                self.blur_active_view();
                self.session.cycle_workspace(-1);
                self.activate_current_tab();
            }
            ACCEL_WS_NEXT => {
                self.blur_active_view();
                self.session.cycle_workspace(1);
                self.activate_current_tab();
            }
            ACCEL_SPLIT => self.toggle_split_view(),
            ACCEL_SPLIT_LEFT => self.focus_split(SplitPane::Left),
            ACCEL_SPLIT_RIGHT => self.focus_split(SplitPane::Right),
            ACCEL_NEW_FOLDER => self.create_folder_from_active(),
            ACCEL_GLANCE => self.open_glance_preview(),
            ACCEL_GLANCE_EXPAND => self.expand_glance_to_tab(),
            ACCEL_ASK_GORK => self.open_ask_gork(),
            ACCEL_NEXT_TAB => {
                self.blur_active_view();
                self.session.cycle(1);
                self.activate_current_tab();
            }
            ACCEL_PREV_TAB => {
                self.blur_active_view();
                self.session.cycle(-1);
                self.activate_current_tab();
            }
            ACCEL_FIND => self.open_find_bar(),
            ACCEL_ZOOM_IN => self.nudge_zoom(gork_core_types::ZOOM_STEP),
            ACCEL_ZOOM_OUT => self.nudge_zoom(-gork_core_types::ZOOM_STEP),
            ACCEL_ZOOM_RESET => self.apply_zoom(1.0),
            ACCEL_COPY_URL => self.copy_current_url(),
            ACCEL_BOOKMARK => self.toggle_bookmark_active(),
            ACCEL_COMMAND_PALETTE => self.open_command_palette(),
            ACCEL_DOWNLOADS => self.open_downloads_popup(),
            ACCEL_SPLIT_VERTICAL => {
                self.session.split_vertical();
                self.toggle_split_view_refresh();
            }
            ACCEL_SPLIT_HORIZONTAL => {
                self.session.split_horizontal();
                self.toggle_split_view_refresh();
            }
            ACCEL_SPLIT_GRID => {
                self.session.split_grid();
                self.toggle_split_view_refresh();
            }
            ACCEL_UNSPLIT => {
                self.session.unsplit();
                self.activate_current_tab();
            }
            ACCEL_PRIVATE => self.open_private_window(),
            ACCEL_NEW_WINDOW => self.open_new_window(),
            ACCEL_LIBRARY => self.open_library(LibraryTab::Bookmarks),
            ACCEL_HISTORY => self.open_library(LibraryTab::History),
            ACCEL_SETTINGS => self.open_settings(),
            ACCEL_ASK_SELECTION => self.ask_gork_about_selection(),
            ACCEL_FIND_NEXT => {
                if self.find_bar.is_some() {
                    self.run_find(true);
                }
            }
            ACCEL_FIND_PREV => {
                if self.find_bar.is_some() {
                    self.run_find(false);
                }
            }
            id if (ACCEL_WS_1..ACCEL_WS_1 + 9).contains(&id) => {
                self.blur_active_view();
                self.session
                    .switch_workspace_one_based((id - ACCEL_WS_1 + 1) as usize);
                self.activate_current_tab();
            }
            _ => return false,
        }
        true
    }
}

unsafe fn create_hidden_button(parent: HWND, id: i32) -> windows::core::Result<HWND> {
    CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        w!(""),
        WS_CHILD,
        0,
        0,
        1,
        1,
        parent,
        crate::winutil::ctrl_id(id),
        None,
        None,
    )
}

fn clip_round_hwnd(hwnd: HWND, dpi: u32) {
    if hwnd.0.is_null() {
        return;
    }
    unsafe {
        let mut rect = windows::Win32::Foundation::RECT::default();
        let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rect);
        if rect.right < 8 || rect.bottom < 8 {
            let _ = SetWindowRgn(hwnd, HRGN::default(), true);
            return;
        }
        let radius = scale(VIEWPORT_CLIP_RADIUS_DIP, dpi).max(1);
        let rgn = CreateRoundRectRgn(0, 0, rect.right + 1, rect.bottom + 1, radius, radius);
        if !rgn.0.is_null() && SetWindowRgn(hwnd, rgn, true) == 0 {
            let _ = DeleteObject(rgn);
        }
    }
}

unsafe fn place_button(parent: HWND, id: i32, x: i32, y: i32, w: i32, h: i32, visible: bool) {
    if let Ok(child) = windows::Win32::UI::WindowsAndMessaging::GetDlgItem(parent, id) {
        let _ = MoveWindow(child, x, y, w, h, true);
        show(child, visible);
    }
}

unsafe fn show(hwnd: HWND, visible: bool) {
    let _ = ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE });
}

unsafe fn register_class() -> windows::core::Result<()> {
    let class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wndproc),
        hInstance: GetModuleHandleW(None)?.into(),
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        hbrBackground: HBRUSH(ptr::null_mut()),
        lpszClassName: CLASS,
        ..Default::default()
    };
    if RegisterClassW(&class) == 0 {
        return Err(windows::core::Error::from_win32());
    }
    Ok(())
}

unsafe fn register_overlay() -> windows::core::Result<()> {
    let class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(overlay_proc),
        hInstance: GetModuleHandleW(None)?.into(),
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        lpszClassName: OVERLAY_CLASS,
        ..Default::default()
    };
    let _ = RegisterClassW(&class);
    Ok(())
}

unsafe extern "system" fn overlay_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let create = &*(lparam.0 as *const CREATESTRUCTW);
        let _ = create;
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    if msg == WM_NCCALCSIZE {
        return handle_nccalcsize(hwnd, wparam, lparam);
    }
    if msg == WM_NCACTIVATE {
        // Keep DWM active-backdrop state, but do not paint native caption buttons.
        return handle_ncactivate(hwnd, wparam);
    }
    if msg == WM_NCPAINT {
        return LRESULT(0);
    }
    if msg == WM_NCHITTEST {
        let chrome = app_mut(hwnd)
            .map(|app| {
                let mut chrome = app.session.chrome;
                chrome.maximized = unsafe { IsZoomed(hwnd).as_bool() };
                chrome
            })
            .unwrap_or_default();
        return hit_test(hwnd, lparam, chrome);
    }

    if msg == WM_CLOSE {
        if let Some(app) = app_mut(hwnd) {
            app.shutdown();
        }
        let ptr = app_mut(hwnd)
            .map(|app| app as *mut App)
            .unwrap_or(ptr::null_mut());
        let _ = DestroyWindow(hwnd);
        let last = WINDOW_REGISTRY.with(|registry| registry.borrow().is_empty());
        if !last && !ptr.is_null() {
            set_app(hwnd, ptr::null_mut());
            drop(Box::from_raw(ptr));
        }
        return LRESULT(0);
    }
    if msg == WM_DESTROY {
        let registered = BROWSER_WINDOWS.with(|windows| {
            windows
                .borrow()
                .iter()
                .any(|(bits, _)| *bits == hwnd.0 as isize)
        });
        if !registered {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        if let Some(app) = app_mut(hwnd) {
            app.shutdown();
            app.painter.begin_shutdown();
            app.optical.begin_shutdown();
        }
        unsafe {
            crate::uia::notify_provider_removed(hwnd);
        }
        let window_id = app_mut(hwnd).map(|app| app.window_id).unwrap_or(0);
        unregister_browser_window(hwnd);
        let quit = WINDOW_REGISTRY.with(|registry| {
            if window_id == 0 {
                registry.borrow().is_empty()
            } else {
                matches!(
                    registry.borrow_mut().close(window_id),
                    gork_core_types::CloseOutcome::Quit
                )
            }
        });
        if quit {
            LAST_APP.with(|slot| {
                *slot.borrow_mut() = app_mut(hwnd)
                    .map(|app| app as *mut App)
                    .unwrap_or(ptr::null_mut());
            });
            PostQuitMessage(0);
        }
        return LRESULT(0);
    }
    if msg == WM_NCDESTROY {
        if let Some(app) = app_mut(hwnd) {
            app.painter.begin_shutdown();
            app.optical.begin_shutdown();
        }
        unsafe {
            crate::uia::notify_provider_removed(hwnd);
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let Some(app) = app_mut(hwnd) else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };

    if app.shutdown_done
        && !matches!(
            msg,
            WM_PAINT | WM_GETOBJECT | WM_DESTROY | WM_NCDESTROY | WM_CLOSE | WM_LITTLE_GORK_CLOSED
        )
    {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    match msg {
        WM_GETOBJECT => {
            if app.shutdown_done {
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            let id = if app.session.chrome.tab_layout == TabLayout::Vertical {
                AutomationId::VerticalTabStrip
            } else {
                AutomationId::HorizontalTabStrip
            };
            if let Some(result) = handle_getobject(hwnd, wparam, lparam, id, "Gork Browser") {
                return result;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_CTLCOLOREDIT => {
            let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut _);
            unsafe {
                let _ = windows::Win32::Graphics::Gdi::SetBkMode(
                    hdc,
                    windows::Win32::Graphics::Gdi::OPAQUE,
                );
                let _ = windows::Win32::Graphics::Gdi::SetTextColor(hdc, app.theme.primary_ink());
                let _ = windows::Win32::Graphics::Gdi::SetBkColor(hdc, app.theme.omnibar_fill());
            }
            LRESULT(app.edit_brush.0 as isize)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let _ = BeginPaint(hwnd, &mut ps);
            if !app.shutdown_done {
                app.paint();
            }
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_ACTIVATE => {
            let state = (wparam.0 & 0xFFFF) as u32;
            let minimized = unsafe { IsIconic(hwnd).as_bool() };
            match on_window_activate(state == WA_INACTIVE, minimized) {
                ViewVisibilityAction::KeepVisibleBlur => app.blur_active_view(),
                ViewVisibilityAction::Hide => {
                    app.blur_active_view();
                    app.hide_all_views();
                }
                ViewVisibilityAction::ShowAndFocus => {
                    apply_backdrop(hwnd, app.theme.dark, app.settings.glass_backdrop);
                    app.focus_active_view();
                }
            }
            LRESULT(0)
        }
        WM_SIZE | WM_DPICHANGED => {
            app.painter.discard();
            app.layout_children();
            if unsafe { IsIconic(hwnd).as_bool() } {
                app.blur_active_view();
                app.hide_all_views();
            }
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            app.theme = Theme::resolve(
                app.settings.glass_clarity,
                app.settings.glass_backdrop,
                app.settings.appearance,
            );
            apply_backdrop(hwnd, app.theme.dark, app.settings.glass_backdrop);
            app.refresh_edit_brush();
            app.painter.discard();
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == IDLE_TIMER {
                app.tick_idle();
                app.poll_media();
            }
            if wparam.0 == COMPACT_TIMER {
                app.tick_compact();
            }
            if wparam.0 == SESSION_TIMER {
                app.flush_session_if_dirty();
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as u16;
            let notify = ((wparam.0 >> 16) & 0xFFFF) as u16;
            if id == control_id::OMNIBAR_INPUT as u16 && notify == 0x0300 {
                app.refresh_autocomplete();
            }
            if id == control_id::OMNIBAR_INPUT as u16 && (notify == 0x0200 || notify == 0x0100) {
                unsafe {
                    if notify == 0x0200 {
                        let _ = ShowWindow(app.omnibar, SW_HIDE);
                    } else {
                        let _ = ShowWindow(app.omnibar, SW_SHOW);
                    }
                    let _ = InvalidateRect(hwnd, None, false);
                }
            }
            if app.handle_accel(id) {
                return LRESULT(0);
            }
            app.handle_command(id as i32);
            LRESULT(0)
        }
        WM_SETCURSOR => {
            if let Some(split) = app.session.split.as_ref() {
                let (dpi, metrics, _) = app.metrics();
                let multi = gork_core_types::multi_split_layout(
                    app.session.chrome.web_content_rect(metrics),
                    split.layout,
                    split.pane_count(),
                    split.ratio,
                    split.ratio_y,
                );
                let mut pt = windows::Win32::Foundation::POINT::default();
                unsafe {
                    let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt);
                    let _ = windows::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut pt);
                }
                for divider in multi.divider_slice() {
                    if dip_rect_contains_px(divider.rect, pt.x, pt.y, dpi) {
                        unsafe {
                            let cursor = LoadCursorW(
                                None,
                                if divider.vertical {
                                    IDC_SIZEWE
                                } else {
                                    IDC_SIZENS
                                },
                            )
                            .unwrap_or_default();
                            let _ = windows::Win32::UI::WindowsAndMessaging::SetCursor(cursor);
                        }
                        return LRESULT(1);
                    }
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOVE => {
            app.sync_compact_overlay();
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let (dpi, metrics, _) = app.metrics();
            let hit = crate::sidebar::hit_test_sidebar_px(
                &app.session,
                x,
                y,
                dpi,
                metrics,
                app.tab_scroll,
            );
            if matches!(hit, Some(crate::sidebar::SidebarClick::NewTab)) {
                app.show_container_picker();
                return LRESULT(0);
            }
            let tab = match hit {
                Some(
                    crate::sidebar::SidebarClick::Tab(id)
                    | crate::sidebar::SidebarClick::TabClose(id),
                ) => Some(id),
                _ => None,
            };
            if x <= scale(
                app.session
                    .chrome
                    .sidebar_width()
                    .max(app.session.chrome.sidebar_width_dip),
                dpi,
            ) || app.session.compact.enabled
            {
                app.show_context_menu(tab);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let (dpi, metrics, _) = app.metrics();
            let omni = app.session.chrome.omnibar_rect(metrics);
            let ox = scale(omni.x, dpi);
            let oy = scale(omni.y, dpi);
            if x >= ox
                && x <= ox + scale(omni.width, dpi)
                && y >= oy
                && y <= oy + scale(omni.height, dpi)
            {
                app.focus_omnibar();
            } else if app.session.glance.is_some() {
                let (_, metrics, _) = app.metrics();
                match crate::glance::glance_header_hit(&app.session, metrics, x, y, dpi) {
                    Some(crate::glance::GlanceHeaderHit::Close) => app.dismiss_glance(),
                    Some(crate::glance::GlanceHeaderHit::Expand) => app.expand_glance_to_tab(),
                    Some(crate::glance::GlanceHeaderHit::Split) => app.split_glance_with_current(),
                    _ => {
                        let card = gork_core_types::glance_layout(
                            app.session.chrome.web_content_rect(metrics),
                        )
                        .card;
                        if !dip_rect_contains_px(card, x, y, dpi) {
                            app.dismiss_glance();
                        }
                    }
                }
            } else if let Some(split) = app.session.split.clone() {
                let (_, metrics, _) = app.metrics();
                let multi = gork_core_types::multi_split_layout(
                    app.session.chrome.web_content_rect(metrics),
                    split.layout,
                    split.pane_count(),
                    split.ratio,
                    split.ratio_y,
                );
                let mut hit_divider = false;
                for divider in multi.divider_slice() {
                    if dip_rect_contains_px(divider.rect, x, y, dpi) {
                        app.split_dragging = true;
                        app.split_drag_vertical = divider.vertical;
                        hit_divider = true;
                        unsafe {
                            SetCapture(hwnd);
                        }
                        break;
                    }
                }
                if !hit_divider {
                    let mut focused = false;
                    for (index, id) in split.pane_ids().into_iter().enumerate() {
                        if dip_rect_contains_px(multi.panes[index], x, y, dpi) {
                            app.session.activate(id);
                            app.focus_split(gork_core_types::SplitPane::from_index(index));
                            focused = true;
                            break;
                        }
                    }
                    if !focused {
                        app.handle_sidebar_click(x, y, dpi);
                    }
                }
            } else {
                app.handle_sidebar_click(x, y, dpi);
                if let Some(SidebarClick::Tab(id) | SidebarClick::TabClose(id)) =
                    hit_test_sidebar_px(&app.session, x, y, dpi, metrics, app.tab_scroll)
                {
                    app.drag_tab = Some(id);
                    app.drag_start = (x, y);
                    app.dragging = false;
                    unsafe {
                        SetCapture(hwnd);
                    }
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let (dpi, metrics, _) = app.metrics();
            if !app.tracking_mouse {
                unsafe {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut track);
                }
                app.tracking_mouse = true;
            }
            let hover = hover_target_px(&app.session, x, y, dpi, metrics, app.tab_scroll);
            if hover != app.hover {
                app.hover = hover;
                unsafe {
                    let _ = InvalidateRect(hwnd, None, false);
                }
            }
            if app.split_dragging {
                let content = app.session.chrome.web_content_rect(metrics);
                if app.split_drag_vertical {
                    let ratio = split_ratio_from_pointer(content, px_to_dip(x, dpi));
                    app.session.set_split_ratio(ratio);
                } else if content.height > 0 {
                    let relative = (px_to_dip(y, dpi) - content.y) as f32 / content.height as f32;
                    app.session.set_split_ratio_y(relative);
                }
                app.layout_children();
            } else if let Some(id) = app.drag_tab {
                let dx = (x - app.drag_start.0).abs();
                let dy = (y - app.drag_start.1).abs();
                if dx + dy > 6 {
                    app.dragging = true;
                    app.session
                        .compact
                        .handle(gork_core_types::CompactEvent::TabDrag(true));
                    let _ = id;
                    unsafe {
                        let _ = InvalidateRect(hwnd, None, false);
                    }
                }
            } else if app.session.compact.enabled {
                app.tick_compact();
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            app.tracking_mouse = false;
            app.hover = HoverTarget::None;
            unsafe {
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as i32;
            let (_, metrics, _) = app.metrics();
            app.tab_scroll = clamp_tab_scroll(app.tab_scroll - delta / 4, &app.session, metrics);
            unsafe {
                let _ = InvalidateRect(hwnd, None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if app.split_dragging {
                app.split_dragging = false;
                unsafe {
                    let _ = ReleaseCapture();
                }
                app.persist_session();
            }
            if let Some(id) = app.drag_tab.take() {
                unsafe {
                    let _ = ReleaseCapture();
                }
                if app.dragging {
                    let x = (lparam.0 & 0xFFFF) as i16 as i32;
                    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                    let (dpi, metrics, _) = app.metrics();
                    if let Some(target) = gork_core_types::drop_target_at(
                        &app.session,
                        px_to_dip(x, dpi),
                        px_to_dip(y, dpi),
                        metrics,
                        app.tab_scroll,
                    ) {
                        app.session.apply_drop(id, target);
                        app.mark_session_dirty();
                        app.layout_children();
                    } else {
                        let content = app.session.chrome.web_content_rect(metrics);
                        let xd = px_to_dip(x, dpi);
                        let yd = px_to_dip(y, dpi);
                        let edge = 28;
                        if xd >= content.x
                            && xd <= content.right()
                            && yd >= content.y
                            && yd <= content.bottom()
                            && (xd - content.x < edge
                                || content.right() - xd < edge
                                || yd - content.y < edge
                                || content.bottom() - yd < edge)
                        {
                            app.session.split_with_tab(id);
                            app.toggle_split_view_refresh();
                        }
                    }
                    app.session
                        .compact
                        .handle(gork_core_types::CompactEvent::TabDrag(false));
                }
                app.dragging = false;
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if app.autocomplete.open && app.omnibar_is_being_edited() {
                match wparam.0 as u16 {
                    vk if vk == VK_DOWN.0 => {
                        app.autocomplete.move_selection(1);
                        app.sync_autocomplete_popup();
                        return LRESULT(0);
                    }
                    vk if vk == VK_UP.0 => {
                        app.autocomplete.move_selection(-1);
                        app.sync_autocomplete_popup();
                        return LRESULT(0);
                    }
                    vk if vk == VK_ESCAPE.0 => {
                        app.autocomplete.dismiss();
                        if let Some(ui) = &app.autocomplete_ui {
                            ui.hide();
                        }
                        return LRESULT(0);
                    }
                    _ => {}
                }
            }
            if app.handle_shortcut(VIRTUAL_KEY(wparam.0 as u16)) {
                LRESULT(0)
            } else if wparam.0 as u16 == 0x0D {
                app.navigate_from_omnibar();
                LRESULT(0)
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_FIND_COUNT => {
            let generation = lparam.0 as u32;
            if generation == 0
                || generation != app.find_generation
                || app.find_tab != app.session.active
            {
                return LRESULT(0);
            }
            let total = wparam.0 as u32;
            if app.find_bar.is_some() {
                if let Some(find) = app.find_bar.as_ref() {
                    let active = if total == 0 {
                        0
                    } else {
                        app.find_active.max(1).min(total)
                    };
                    app.find_active = active;
                    find.set_count(active, total);
                }
            }
            LRESULT(0)
        }
        crate::autocomplete_ui::WM_AUTOCOMPLETE_PICK => {
            let index = wparam.0;
            if index < app.autocomplete.items.len() {
                app.autocomplete.selected = index;
                app.autocomplete.explicit = true;
                if lparam.0 != 0 {
                    app.activate_autocomplete();
                } else {
                    app.sync_autocomplete_popup();
                }
            }
            LRESULT(0)
        }
        crate::find_bar::WM_FIND_NEXT => {
            app.run_find(true);
            LRESULT(0)
        }
        crate::find_bar::WM_FIND_PREV => {
            app.run_find(false);
            LRESULT(0)
        }
        crate::find_bar::WM_FIND_QUERY => {
            app.find_active = 0;
            app.run_find(true);
            LRESULT(0)
        }
        crate::find_bar::WM_FIND_CLOSE => {
            app.close_find_bar();
            LRESULT(0)
        }
        crate::compact_overlay::WM_COMPACT_PAINT => {
            app.sync_compact_overlay();
            LRESULT(0)
        }
        crate::compact_overlay::WM_COMPACT_INPUT => {
            app.handle_compact_input(wparam.0 as u32, lparam);
            LRESULT(0)
        }
        crate::compact_overlay::WM_COMPACT_WHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as i32;
            let (_, metrics) = app.compact_overlay_metrics();
            let session = app.compact_hit_session();
            app.tab_scroll = clamp_tab_scroll(app.tab_scroll - delta / 4, &session, metrics);
            app.sync_compact_overlay();
            LRESULT(0)
        }
        crate::compact_overlay::WM_COMPACT_NCHITTEST => app.handle_compact_nchittest(lparam),
        crate::compact_overlay::WM_COMPACT_CAPTION => {
            app.handle_compact_caption(wparam.0 as u32);
            LRESULT(0)
        }
        crate::toast::WM_TOAST_GONE => {
            if app
                .toast
                .as_ref()
                .is_some_and(|toast| toast.hwnd.0 as usize == wparam.0)
            {
                if let Some(toast) = app.toast.as_mut() {
                    toast.forget();
                }
                app.toast = None;
            }
            LRESULT(0)
        }
        WM_OMNIBAR_NAVIGATE => {
            if lparam.0 != 0 {
                let url = Box::from_raw(lparam.0 as *mut String);
                app.navigate_to(&url);
            }
            LRESULT(0)
        }
        WM_OMNIBAR_CLOSED => {
            app.omnibar_modal = None;
            LRESULT(0)
        }
        WM_WORKSPACE_RENAME => {
            if lparam.0 != 0 {
                let name = Box::from_raw(lparam.0 as *mut String);
                let index = app.session.active_workspace;
                if app.session.rename_workspace(index, name.as_str()) {
                    app.show_toast("Workspace renamed");
                    app.persist_session();
                    app.repaint_tab_strips();
                }
            }
            LRESULT(0)
        }
        WM_WORKSPACE_RENAME_CLOSED => {
            app.workspace_rename = None;
            LRESULT(0)
        }
        crate::uia::WM_OMNIBAR_EDIT_KEY => {
            let vk = wparam.0 as u16;
            if vk == 0x0D {
                app.navigate_from_omnibar();
                LRESULT(1)
            } else if app.args.qa_mode || !app.autocomplete.open {
                LRESULT(0)
            } else {
                match vk {
                    0x28 => {
                        app.autocomplete.move_selection(1);
                        app.sync_autocomplete_popup();
                        LRESULT(1)
                    }
                    0x26 => {
                        app.autocomplete.move_selection(-1);
                        app.sync_autocomplete_popup();
                        LRESULT(1)
                    }
                    0x1B => {
                        app.autocomplete.dismiss();
                        if let Some(ui) = &app.autocomplete_ui {
                            ui.hide();
                        }
                        LRESULT(1)
                    }
                    _ => LRESULT(0),
                }
            }
        }
        WM_LOADING_CHANGED => {
            let loading = wparam.0 != 0;
            let tab_id = TabId(lparam.0 as u64);
            if tab_id.0 == ASK_GORK_CALLBACK_TAB_ID {
                if !loading {
                    app.push_ask_gork_state();
                }
                LRESULT(0)
            } else if tab_id.0 == LIBRARY_CALLBACK_TAB_ID {
                if !loading {
                    app.push_library_state();
                }
                LRESULT(0)
            } else if tab_id.0 == GLANCE_CALLBACK_TAB_ID || tab_id.0 == SETTINGS_CALLBACK_TAB_ID {
                LRESULT(0)
            } else {
                if app.session.set_tab_loading(tab_id, loading)
                    && app.session.active == Some(tab_id)
                {
                    app.loading = loading;
                }
                if !loading && !app.shutdown_done {
                    if let Some(url) = app.session.tab(tab_id).map(|tab| tab.url.clone()) {
                        app.apply_boost_for_tab(tab_id, &url);
                    }
                }
                LRESULT(0)
            }
        }
        WM_URL_CHANGED => {
            if lparam.0 != 0 {
                let payload = Box::from_raw(lparam.0 as *mut NavTextPayload);
                app.apply_live_url(TabId(payload.tab_id), payload.view, &payload.text);
            }
            LRESULT(0)
        }
        WM_TITLE_CHANGED => {
            if lparam.0 != 0 {
                let payload = Box::from_raw(lparam.0 as *mut NavTextPayload);
                app.apply_live_title(TabId(payload.tab_id), &payload.text);
            }
            LRESULT(0)
        }
        WM_GLANCE_EXPAND => {
            app.expand_glance_to_tab();
            LRESULT(0)
        }
        WM_GLANCE_SPLIT => {
            app.split_glance_with_current();
            LRESULT(0)
        }
        WM_GLANCE_CLOSE => {
            app.dismiss_glance();
            LRESULT(0)
        }
        WM_GLANCE_REQUEST => {
            if lparam.0 != 0 {
                let payload = Box::from_raw(lparam.0 as *mut GlanceRequestPayload);
                app.open_glance_url(&payload.url, payload.view);
            }
            LRESULT(0)
        }
        WM_DOWNLOAD_EVENT => {
            if lparam.0 != 0 {
                let payload = Box::from_raw(lparam.0 as *mut DownloadEventPayload);
                app.handle_download_event(*payload);
            }
            LRESULT(0)
        }
        WM_SECURITY_EVENT => {
            if lparam.0 != 0 {
                let payload = Box::from_raw(lparam.0 as *mut SecurityEventPayload);
                app.handle_security_event(payload.kind, &payload.text);
            }
            LRESULT(0)
        }
        WM_MEDIA_EVENT => {
            if lparam.0 != 0 {
                let payload = Box::from_raw(lparam.0 as *mut MediaEventPayload);
                app.handle_media_event(*payload);
            }
            LRESULT(0)
        }
        crate::command_palette_modal::WM_PALETTE_EXECUTE => {
            if let Some(action) = crate::command_palette_modal::decode_action(lparam) {
                app.apply_palette_action(action);
            }
            LRESULT(0)
        }
        crate::command_palette_modal::WM_PALETTE_CLOSED => {
            app.command_palette = None;
            LRESULT(0)
        }
        crate::downloads_popup::WM_DOWNLOADS_ACTION => {
            if let Some(action) = crate::downloads_popup::decode_action(lparam) {
                app.handle_download_action(action);
            }
            LRESULT(0)
        }
        crate::downloads_popup::WM_DOWNLOADS_CLOSED => {
            app.downloads_ui = None;
            LRESULT(0)
        }
        crate::pip_window::WM_PIP_CLOSED => {
            app.pip = None;
            app.close_pip();
            LRESULT(0)
        }
        crate::pip_window::WM_PIP_RESIZE => {
            app.resize_pip_view();
            LRESULT(0)
        }
        WM_ASK_GORK_CLOSED => {
            app.dismiss_ask_gork();
            LRESULT(0)
        }
        WM_ASK_GORK_SUBMIT => {
            app.submit_ask_gork(false);
            LRESULT(0)
        }
        WM_ASK_GORK_SUMMARIZE => {
            app.submit_ask_gork(true);
            LRESULT(0)
        }
        WM_ASK_GORK_SIGN_IN => {
            app.open_grok_sign_in();
            LRESULT(0)
        }
        WM_ASK_GORK_CONFIRM_SIGN_IN => {
            app.confirm_grok_sign_in();
            LRESULT(0)
        }
        WM_ASK_GORK_MODE_THIS_PAGE => {
            app.set_ask_gork_mode(AskGorkMode::ThisPage);
            LRESULT(0)
        }
        WM_ASK_GORK_MODE_GENERAL => {
            app.set_ask_gork_mode(AskGorkMode::General);
            LRESULT(0)
        }
        crate::save_login_ui::WM_SAVE_LOGIN_SAVE => {
            app.accept_save_login();
            LRESULT(0)
        }
        crate::save_login_ui::WM_SAVE_LOGIN_NEVER => {
            app.never_save_login();
            LRESULT(0)
        }
        crate::save_login_ui::WM_SAVE_LOGIN_DISMISS => {
            app.dismiss_save_login();
            LRESULT(0)
        }
        crate::ask_gork_http::WM_ASK_GORK_DELTA => {
            let generation = wparam.0 as u64;
            if lparam.0 != 0 {
                let delta = unsafe { *Box::from_raw(lparam.0 as *mut String) };
                app.apply_ask_delta(generation, delta);
            }
            LRESULT(0)
        }
        crate::ask_gork_http::WM_ASK_GORK_DONE => {
            app.finish_ask_stream(wparam.0 as u64);
            LRESULT(0)
        }
        crate::ask_gork_http::WM_ASK_GORK_ERROR => {
            if lparam.0 != 0 {
                let err = unsafe { *Box::from_raw(lparam.0 as *mut String) };
                app.ask_gork.status = err;
                app.ask_gork.streaming = false;
                app.refresh_ask_gork_ui();
            }
            LRESULT(0)
        }
        WM_LIVE_FOLDER_DONE => {
            if lparam.0 != 0 {
                let payload = unsafe { *Box::from_raw(lparam.0 as *mut LiveFolderPayload) };
                app.finish_live_folder_fetch(payload.folder_id, &payload.body);
            }
            LRESULT(0)
        }
        WM_LIVE_FOLDER_ERROR => {
            app.library.status = "Live Folder refresh failed".into();
            app.push_library_state();
            LRESULT(0)
        }
        WM_LITTLE_GORK_PROMOTE => {
            if lparam.0 != 0 {
                let payload = unsafe { *Box::from_raw(lparam.0 as *mut PromotePayload) };
                app.promote_little_gork(&payload.url, &payload.container_id, payload.private_mode);
            }
            LRESULT(0)
        }
        WM_LITTLE_GORK_CLOSED => {
            app.close_little_gork_registry();
            app.little_gork = None;
            LRESULT(0)
        }
        WM_PHASE10_LOGIN => {
            if lparam.0 != 0 {
                let payload = unsafe { *Box::from_raw(lparam.0 as *mut LoginCapturePayload) };
                app.handle_login_message(&payload.origin, &payload.body);
            }
            LRESULT(0)
        }
        WM_PHASE10_SELECTION => {
            if lparam.0 != 0 {
                let selected = unsafe { *Box::from_raw(lparam.0 as *mut String) };
                app.apply_selection_context(selected);
            }
            LRESULT(0)
        }
        WM_PASSWORDS_CLOSED => {
            app.dismiss_passwords();
            LRESULT(0)
        }
        WM_PASSWORDS_COPY_TOTP => {
            app.passwords.selected = wparam.0;
            app.copy_selected_totp();
            LRESULT(0)
        }
        WM_PASSWORDS_AUTOFILL_TOTP => {
            app.passwords.selected = wparam.0;
            app.autofill_selected_totp();
            LRESULT(0)
        }
        WM_PASSWORDS_SELECT => {
            app.select_password_row(wparam.0);
            LRESULT(0)
        }
        WM_PASSWORDS_MOVE => {
            app.move_passwords_selection(wparam.0 != 0);
            LRESULT(0)
        }
        WM_ADBLOCK_UPDATED | WM_SETTINGS_SAVED => {
            app.reload_settings();
            LRESULT(0)
        }
        WM_PASSWORDS_VAULT_CLEARED => {
            app.passwords_vault = None;
            app.dismiss_passwords();
            LRESULT(0)
        }
        WM_CRASH_RESTORE => {
            if let Some(snapshot) = load_session(&app.user_data_dir) {
                app.destroy_all_views();
                snapshot.apply_to(&mut app.session);
                app.activate_current_tab();
            }
            LRESULT(0)
        }
        WM_CRASH_FRESH => {
            clear_session(&app.user_data_dir);
            app.destroy_all_views();
            app.session = BrowserSession::default();
            app.activate_current_tab();
            LRESULT(0)
        }
        WM_CRASH_NEVER => {
            app.settings.never_send_crash_reports = true;
            let _ = app
                .settings
                .save_to_path(&BrowserSettings::settings_path(&app.user_data_dir));
            LRESULT(0)
        }
        WM_GETMINMAXINFO => {
            let info = &mut *(lparam.0 as *mut MINMAXINFO);
            let dpi = GetDpiForWindow(hwnd);
            info.ptMinTrackSize.x = scale(MIN_WINDOW_WIDTH_DIP, dpi);
            info.ptMinTrackSize.y = scale(MIN_WINDOW_HEIGHT_DIP, dpi);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "C" fn on_find_count(user: *mut std::ffi::c_void, count: u32, generation: u32) {
    if user.is_null() {
        return;
    }
    let ctx = &*(user as *const FindCountCtx);
    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
        ctx.hwnd,
        WM_FIND_COUNT,
        WPARAM(count as usize),
        LPARAM(generation as isize),
    );
}

unsafe extern "C" fn on_loading_changed(user: *mut std::ffi::c_void, loading: i32, _progress: f64) {
    if user.is_null() {
        return;
    }
    let ctx = &*(user as *const ViewCallbackCtx);
    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
        ctx.hwnd,
        WM_LOADING_CHANGED,
        WPARAM(loading as usize),
        LPARAM(ctx.tab_id.load(Ordering::SeqCst) as isize),
    );
}

unsafe fn post_nav_text(user: *mut std::ffi::c_void, text: *const std::ffi::c_char, msg: u32) {
    if user.is_null() || text.is_null() {
        return;
    }
    let ctx = &*(user as *const ViewCallbackCtx);
    let copied = std::ffi::CStr::from_ptr(text)
        .to_string_lossy()
        .into_owned();
    if copied.is_empty() {
        return;
    }
    let payload = Box::new(NavTextPayload {
        tab_id: ctx.tab_id.load(Ordering::SeqCst),
        view: ctx.view.load(Ordering::SeqCst),
        text: copied,
    });
    let raw = Box::into_raw(payload);
    if windows::Win32::UI::WindowsAndMessaging::PostMessageW(
        ctx.hwnd,
        msg,
        WPARAM(0),
        LPARAM(raw as isize),
    )
    .is_err()
    {
        drop(Box::from_raw(raw));
    }
}

unsafe extern "C" fn on_url_changed(user: *mut std::ffi::c_void, url: *const std::ffi::c_char) {
    post_nav_text(user, url, WM_URL_CHANGED);
}

unsafe extern "C" fn on_title_changed(user: *mut std::ffi::c_void, title: *const std::ffi::c_char) {
    post_nav_text(user, title, WM_TITLE_CHANGED);
}

unsafe extern "C" fn ignore_js_result(
    _user: *mut std::ffi::c_void,
    _view: *mut std::ffi::c_void,
    _text: *const std::ffi::c_char,
) {
}

unsafe extern "C" fn on_script_message(
    user: *mut std::ffi::c_void,
    _view: *mut std::ffi::c_void,
    _name: *const std::ffi::c_char,
    body: *const std::ffi::c_char,
) {
    let _ = _view;
    if user.is_null() || body.is_null() {
        return;
    }
    let ctx = &*(user as *const Phase10Ctx);
    if _name.is_null() {
        return;
    }
    let origin = std::ffi::CStr::from_ptr(_name)
        .to_string_lossy()
        .into_owned();
    let text = std::ffi::CStr::from_ptr(body)
        .to_string_lossy()
        .into_owned();
    let boxed = Box::into_raw(Box::new(LoginCapturePayload { origin, body: text }));
    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
        ctx.hwnd,
        WM_PHASE10_LOGIN,
        WPARAM(0),
        LPARAM(boxed as isize),
    );
    let _ = _view;
}

unsafe extern "C" fn on_js_selection(
    user: *mut std::ffi::c_void,
    _view: *mut std::ffi::c_void,
    text: *const std::ffi::c_char,
) {
    if user.is_null() {
        return;
    }
    let ctx = Box::from_raw(user as *mut Phase10Ctx);
    let selected = if text.is_null() {
        String::new()
    } else {
        std::ffi::CStr::from_ptr(text)
            .to_string_lossy()
            .into_owned()
    };
    let boxed = Box::into_raw(Box::new(selected));
    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
        ctx.hwnd,
        WM_PHASE10_SELECTION,
        WPARAM(0),
        LPARAM(boxed as isize),
    );
}

unsafe extern "C" fn on_glance_request(
    user: *mut std::ffi::c_void,
    _view: *mut std::ffi::c_void,
    url: *const std::ffi::c_char,
) {
    if user.is_null() || url.is_null() {
        return;
    }
    let ctx = &*(user as *const Phase9Ctx);
    let text = std::ffi::CStr::from_ptr(url).to_string_lossy().into_owned();
    let boxed = Box::into_raw(Box::new(GlanceRequestPayload {
        url: text,
        view: _view as usize,
    }));
    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
        ctx.hwnd,
        WM_GLANCE_REQUEST,
        WPARAM(0),
        LPARAM(boxed as isize),
    );
}

struct SecurityEventPayload {
    kind: i32,
    text: String,
}

unsafe extern "C" fn on_security_event(
    user: *mut std::ffi::c_void,
    _view: *mut std::ffi::c_void,
    kind: i32,
    payload: *const std::ffi::c_char,
) {
    if user.is_null() {
        return;
    }
    let ctx = &*(user as *const Phase10Ctx);
    let text = if payload.is_null() {
        String::new()
    } else {
        std::ffi::CStr::from_ptr(payload)
            .to_string_lossy()
            .into_owned()
    };
    let boxed = Box::into_raw(Box::new(SecurityEventPayload { kind, text }));
    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
        ctx.hwnd,
        WM_SECURITY_EVENT,
        WPARAM(0),
        LPARAM(boxed as isize),
    );
}

unsafe extern "C" fn on_download_event(
    user: *mut std::ffi::c_void,
    download_id: u64,
    state: i32,
    url: *const std::ffi::c_char,
    filename: *const std::ffi::c_char,
    path: *const std::ffi::c_char,
    received: u64,
    total: u64,
) {
    if user.is_null() {
        return;
    }
    let ctx = &*(user as *const Phase9Ctx);
    let read = |ptr: *const std::ffi::c_char| {
        if ptr.is_null() {
            String::new()
        } else {
            std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned()
        }
    };
    let boxed = Box::into_raw(Box::new(DownloadEventPayload {
        id: download_id,
        state,
        url: read(url),
        filename: read(filename),
        path: read(path),
        received,
        total,
    }));
    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
        ctx.hwnd,
        WM_DOWNLOAD_EVENT,
        WPARAM(0),
        LPARAM(boxed as isize),
    );
}

unsafe extern "C" fn on_media_event(
    user: *mut std::ffi::c_void,
    view: *mut std::ffi::c_void,
    audible: i32,
    muted: i32,
) {
    if user.is_null() {
        return;
    }
    let ctx = &*(user as *const Phase9Ctx);
    let boxed = Box::into_raw(Box::new(MediaEventPayload {
        view: view as usize,
        audible,
        muted,
    }));
    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
        ctx.hwnd,
        WM_MEDIA_EVENT,
        WPARAM(0),
        LPARAM(boxed as isize),
    );
}

fn prompt_client_certificate(
    owner: HWND,
    origin: &str,
    certs: &[gork_security::ClientCertInfo],
) -> Option<String> {
    if certs.is_empty() {
        let text: Vec<u16> = format!(
            "{origin} requested a client certificate.\n\nNo matching certificates were found in the Windows Personal store."
        )
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
        let caption: Vec<u16> = "Select a certificate"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                owner,
                windows::core::PCWSTR(text.as_ptr()),
                windows::core::PCWSTR(caption.as_ptr()),
                windows::Win32::UI::WindowsAndMessaging::MB_OK
                    | windows::Win32::UI::WindowsAndMessaging::MB_ICONWARNING,
            );
        }
        return None;
    }

    struct CertDialogState {
        certs: Vec<gork_security::ClientCertInfo>,
        chosen: Option<String>,
        done: bool,
    }

    unsafe extern "system" fn cert_dialog_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let state_ptr =
            windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(hwnd, GWLP_USERDATA)
                as *mut CertDialogState;
        match msg {
            WM_COMMAND => {
                let id = (wparam.0 & 0xffff) as i32;
                if id == 1 {
                    if !state_ptr.is_null() {
                        let list = windows::Win32::UI::WindowsAndMessaging::GetDlgItem(hwnd, 100);
                        if let Ok(list) = list {
                            let index = SendMessageW(list, 0x0188, WPARAM(0), LPARAM(0)).0;
                            if index >= 0 {
                                let state = &mut *state_ptr;
                                if let Some(cert) = state.certs.get(index as usize) {
                                    state.chosen = Some(cert.sha1.clone());
                                }
                            }
                        }
                        (*state_ptr).done = true;
                    }
                    let _ = DestroyWindow(hwnd);
                    return LRESULT(0);
                }
                if id == 2 {
                    if !state_ptr.is_null() {
                        (*state_ptr).done = true;
                    }
                    let _ = DestroyWindow(hwnd);
                    return LRESULT(0);
                }
            }
            WM_CLOSE => {
                if !state_ptr.is_null() {
                    (*state_ptr).done = true;
                }
                let _ = DestroyWindow(hwnd);
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    let class_name: Vec<u16> = "GorkCertPicker"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let title: Vec<u16> = format!("Select a certificate — {origin}")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        let wc = WNDCLASSW {
            lpfnWndProc: Some(cert_dialog_proc),
            hInstance: instance.into(),
            lpszClassName: windows::core::PCWSTR(class_name.as_ptr()),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            windows::core::PCWSTR(class_name.as_ptr()),
            windows::core::PCWSTR(title.as_ptr()),
            WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            520,
            360,
            owner,
            HMENU::default(),
            instance,
            None,
        )
        .ok()?;
        let mut state = CertDialogState {
            certs: certs.to_vec(),
            chosen: None,
            done: false,
        };
        let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
            hwnd,
            GWLP_USERDATA,
            &mut state as *mut CertDialogState as isize,
        );
        let list = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            windows::core::w!("LISTBOX"),
            windows::core::PCWSTR::null(),
            WS_CHILD | WS_VISIBLE | WS_BORDER | WS_VSCROLL | WS_TABSTOP,
            16,
            16,
            472,
            240,
            hwnd,
            crate::winutil::ctrl_id(100),
            instance,
            None,
        )
        .ok()?;
        for cert in certs {
            let badge = if cert.hardware_backed {
                " · Smart Card / Hardware"
            } else {
                ""
            };
            let label = format!(
                "{} — {} — expires {}{badge}",
                cert.subject_cn, cert.issuer_cn, cert.not_after_unix
            );
            let wide: Vec<u16> = label.encode_utf16().chain(std::iter::once(0)).collect();
            let _ = SendMessageW(list, 0x0180, WPARAM(0), LPARAM(wide.as_ptr() as isize));
        }
        let _ = SendMessageW(list, 0x0186, WPARAM(0), LPARAM(0));
        let choose: Vec<u16> = "Choose".encode_utf16().chain(std::iter::once(0)).collect();
        let cancel: Vec<u16> = "Cancel".encode_utf16().chain(std::iter::once(0)).collect();
        let _ = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            windows::core::w!("BUTTON"),
            windows::core::PCWSTR(choose.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            280,
            272,
            100,
            32,
            hwnd,
            crate::winutil::ctrl_id(1),
            instance,
            None,
        );
        let _ = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            windows::core::w!("BUTTON"),
            windows::core::PCWSTR(cancel.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            388,
            272,
            100,
            32,
            hwnd,
            crate::winutil::ctrl_id(2),
            instance,
            None,
        );
        let _ = windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(owner, false);
        let mut msg = MSG::default();
        while !state.done && GetMessageW(&mut msg, HWND::default(), 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(owner, true);
        let _ = SetForegroundWindow(owner);
        state
            .chosen
            .and_then(|thumb| gork_certs::normalize_sha1_thumbprint(&thumb))
    }
}

fn prompt_site_permission(owner: HWND, origin: &str, kind: &str) -> bool {
    let text: Vec<u16> = format!("{origin} wants to use {kind}.\n\nAllow this site?")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let caption: Vec<u16> = "Site permission"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let answer = unsafe {
        windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
            owner,
            windows::core::PCWSTR(text.as_ptr()),
            windows::core::PCWSTR(caption.as_ptr()),
            windows::Win32::UI::WindowsAndMessaging::MB_YESNO
                | windows::Win32::UI::WindowsAndMessaging::MB_ICONQUESTION,
        )
    };
    answer == windows::Win32::UI::WindowsAndMessaging::IDYES
}

fn open_download_path_checked(path: &str, reveal: bool) {
    if !reveal && gork_core_types::is_risky_download(path) {
        let text: Vec<u16> =
            format!("This file can run code on your PC:\n{path}\n\nOpen it anyway?")
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
        let caption: Vec<u16> = "Risky download"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let answer = unsafe {
            windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                HWND::default(),
                windows::core::PCWSTR(text.as_ptr()),
                windows::core::PCWSTR(caption.as_ptr()),
                windows::Win32::UI::WindowsAndMessaging::MB_YESNO
                    | windows::Win32::UI::WindowsAndMessaging::MB_ICONWARNING,
            )
        };
        if answer != windows::Win32::UI::WindowsAndMessaging::IDYES {
            return;
        }
    }
    open_download_path(path, reveal);
}

fn open_download_path(path: &str, reveal: bool) {
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        if reveal {
            let mut cmd: Vec<u16> = format!("/select,\"{path}\"")
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let _ = windows::Win32::UI::Shell::ShellExecuteW(
                HWND::default(),
                windows::core::w!("open"),
                windows::core::w!("explorer.exe"),
                windows::core::PCWSTR(cmd.as_mut_ptr()),
                windows::core::PCWSTR::null(),
                windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
            );
        } else {
            let _ = windows::Win32::UI::Shell::ShellExecuteW(
                HWND::default(),
                windows::core::w!("open"),
                windows::core::PCWSTR(wide.as_ptr()),
                windows::core::PCWSTR::null(),
                windows::core::PCWSTR::null(),
                windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
            );
        }
    }
}

fn default_user_data_dir() -> PathBuf {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("GorkBrowser")
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

unsafe fn passwords_escape_scope(main: HWND, msg: &MSG, app: &App) -> bool {
    let in_tree = |root: HWND, hwnd: HWND| {
        !root.0.is_null() && (hwnd == root || IsChild(root, hwnd).as_bool())
    };
    if in_tree(main, msg.hwnd) {
        return true;
    }
    if let Some(ui) = &app.passwords_ui {
        if in_tree(ui.hwnd(), msg.hwnd) {
            return true;
        }
    }
    let focus = GetFocus();
    if focus.0.is_null() {
        return false;
    }
    if in_tree(main, focus) {
        return true;
    }
    if let Some(ui) = &app.passwords_ui {
        if in_tree(ui.hwnd(), focus) {
            return true;
        }
    }
    false
}

unsafe fn ask_gork_escape_scope(main: HWND, msg: &MSG, app: &App) -> bool {
    let in_tree = |root: HWND, hwnd: HWND| {
        !root.0.is_null() && (hwnd == root || IsChild(root, hwnd).as_bool())
    };
    if in_tree(main, msg.hwnd) {
        return true;
    }
    if let Some(ui) = &app.ask_gork_ui {
        if in_tree(ui.hwnd(), msg.hwnd) {
            return true;
        }
    }
    if let Some(view) = app.grok_view {
        let grok_hwnd = HWND(view.0.as_raw());
        if in_tree(grok_hwnd, msg.hwnd) {
            return true;
        }
    }
    let focus = GetFocus();
    if focus.0.is_null() {
        return false;
    }
    if in_tree(main, focus) {
        return true;
    }
    if let Some(ui) = &app.ask_gork_ui {
        if in_tree(ui.hwnd(), focus) {
            return true;
        }
    }
    if let Some(view) = app.grok_view {
        let grok_hwnd = HWND(view.0.as_raw());
        if in_tree(grok_hwnd, focus) {
            return true;
        }
    }
    false
}

unsafe fn glance_escape_scope(main: HWND, msg: &MSG, app: &App) -> bool {
    let in_tree = |root: HWND, hwnd: HWND| {
        !root.0.is_null() && (hwnd == root || IsChild(root, hwnd).as_bool())
    };
    if in_tree(main, msg.hwnd) {
        return true;
    }
    if let Some(chrome) = &app.glance_chrome {
        if in_tree(chrome.header, msg.hwnd) {
            return true;
        }
    }
    if let Some(view) = app.glance_view {
        let glance_hwnd = HWND(view.0.as_raw());
        if in_tree(glance_hwnd, msg.hwnd) {
            return true;
        }
    }
    let focus = GetFocus();
    if focus.0.is_null() {
        return false;
    }
    if in_tree(main, focus) {
        return true;
    }
    if let Some(chrome) = &app.glance_chrome {
        if in_tree(chrome.header, focus) {
            return true;
        }
    }
    if let Some(view) = app.glance_view {
        let glance_hwnd = HWND(view.0.as_raw());
        if in_tree(glance_hwnd, focus) {
            return true;
        }
    }
    false
}

impl App {
    fn persist_bookmarks_if_allowed(&self) {
        if self.persistence.may_write_bookmarks() {
            let _ = save_bookmarks(&self.user_data_dir, &self.bookmarks);
        }
    }

    fn persist_boosts_if_allowed(&self) {
        if self.persistence.may_write_boosts() {
            let _ = save_boosts(&self.user_data_dir, &self.boosts);
        }
    }

    fn persist_shortcuts_if_allowed(&self) {
        if self.persistence.may_write_shortcuts() {
            let _ = save_shortcuts(&self.user_data_dir, &self.shortcuts);
        }
    }

    fn persist_live_folders_if_allowed(&mut self) {
        self.session.live_folders = self.live_folders.clone();
        if self.persistence.may_write_live_folders() {
            let _ = save_live_folders(&self.user_data_dir, &self.live_folders);
        }
    }

    fn apply_boost_for_tab(&mut self, id: TabId, url: &str) {
        if self.shutdown_done {
            return;
        }
        let Some(boost) = self.boosts.boost_for_page(url).cloned() else {
            return;
        };
        let Some(script) = boost_injection_script(&boost, url) else {
            return;
        };
        self.eval_boost_script(id, &script);
    }

    fn clear_boost_for_tab(&mut self, id: TabId) {
        if self.shutdown_done {
            return;
        }
        self.eval_boost_script(id, boost_clear_script());
    }

    fn eval_boost_script(&mut self, id: TabId, script: &str) {
        let Some(view) = self.views.get(&id).copied() else {
            return;
        };
        if let Some(backend) = &self.backend {
            unsafe {
                let _ = backend.evaluate_javascript_async(
                    view.0,
                    script,
                    Some(ignore_js_result),
                    ptr::null_mut(),
                );
            }
        }
    }

    fn reapply_boosts_for_open_tabs(&mut self) {
        let tabs: Vec<(TabId, String)> = self
            .session
            .tabs
            .iter()
            .map(|tab| (tab.id, tab.url.clone()))
            .collect();
        for (id, url) in tabs {
            if self.boosts.boost_for_page(&url).is_some() {
                self.apply_boost_for_tab(id, &url);
            } else {
                self.clear_boost_for_tab(id);
            }
        }
    }

    fn open_library(&mut self, tab: LibraryTab) {
        self.library.open_tab(tab);
        if self.library_ui.is_none() {
            self.library_ui = LibraryWindow::open(self.hwnd);
            self.attach_library_view();
        }
        self.push_library_state();
    }

    fn attach_library_view(&mut self) {
        let Some(parent) = self.library_ui.as_ref().map(|ui| ui.hwnd()) else {
            return;
        };
        if self.backend.is_none() {
            return;
        }
        self.close_library_view();
        let _ = write_bundled_ui(&self.user_data_dir);
        let url = library_page_url(&self.user_data_dir);
        let ctx = Box::into_raw(Box::new(ViewCallbackCtx {
            hwnd: self.hwnd,
            tab_id: AtomicU64::new(LIBRARY_CALLBACK_TAB_ID),
            view: AtomicUsize::new(0),
        }));
        self.library_ctx = ctx;
        let callbacks = GorkViewCallbacks {
            on_title_changed: Some(on_title_changed),
            on_url_changed: Some(on_url_changed),
            on_loading_changed: Some(on_loading_changed),
            user: ctx as *mut _,
        };
        let created = {
            let backend = self.backend.as_ref().expect("backend");
            unsafe { backend.create_view(parent.0 as *mut _, &url, Some(&callbacks)) }
        };
        if let Ok(view) = created {
            unsafe {
                (*self.library_ctx)
                    .view
                    .store(view.as_raw() as usize, Ordering::SeqCst);
            }
            self.library_view = Some(ViewHandleWrap(view));
            self.layout_modal_view(parent, view);
            self.push_library_state();
        }
    }

    fn close_library_view(&mut self) {
        if let (Some(backend), Some(view)) = (&self.backend, self.library_view.take()) {
            backend.destroy_view(view.0);
        }
        if !self.library_ctx.is_null() {
            unsafe {
                drop(Box::from_raw(self.library_ctx));
            }
            self.library_ctx = ptr::null_mut();
        }
    }

    fn close_library(&mut self) {
        self.close_library_view();
        if let Some(ui) = self.library_ui.take() {
            ui.close();
        }
        self.library.close();
    }

    fn library_password_rows(&mut self) -> Vec<LibraryPasswordRow> {
        if self.passwords_vault.is_none() {
            self.passwords_vault = PasswordVault::open(&self.user_data_dir).ok();
        }
        let Some(vault) = self.passwords_vault.as_ref() else {
            return Vec::new();
        };
        let now = now_secs();
        vault
            .entries()
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                let totp = gork_core_types::totp_now(entry.totp_material(), now);
                LibraryPasswordRow {
                    index,
                    origin: entry.url.clone(),
                    username: entry.username.clone(),
                    totp: totp
                        .as_ref()
                        .map(|code| code.code.clone())
                        .unwrap_or_default(),
                    remaining_secs: totp.map(|code| code.remaining_secs).unwrap_or(0),
                }
            })
            .collect()
    }

    fn push_library_state(&mut self) {
        let Some(view) = self.library_view else {
            return;
        };
        let passwords = self.library_password_rows();
        let extra = serde_json::json!({
            "boosts": self.boosts.items.values().map(|boost| serde_json::json!({
                "origin": boost.origin,
                "enabled": boost.enabled,
                "jsEnabled": boost.js_enabled,
            })).collect::<Vec<_>>(),
            "shortcuts": ShortcutCommand::all().iter().map(|command| serde_json::json!({
                "command": command.as_str(),
                "chord": self.shortcuts.chord_for(*command).map(|chord| chord.label()).unwrap_or_default(),
            })).collect::<Vec<_>>(),
            "conflict": self.library.status,
        });
        let script = library_apply_script(
            &self.library,
            &self.history,
            &self.bookmarks,
            &self.downloads,
            &passwords,
            extra,
            self.theme.dark,
        );
        if let Some(backend) = &self.backend {
            unsafe {
                let _ = backend.evaluate_javascript_async(
                    view.0,
                    &script,
                    Some(ignore_js_result),
                    ptr::null_mut(),
                );
            }
        }
    }

    fn handle_library_action(&mut self, action: &str, pairs: &[(String, String)]) {
        match action {
            "close" => self.close_library(),
            "tab" => {
                self.library.tab = LibraryTab::parse(query_get(pairs, "value"));
                self.push_library_state();
            }
            "search" => {
                self.library.query = query_get(pairs, "q").to_string();
                self.push_library_state();
            }
            "open" => {
                let url = query_get(pairs, "url").to_string();
                self.close_library();
                self.navigate_to(&url);
            }
            "history-delete" => {
                if self.persistence.may_write_history() {
                    self.history.delete_url(query_get(pairs, "url"));
                    let _ = save_history(&self.user_data_dir, &self.history);
                }
                self.push_library_state();
            }
            "history-clear" => {
                if self.persistence.may_write_history() {
                    self.history.clear();
                    let _ = save_history(&self.user_data_dir, &self.history);
                }
                self.push_library_state();
            }
            "bookmark-add" => {
                if self.persistence.may_write_bookmarks() {
                    let folder = query_get(pairs, "folder");
                    self.bookmarks.add_bookmark(
                        query_get(pairs, "url"),
                        query_get(pairs, "title"),
                        if folder.is_empty() {
                            None
                        } else {
                            Some(folder)
                        },
                    );
                    self.persist_bookmarks_if_allowed();
                }
                self.push_library_state();
            }
            "bookmark-edit" => {
                if self.persistence.may_write_bookmarks() {
                    let id = query_get(pairs, "id").parse().unwrap_or(0);
                    let folder = query_get(pairs, "folder");
                    self.bookmarks.edit_bookmark(
                        id,
                        query_get(pairs, "title"),
                        query_get(pairs, "url"),
                        if folder.is_empty() {
                            None
                        } else {
                            Some(folder)
                        },
                    );
                    self.persist_bookmarks_if_allowed();
                }
                self.push_library_state();
            }
            "bookmark-delete" => {
                if self.persistence.may_write_bookmarks() {
                    let id = query_get(pairs, "id").parse().unwrap_or(0);
                    self.bookmarks.delete_bookmark(id);
                    self.persist_bookmarks_if_allowed();
                }
                self.push_library_state();
            }
            "folder-add" => {
                if self.persistence.may_write_bookmarks() {
                    self.bookmarks.add_folder(query_get(pairs, "name"), None);
                    self.persist_bookmarks_if_allowed();
                }
                self.push_library_state();
            }
            "folder-delete" => {
                if self.persistence.may_write_bookmarks() {
                    let id = query_get(pairs, "id").parse().unwrap_or(0);
                    self.bookmarks.delete_folder(id);
                    self.persist_bookmarks_if_allowed();
                }
                self.push_library_state();
            }
            "downloads-clear" => {
                if self.persistence.may_write_downloads() {
                    self.downloads.clear_all();
                    crate::downloads_store::save(&self.user_data_dir, &self.downloads);
                }
                self.push_library_state();
            }
            "download-open" => {
                let id = query_get(pairs, "id").parse().unwrap_or(0);
                if let Some(entry) = self.downloads.entries.iter().find(|item| item.id == id) {
                    open_download_path_checked(&entry.path, false);
                }
            }
            "import-netscape" => self.import_bookmarks_file(true),
            "import-chromium" => self.import_bookmarks_file(false),
            "import-csv" => self.import_password_csv(),
            "little-gork" => {
                self.close_library();
                self.open_little_gork();
            }
            "live-add" => {
                if self.persistence.may_write_live_folders() {
                    self.live_folders
                        .add(query_get(pairs, "name"), query_get(pairs, "url"));
                    self.persist_live_folders_if_allowed();
                }
                self.push_library_state();
            }
            "boost-save" => {
                if self.persistence.may_write_boosts() {
                    let _ = self.boosts.upsert(Boost {
                        origin: query_get(pairs, "origin").to_string(),
                        enabled: query_get(pairs, "enabled") != "0",
                        css: query_get(pairs, "css").to_string(),
                        js: query_get(pairs, "js").to_string(),
                        js_enabled: query_get(pairs, "jsEnabled") == "1",
                    });
                    self.persist_boosts_if_allowed();
                    self.reapply_boosts_for_open_tabs();
                }
                self.push_library_state();
            }
            "boost-toggle" => {
                if self.persistence.may_write_boosts() {
                    self.boosts.set_enabled(
                        query_get(pairs, "origin"),
                        query_get(pairs, "enabled") == "1",
                    );
                    self.persist_boosts_if_allowed();
                    self.reapply_boosts_for_open_tabs();
                }
                self.push_library_state();
            }
            "shortcut-bind" => {
                if let (Some(command), Some(chord)) = (
                    ShortcutCommand::parse(query_get(pairs, "command")),
                    KeyChord::parse(query_get(pairs, "chord")),
                ) {
                    match self.shortcuts.try_bind(command, chord) {
                        Ok(()) => {
                            self.library.status.clear();
                            self.persist_shortcuts_if_allowed();
                            if !self.persistence.private_window {
                                rebuild_accelerators(&self.shortcuts);
                            }
                        }
                        Err(conflict) => {
                            self.library.status =
                                format!("Shortcut conflict with {}", conflict.as_str());
                        }
                    }
                }
                self.push_library_state();
            }
            "shortcuts-reset" => {
                self.shortcuts.reset_to_defaults();
                self.persist_shortcuts_if_allowed();
                if !self.persistence.private_window {
                    rebuild_accelerators(&self.shortcuts);
                }
                self.push_library_state();
            }
            _ => {}
        }
    }

    fn import_bookmarks_file(&mut self, netscape: bool) {
        let hwnd = self
            .library_ui
            .as_ref()
            .map(|ui| ui.hwnd())
            .unwrap_or(self.hwnd);
        let filter = if netscape {
            "HTML files (*.html)\0*.html;*.htm\0All files (*.*)\0*.*\0\0"
        } else {
            "JSON files (*.json)\0*.json\0All files (*.*)\0*.*\0\0"
        };
        let Some(path) = pick_import_file(hwnd, filter) else {
            return;
        };
        if gork_core_types::safe_import_path(&path.to_string_lossy()).is_err() {
            self.library.status = "Unsafe import path".into();
            self.push_library_state();
            return;
        }
        let Ok(meta) = std::fs::metadata(&path) else {
            self.library.status = "Could not read import file".into();
            self.push_library_state();
            return;
        };
        if meta.len() as usize > gork_core_types::IMPORT_MAX_BYTES {
            self.library.status = "Import file is too large".into();
            self.push_library_state();
            return;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            self.library.status = "Import file is not valid UTF-8".into();
            self.push_library_state();
            return;
        };
        let parsed = if netscape {
            parse_netscape_bookmarks(&text)
        } else {
            parse_chromium_bookmarks(&text)
        };
        match parsed {
            Ok(items) => {
                if self.persistence.may_write_bookmarks() {
                    let added = apply_imported_bookmarks(&mut self.bookmarks, &items);
                    self.persist_bookmarks_if_allowed();
                    self.library.status = format!("Imported {added} bookmarks");
                } else {
                    self.library.status = "Private windows do not persist imports".into();
                }
            }
            Err(_) => self.library.status = "Bookmark import failed".into(),
        }
        self.push_library_state();
    }

    fn import_password_csv(&mut self) {
        if self.persistence.private_window {
            self.library.status = "Private windows do not persist imports".into();
            self.push_library_state();
            return;
        }
        let hwnd = self
            .library_ui
            .as_ref()
            .map(|ui| ui.hwnd())
            .unwrap_or(self.hwnd);
        let Some(path) =
            pick_import_file(hwnd, "CSV files (*.csv)\0*.csv\0All files (*.*)\0*.*\0\0")
        else {
            return;
        };
        if gork_core_types::safe_import_path(&path.to_string_lossy()).is_err() {
            self.library.status = "Unsafe import path".into();
            self.push_library_state();
            return;
        }
        let Ok(meta) = std::fs::metadata(&path) else {
            self.library.status = "Could not read import file".into();
            self.push_library_state();
            return;
        };
        if meta.len() as usize > gork_core_types::IMPORT_MAX_BYTES {
            self.library.status = "Import file is too large".into();
            self.push_library_state();
            return;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            self.library.status = "Password CSV is not valid UTF-8".into();
            self.push_library_state();
            return;
        };
        match parse_password_csv(&text) {
            Ok(rows) => {
                if self.passwords_vault.is_none() {
                    self.passwords_vault = PasswordVault::open(&self.user_data_dir).ok();
                }
                if let Some(vault) = self.passwords_vault.as_mut() {
                    let parsed: Vec<(String, String, String)> = rows
                        .into_iter()
                        .map(|row| (row.origin, row.username, row.password))
                        .collect();
                    match vault.import_parsed_logins(&parsed) {
                        Ok(added) => self.library.status = format!("Imported {added} logins"),
                        Err(_) => self.library.status = "Password import failed".into(),
                    }
                }
            }
            Err(_) => self.library.status = "Password CSV import failed".into(),
        }
        self.push_library_state();
    }

    fn refresh_live_folder(&mut self, id: u64) {
        if !gork_core_types::live_folder_refresh_allowed(true) {
            return;
        }
        let Some(url) = self
            .live_folders
            .folders
            .iter()
            .find(|folder| folder.id == id)
            .map(|folder| folder.feed_url.clone())
        else {
            return;
        };
        if let Some(mut fetch) = self.live_fetch.take() {
            fetch.cancel();
        }
        self.live_fetch = Some(LiveFolderFetch::start(self.hwnd, id, url));
    }

    fn finish_live_folder_fetch(&mut self, id: u64, body: &str) {
        let _ = self.live_folders.apply_feed_xml(id, body);
        self.persist_live_folders_if_allowed();
        self.layout_children();
        self.painter.discard();
        self.push_library_state();
    }

    fn open_new_window(&mut self) {
        let mut args = self.args.clone();
        args.private_window = false;
        let user_data_dir = self.user_data_dir.clone();
        unsafe {
            let Ok(hwnd) = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS,
                w!("Gork Browser"),
                MAIN_WINDOW_STYLE,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                DEFAULT_WINDOW_WIDTH_DIP,
                DEFAULT_WINDOW_HEIGHT_DIP,
                HWND::default(),
                HMENU::default(),
                GetModuleHandleW(None).unwrap_or_default(),
                None,
            ) else {
                return;
            };
            let mut app = match App::new(hwnd, args, user_data_dir) {
                Ok(app) => app,
                Err(_) => {
                    let _ = DestroyWindow(hwnd);
                    return;
                }
            };
            app.window_id = WINDOW_REGISTRY.with(|registry| {
                registry
                    .borrow_mut()
                    .open(WindowKind::Main, false, "personal")
            });
            let raw = Box::into_raw(Box::new(app));
            set_app(hwnd, raw);
            register_browser_window(hwnd, raw);
            if let Some(app) = app_mut(hwnd) {
                let _ = app.bootstrap();
            }
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        }
    }

    fn open_little_gork(&mut self) {
        let url = self
            .session
            .active_tab()
            .map(|tab| tab.url.clone())
            .unwrap_or_else(|| "about:blank".into());
        let container = self
            .session
            .active_tab()
            .map(|tab| tab.container_id.clone())
            .unwrap_or_else(|| "personal".into());
        self.close_little_gork_registry();
        self.little_gork =
            LittleGorkWindow::open(self.hwnd, &url, &container, self.persistence.private_window);
        if self.little_gork.is_some() {
            self.little_gork_id = Some(WINDOW_REGISTRY.with(|registry| {
                registry.borrow_mut().open(
                    WindowKind::LittleGork,
                    self.persistence.private_window,
                    &container,
                )
            }));
        }
    }

    fn close_little_gork_registry(&mut self) {
        if let Some(id) = self.little_gork_id.take() {
            WINDOW_REGISTRY.with(|registry| {
                registry.borrow_mut().close(id);
            });
        }
    }

    fn promote_little_gork(&mut self, url: &str, container_id: &str, private_mode: bool) {
        if private_mode != self.persistence.private_window {
            return;
        }
        self.session.open_tab_in_container(url, container_id);
        self.activate_current_tab();
        self.close_little_gork_registry();
        self.little_gork = None;
    }
}

fn register_browser_window(hwnd: HWND, app: *mut App) {
    BROWSER_WINDOWS.with(|windows| {
        windows.borrow_mut().push((hwnd.0 as isize, app));
    });
}

fn unregister_browser_window(hwnd: HWND) {
    BROWSER_WINDOWS.with(|windows| {
        windows
            .borrow_mut()
            .retain(|(bits, _)| *bits != hwnd.0 as isize);
    });
}

fn browser_hwnd_for_message(msg: &MSG) -> Option<HWND> {
    BROWSER_WINDOWS.with(|windows| {
        let windows = windows.borrow();
        for (bits, _) in windows.iter() {
            let hwnd = HWND(*bits as *mut _);
            unsafe {
                if msg.hwnd == hwnd || IsChild(hwnd, msg.hwnd).as_bool() {
                    return Some(hwnd);
                }
            }
        }
        let focus = unsafe { GetFocus() };
        for (bits, _) in windows.iter() {
            let hwnd = HWND(*bits as *mut _);
            unsafe {
                if focus == hwnd || (!focus.0.is_null() && IsChild(hwnd, focus).as_bool()) {
                    return Some(hwnd);
                }
            }
        }
        windows.last().map(|(bits, _)| HWND(*bits as *mut _))
    })
}

fn rebuild_accelerators(store: &ShortcutStore) {
    CURRENT_SHORTCUTS.with(|slot| *slot.borrow_mut() = store.clone());
    ACCEL_TABLE.with(|slot| {
        let current = *slot.borrow();
        if !current.0.is_null() {
            unsafe {
                let _ = DestroyAcceleratorTable(current);
            }
        }
        *slot.borrow_mut() = unsafe { create_accelerators() };
    });
}

unsafe fn set_app(hwnd: HWND, app: *mut App) {
    windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(hwnd, GWLP_USERDATA, app as isize);
}

unsafe fn app_mut(hwnd: HWND) -> Option<&'static mut App> {
    let ptr =
        windows::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}

#[allow(dead_code)]
fn _keep_ptr() {
    let _ = ptr::null::<u8>();
}
