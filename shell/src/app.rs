use std::env;
use std::path::PathBuf;
use std::ptr;

use gork_backend::{
    default_backend_candidates, Backend, BackendConfig, BackendLibrary, ViewHandle,
};
use gork_backend_sys::GorkViewRect;
use gork_core_types::layout::{
    TabLayout, WindowMetrics, DEFAULT_WINDOW_HEIGHT_DIP, DEFAULT_WINDOW_WIDTH_DIP,
};
use gork_core_types::uia::{control_id, AutomationId};
use gork_core_types::{parse_cli, resolve_omnibar, BrowserSession, CliArgs};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, PAINTSTRUCT};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VIRTUAL_KEY, VK_B, VK_CONTROL, VK_F, VK_L, VK_SHIFT, VK_T, VK_TAB, VK_V, VK_W,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW,
    GetWindowTextLengthW, GetWindowTextW, LoadCursorW, PostQuitMessage, RegisterClassW,
    SetWindowTextW, ShowWindow, TranslateMessage, CREATESTRUCTW, CS_HREDRAW, CS_VREDRAW,
    CW_USEDEFAULT, GWLP_USERDATA, HMENU, IDC_ARROW, MSG, SW_SHOW, WINDOW_EX_STYLE, WM_CLOSE,
    WM_DESTROY, WM_DPICHANGED, WM_GETOBJECT, WM_KEYDOWN, WM_NCCALCSIZE, WM_NCCREATE, WM_NCHITTEST,
    WM_PAINT, WM_SETTINGCHANGE, WM_SIZE, WNDCLASSW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

use crate::chrome::ChromePainter;
use crate::crash_ui::{
    clear_crash_marker, previous_session_crashed, show_banner, write_crash_marker,
};
use crate::feedback_ui::FeedbackModal;
use crate::theme::Theme;
use crate::titlebar::{apply_backdrop, handle_nccalcsize, hit_test, scale};
use crate::uia::handle_getobject;

const CLASS: PCWSTR = w!("GorkBrowserWindow");

struct App {
    hwnd: HWND,
    args: CliArgs,
    session: BrowserSession,
    theme: Theme,
    painter: ChromePainter,
    omnibar: HWND,
    vertical_strip: HWND,
    horizontal_strip: HWND,
    backend_lib: Option<BackendLibrary>,
    backend: Option<Backend>,
    view: Option<ViewHandle>,
    user_data_dir: PathBuf,
    feedback: Option<FeedbackModal>,
}

pub fn run() -> windows::core::Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    let args = parse_cli(env::args().skip(1)).unwrap_or_else(|err| {
        eprintln!("{err}");
        std::process::exit(2);
    });

    if args.qa_crash_ui {
        std::process::abort();
    }

    let user_data_dir = args
        .user_data_dir
        .clone()
        .unwrap_or_else(default_user_data_dir);
    let _ = std::fs::create_dir_all(&user_data_dir);

    unsafe {
        register_class()?;
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS,
            w!("Gork Browser"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            DEFAULT_WINDOW_WIDTH_DIP,
            DEFAULT_WINDOW_HEIGHT_DIP,
            HWND::default(),
            HMENU::default(),
            GetModuleHandleW(None)?,
            Some(&args as *const CliArgs as *const _),
        )?;

        let app = Box::new(App::new(hwnd, args, user_data_dir)?);
        let raw = Box::into_raw(app);
        set_app(hwnd, raw);
        if let Some(app) = app_mut(hwnd) {
            app.bootstrap()?;
        }

        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        set_app(hwnd, std::ptr::null_mut());
        drop(Box::from_raw(raw));
    }
    Ok(())
}

impl App {
    fn new(hwnd: HWND, args: CliArgs, user_data_dir: PathBuf) -> windows::core::Result<Self> {
        let mut session = BrowserSession::default();
        if let Some(url) = &args.url {
            if let Some(tab) = session.active_tab_mut() {
                tab.url = url.clone();
                tab.title = url.clone();
            }
        }
        Ok(Self {
            hwnd,
            args,
            session,
            theme: Theme::system(),
            painter: ChromePainter::new()?,
            omnibar: HWND::default(),
            vertical_strip: HWND::default(),
            horizontal_strip: HWND::default(),
            backend_lib: None,
            backend: None,
            view: None,
            user_data_dir,
            feedback: None,
        })
    }

    fn bootstrap(&mut self) -> windows::core::Result<()> {
        apply_backdrop(self.hwnd, self.theme.dark);
        self.create_chrome_children()?;
        self.load_backend();
        self.sync_omnibar();
        self.layout_children();
        if previous_session_crashed(&self.user_data_dir) && !self.args.qa_mode {
            let _ = show_banner(self.hwnd);
        }
        write_crash_marker(&self.user_data_dir);
        Ok(())
    }

    fn create_chrome_children(&mut self) -> windows::core::Result<()> {
        unsafe {
            self.omnibar = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("EDIT"),
                w!(""),
                crate::winutil::child_style(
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
            self.vertical_strip = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("VerticalTabStrip"),
                windows::Win32::UI::WindowsAndMessaging::WS_CHILD | WS_VISIBLE,
                0,
                44,
                220,
                400,
                self.hwnd,
                crate::winutil::ctrl_id(control_id::VERTICAL_TAB_STRIP),
                None,
                None,
            )?;
            self.horizontal_strip = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("HorizontalTabStrip"),
                windows::Win32::UI::WindowsAndMessaging::WS_CHILD,
                0,
                0,
                400,
                36,
                self.hwnd,
                crate::winutil::ctrl_id(control_id::HORIZONTAL_TAB_STRIP),
                None,
                None,
            )?;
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
                match lib.create(&config) {
                    Ok(backend) => {
                        let url = self
                            .session
                            .active_tab()
                            .map(|t| t.url.clone())
                            .unwrap_or_else(|| "about:blank".into());
                        match unsafe { backend.create_view(self.hwnd.0 as *mut _, &url, None) } {
                            Ok(view) => {
                                self.view = Some(view);
                                self.backend = Some(backend);
                            }
                            Err(err) => self.report_backend_error(&err.to_string()),
                        }
                    }
                    Err(err) => self.report_backend_error(&err.to_string()),
                }
                self.backend_lib = Some(lib);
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

    fn layout_children(&mut self) {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) };
        let mut client = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut client);
        }
        let metrics = WindowMetrics {
            width_dip: ((client.right as i64 * 96) / dpi.max(1) as i64) as i32,
            height_dip: ((client.bottom as i64 * 96) / dpi.max(1) as i64) as i32,
        };
        let omni = self.session.chrome.omnibar_rect(metrics);
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::MoveWindow(
                self.omnibar,
                scale(omni.x, dpi),
                scale(omni.y, dpi),
                scale(omni.width, dpi),
                scale(omni.height, dpi),
                true,
            );
            let vertical = self.session.chrome.tab_layout == TabLayout::Vertical;
            let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
                self.vertical_strip,
                if vertical {
                    windows::Win32::UI::WindowsAndMessaging::SW_SHOW
                } else {
                    windows::Win32::UI::WindowsAndMessaging::SW_HIDE
                },
            );
            let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
                self.horizontal_strip,
                if vertical {
                    windows::Win32::UI::WindowsAndMessaging::SW_HIDE
                } else {
                    windows::Win32::UI::WindowsAndMessaging::SW_SHOW
                },
            );
            let sidebar = scale(self.session.chrome.sidebar_width(), dpi);
            let _ = windows::Win32::UI::WindowsAndMessaging::MoveWindow(
                self.vertical_strip,
                0,
                scale(44, dpi),
                sidebar,
                client.bottom - scale(44, dpi),
                true,
            );
            let _ = windows::Win32::UI::WindowsAndMessaging::MoveWindow(
                self.horizontal_strip,
                0,
                0,
                client.right,
                scale(36, dpi),
                true,
            );
        }
        if let (Some(backend), Some(view)) = (&self.backend, self.view) {
            let content = self.session.chrome.web_content_rect(metrics);
            backend.resize_view(
                view,
                GorkViewRect {
                    x: scale(content.x, dpi),
                    y: scale(content.y, dpi),
                    width: scale(content.width, dpi),
                    height: scale(content.height, dpi),
                },
            );
        }
    }

    fn sync_omnibar(&self) {
        if let Some(tab) = self.session.active_tab() {
            let wide: Vec<u16> = tab.url.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe {
                let _ = SetWindowTextW(self.omnibar, PCWSTR(wide.as_ptr()));
            }
        }
    }

    fn navigate_from_omnibar(&mut self) {
        let text = read_hwnd_text(self.omnibar);
        if let Some(url) = resolve_omnibar(&text).target_url() {
            if let Some(tab) = self.session.active_tab_mut() {
                tab.url = url.to_string();
                tab.title = url.to_string();
            }
            if let (Some(backend), Some(view)) = (&self.backend, self.view) {
                let _ = backend.load_url(view, url);
            }
            self.sync_omnibar();
        }
    }

    fn handle_shortcut(&mut self, vk: VIRTUAL_KEY) -> bool {
        let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
        let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
        if !ctrl {
            return false;
        }
        match vk {
            VK_L => {
                unsafe {
                    let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(self.omnibar);
                }
                true
            }
            VK_T => {
                self.session.open_tab("about:blank");
                self.sync_omnibar();
                true
            }
            VK_W => {
                if let Some(id) = self.session.active {
                    self.session.close_tab(id);
                    self.sync_omnibar();
                }
                true
            }
            VK_TAB => {
                self.session.cycle(if shift { -1 } else { 1 });
                self.sync_omnibar();
                true
            }
            VK_B if !shift => {
                self.session.toggle_sidebar();
                self.layout_children();
                true
            }
            VK_V if shift => {
                self.session.toggle_tab_layout();
                self.layout_children();
                true
            }
            VK_F if shift => {
                let url = self
                    .session
                    .active_tab()
                    .map(|t| t.url.clone())
                    .unwrap_or_default();
                self.feedback = FeedbackModal::open(
                    self.hwnd,
                    &url,
                    self.args.feedback_endpoint.clone(),
                    self.args.qa_mode,
                );
                true
            }
            _ => false,
        }
    }

    fn paint(&mut self) {
        let text = read_hwnd_text(self.omnibar);
        let _ = self
            .painter
            .paint(self.hwnd, &self.session, &self.theme, &text, false);
    }
}

unsafe fn register_class() -> windows::core::Result<()> {
    let class = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wndproc),
        hInstance: GetModuleHandleW(None)?.into(),
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        lpszClassName: CLASS,
        ..Default::default()
    };
    if RegisterClassW(&class) == 0 {
        return Err(windows::core::Error::from_win32());
    }
    Ok(())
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
    if msg == WM_NCHITTEST {
        return hit_test(hwnd, lparam, 44);
    }

    // DestroyWindow re-enters this proc with WM_DESTROY. Handle close/destroy
    // before borrowing App so the close path cannot use a dropped pointer.
    if msg == WM_CLOSE {
        if let Some(app) = app_mut(hwnd) {
            clear_crash_marker(&app.user_data_dir);
            app.painter.discard();
            // Backend DLL unload during window teardown has been faulting the
            // process. Leak the loaded modules until process exit reclaims them.
            if let Some(backend) = app.backend.take() {
                std::mem::forget(backend);
            }
            if let Some(lib) = app.backend_lib.take() {
                std::mem::forget(lib);
            }
        }
        std::process::exit(0);
    }
    if msg == WM_DESTROY {
        if let Some(app) = app_mut(hwnd) {
            app.painter.discard();
            app.view = None;
        }
        // Drop App after the message loop. Destroying D2D/COM/DLL state inside
        // this callback can raise STATUS_FATAL_USER_CALLBACK_EXCEPTION.
        PostQuitMessage(0);
        return LRESULT(0);
    }

    let Some(app) = app_mut(hwnd) else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };

    match msg {
        WM_GETOBJECT => {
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
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let _ = BeginPaint(hwnd, &mut ps);
            app.paint();
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_SIZE | WM_DPICHANGED => {
            app.painter.discard();
            app.layout_children();
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            app.theme = Theme::system();
            apply_backdrop(hwnd, app.theme.dark);
            app.painter.discard();
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if app.handle_shortcut(VIRTUAL_KEY(wparam.0 as u16)) {
                LRESULT(0)
            } else if wparam.0 as u16 == 0x0D {
                app.navigate_from_omnibar();
                LRESULT(0)
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn default_user_data_dir() -> PathBuf {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("GorkBrowser")
}

fn read_hwnd_text(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        let mut buf = vec![0u16; (len + 1) as usize];
        let read = GetWindowTextW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..read as usize])
    }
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
