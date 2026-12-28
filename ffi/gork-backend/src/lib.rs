use std::ffi::{CStr, CString};
use std::path::{Path, PathBuf};
use std::ptr;

use gork_backend_sys::*;
use libloading::Library;
use thiserror::Error;

/// Opaque view handle returned by the backend. On Windows this is the WebKit child HWND.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewHandle(GorkHwnd);

impl ViewHandle {
    pub fn as_raw(self) -> GorkHwnd {
        self.0
    }
}

#[derive(Debug, Error)]
pub enum BackendError {
    #[error("gork_backend.dll was not found next to the shell or in {0}")]
    NotFound(String),
    #[error("failed to load {path}: {source}")]
    Load {
        path: String,
        #[source]
        source: libloading::Error,
    },
    #[error("missing export {0}")]
    MissingExport(&'static str),
    #[error("backend ABI {found} does not match shell ABI {expected}")]
    AbiMismatch { found: u32, expected: u32 },
    #[error("backend create failed")]
    CreateFailed,
    #[error("invalid string")]
    InvalidString,
}

pub struct BackendLibrary {
    _lib: Library,
    /// Heap-stable so `Backend` can keep a pointer here after this library moves.
    api: Box<Api>,
}

struct Api {
    abi_version: FnAbiVersion,
    version: FnVersion,
    webkit_version: FnVersion,
    create: FnCreate,
    destroy: FnDestroy,
    create_view: FnCreateView,
    destroy_view: FnDestroyView,
    resize_view: FnResizeView,
    load_url: FnLoadUrl,
    go_back: FnViewCmd,
    go_forward: FnViewCmd,
    reload: FnReload,
    stop: FnViewCmd,
    sleep_view: FnViewCmd,
    #[allow(dead_code)]
    wake_view: FnViewCmd,
    view_is_sleeping: FnViewFlag,
    view_is_loading: FnViewFlag,
    wake_view_hwnd: FnWakeHwnd,
    live_view: FnLiveView,
    set_view_focused: FnSetFocused,
    set_idle_threshold_ms: FnSetIdle,
    write_minidump: FnWriteMinidump,
    tick_idle: FnTickIdle,
    set_adblock_enabled: FnSetAdblockEnabled,
    adblock_enabled: FnAdblockEnabled,
    set_adblock_domains: FnSetAdblockDomains,
    url_is_blocked: FnUrlBlocked,
    extract_page_context: FnExtractPageContext,
    autofill_credentials: FnAutofillCredentials,
    present_view: FnPresentView,
    set_page_zoom: FnSetPageZoom,
    get_page_zoom: FnGetPageZoom,
    find_in_page: FnFindInPage,
    find_match_count: FnFindMatchCount,
    hide_find_ui: FnHideFindUi,
    set_find_count_callback: Option<FnSetFindCountCallback>,
    set_glance_callback: Option<FnSetGlanceCallback>,
    set_download_callback: Option<FnSetDownloadCallback>,
    set_media_callback: Option<FnSetMediaCallback>,
    cancel_download: Option<FnCancelDownload>,
    set_view_muted: Option<FnSetViewMuted>,
    view_is_muted: Option<FnViewMediaFlag>,
    view_is_audible: Option<FnViewMediaFlag>,
    media_play_pause: Option<FnViewMediaFlag>,
    refresh_media_state: Option<FnViewMediaFlag>,
    create_view_ex: Option<FnCreateViewEx>,
    set_private_mode: Option<FnSetPrivateMode>,
    evaluate_javascript_async: Option<FnEvaluateJavascriptAsync>,
    set_script_message_callback: Option<FnSetScriptMessageCallback>,
    set_login_capture_enabled: Option<FnSetLoginCapture>,
    autofill_totp: Option<FnAutofillTotp>,
    set_security_callback: Option<FnSetSecurityCallback>,
    set_security_flags: Option<FnSetSecurityFlags>,
    security_respond: Option<FnSecurityRespond>,
    load_html: Option<FnLoadHtml>,
    allow_http_host: Option<FnAllowHttpHost>,
    clear_http_hosts: Option<FnClearHttpHosts>,
    set_adblock_shield_mode: Option<FnSetAdblockShieldMode>,
    adblock_shield_mode: Option<FnAdblockShieldMode>,
    set_content_blocker_json: Option<FnSetContentBlockerJson>,
    set_view_adblock: Option<FnSetViewAdblock>,
    view_blocked_count: Option<FnViewBlockedCount>,
    view_blocked_domains: Option<FnViewBlockedDomains>,
    rewrite_adblock_url: Option<FnRewriteAdblockUrl>,
    reset_view_adblock_stats: Option<FnResetViewAdblockStats>,
}

pub struct Backend {
    api: *const Api,
    raw: *mut GorkBackend,
}

pub struct BackendConfig {
    pub user_data_dir: Option<PathBuf>,
    pub crash_dump_dir: Option<PathBuf>,
    pub qa_mode: bool,
    pub initial_url: Option<String>,
}

impl BackendLibrary {
    pub fn load_from_candidates(candidates: &[PathBuf]) -> Result<Self, BackendError> {
        let mut last_err = None;
        for path in candidates {
            if path.exists() {
                return Self::load(path);
            }
            last_err = Some(path.display().to_string());
        }
        Err(BackendError::NotFound(
            last_err.unwrap_or_else(|| "no candidates".into()),
        ))
    }

    pub fn load(path: &Path) -> Result<Self, BackendError> {
        let lib = unsafe { Library::new(path) }.map_err(|source| BackendError::Load {
            path: path.display().to_string(),
            source,
        })?;
        let api = Box::new(unsafe { Api::from_library(&lib)? });
        let found = unsafe { (api.abi_version)() };
        if found != GORK_BACKEND_ABI_VERSION {
            return Err(BackendError::AbiMismatch {
                found,
                expected: GORK_BACKEND_ABI_VERSION,
            });
        }
        Ok(Self { _lib: lib, api })
    }

    pub fn version(&self) -> String {
        unsafe { cstr_to_string((self.api.version)()) }
    }

    pub fn webkit_version(&self) -> String {
        unsafe { cstr_to_string((self.api.webkit_version)()) }
    }

    pub fn create(&self, config: &BackendConfig) -> Result<Backend, BackendError> {
        let user_data =
            optional_cstring(config.user_data_dir.as_ref().map(|p| p.to_string_lossy()))?;
        let crash_dir =
            optional_cstring(config.crash_dump_dir.as_ref().map(|p| p.to_string_lossy()))?;
        let initial = optional_cstring(config.initial_url.as_ref().map(|s| s.into()))?;
        let raw_config = GorkBackendConfig {
            abi_version: GORK_BACKEND_ABI_VERSION,
            user_data_dir: user_data
                .as_ref()
                .map(|s| s.as_ptr())
                .unwrap_or(ptr::null()),
            crash_dump_dir: crash_dir
                .as_ref()
                .map(|s| s.as_ptr())
                .unwrap_or(ptr::null()),
            qa_mode: i32::from(config.qa_mode),
            initial_url: initial.as_ref().map(|s| s.as_ptr()).unwrap_or(ptr::null()),
        };
        let raw = unsafe { (self.api.create)(&raw_config) };
        if raw.is_null() {
            return Err(BackendError::CreateFailed);
        }
        Ok(Backend {
            api: self.api.as_ref(),
            raw,
        })
    }

    pub fn write_minidump(&self, dump_dir: &Path, qa_mode: bool) -> Result<(), BackendError> {
        let dir = CString::new(dump_dir.to_string_lossy().as_bytes())
            .map_err(|_| BackendError::InvalidString)?;
        let ok = unsafe { (self.api.write_minidump)(dir.as_ptr(), i32::from(qa_mode)) };
        if ok == 0 {
            return Err(BackendError::CreateFailed);
        }
        Ok(())
    }
}

impl Api {
    unsafe fn from_library(lib: &Library) -> Result<Self, BackendError> {
        Ok(Self {
            abi_version: *load(lib, b"gork_backend_abi_version\0")?,
            version: *load(lib, b"gork_backend_version\0")?,
            webkit_version: *load(lib, b"gork_backend_webkit_version\0")?,
            create: *load(lib, b"gork_backend_create\0")?,
            destroy: *load(lib, b"gork_backend_destroy\0")?,
            create_view: *load(lib, b"gork_backend_create_view\0")?,
            destroy_view: *load(lib, b"gork_backend_destroy_view\0")?,
            resize_view: *load(lib, b"gork_backend_resize_view\0")?,
            load_url: *load(lib, b"gork_backend_load_url\0")?,
            go_back: *load(lib, b"gork_backend_go_back\0")?,
            go_forward: *load(lib, b"gork_backend_go_forward\0")?,
            reload: *load(lib, b"gork_backend_reload\0")?,
            stop: *load(lib, b"gork_backend_stop\0")?,
            sleep_view: *load(lib, b"gork_backend_sleep_view\0")?,
            wake_view: *load(lib, b"gork_backend_wake_view\0")?,
            view_is_sleeping: *load(lib, b"gork_backend_view_is_sleeping\0")?,
            view_is_loading: *load(lib, b"gork_backend_view_is_loading\0")?,
            wake_view_hwnd: *load(lib, b"gork_backend_wake_view_hwnd\0")?,
            live_view: *load(lib, b"gork_backend_live_view\0")?,
            set_view_focused: *load(lib, b"gork_backend_set_view_focused\0")?,
            set_idle_threshold_ms: *load(lib, b"gork_backend_set_idle_threshold_ms\0")?,
            write_minidump: *load(lib, b"gork_backend_write_minidump\0")?,
            tick_idle: *load(lib, b"gork_backend_tick_idle\0")?,
            set_adblock_enabled: *load(lib, b"gork_backend_set_adblock_enabled\0")?,
            adblock_enabled: *load(lib, b"gork_backend_adblock_enabled\0")?,
            set_adblock_domains: *load(lib, b"gork_backend_set_adblock_domains\0")?,
            url_is_blocked: *load(lib, b"gork_backend_url_is_blocked\0")?,
            extract_page_context: *load(lib, b"gork_extract_page_context\0")?,
            autofill_credentials: *load(lib, b"gork_autofill_credentials\0")?,
            present_view: *load(lib, b"gork_backend_present_view\0")?,
            set_page_zoom: *load(lib, b"gork_backend_set_page_zoom\0")?,
            get_page_zoom: *load(lib, b"gork_backend_get_page_zoom\0")?,
            find_in_page: *load(lib, b"gork_backend_find_in_page\0")?,
            find_match_count: *load(lib, b"gork_backend_find_match_count\0")?,
            hide_find_ui: *load(lib, b"gork_backend_hide_find_ui\0")?,
            set_find_count_callback: lib
                .get(b"gork_backend_set_find_count_callback\0")
                .ok()
                .map(|sym| *sym),
            set_glance_callback: lib
                .get(b"gork_backend_set_glance_callback\0")
                .ok()
                .map(|sym| *sym),
            set_download_callback: lib
                .get(b"gork_backend_set_download_callback\0")
                .ok()
                .map(|sym| *sym),
            set_media_callback: lib
                .get(b"gork_backend_set_media_callback\0")
                .ok()
                .map(|sym| *sym),
            cancel_download: lib
                .get(b"gork_backend_cancel_download\0")
                .ok()
                .map(|sym| *sym),
            set_view_muted: lib
                .get(b"gork_backend_set_view_muted\0")
                .ok()
                .map(|sym| *sym),
            view_is_muted: lib
                .get(b"gork_backend_view_is_muted\0")
                .ok()
                .map(|sym| *sym),
            view_is_audible: lib
                .get(b"gork_backend_view_is_audible\0")
                .ok()
                .map(|sym| *sym),
            media_play_pause: lib
                .get(b"gork_backend_media_play_pause\0")
                .ok()
                .map(|sym| *sym),
            refresh_media_state: lib
                .get(b"gork_backend_refresh_media_state\0")
                .ok()
                .map(|sym| *sym),
            create_view_ex: lib
                .get(b"gork_backend_create_view_ex\0")
                .ok()
                .map(|sym| *sym),
            set_private_mode: lib
                .get(b"gork_backend_set_private_mode\0")
                .ok()
                .map(|sym| *sym),
            evaluate_javascript_async: lib
                .get(b"gork_backend_evaluate_javascript_async\0")
                .ok()
                .map(|sym| *sym),
            set_script_message_callback: lib
                .get(b"gork_backend_set_script_message_callback\0")
                .ok()
                .map(|sym| *sym),
            set_login_capture_enabled: lib
                .get(b"gork_backend_set_login_capture_enabled\0")
                .ok()
                .map(|sym| *sym),
            autofill_totp: lib
                .get(b"gork_backend_autofill_totp\0")
                .ok()
                .map(|sym| *sym),
            set_security_callback: lib
                .get(b"gork_backend_set_security_callback\0")
                .ok()
                .map(|sym| *sym),
            set_security_flags: lib
                .get(b"gork_backend_set_security_flags\0")
                .ok()
                .map(|sym| *sym),
            security_respond: lib
                .get(b"gork_backend_security_respond\0")
                .ok()
                .map(|sym| *sym),
            load_html: lib.get(b"gork_backend_load_html\0").ok().map(|sym| *sym),
            allow_http_host: lib
                .get(b"gork_backend_allow_http_host\0")
                .ok()
                .map(|sym| *sym),
            clear_http_hosts: lib
                .get(b"gork_backend_clear_http_hosts\0")
                .ok()
                .map(|sym| *sym),
            set_adblock_shield_mode: lib
                .get(b"gork_backend_set_adblock_shield_mode\0")
                .ok()
                .map(|sym| *sym),
            adblock_shield_mode: lib
                .get(b"gork_backend_adblock_shield_mode\0")
                .ok()
                .map(|sym| *sym),
            set_content_blocker_json: lib
                .get(b"gork_backend_set_content_blocker_json\0")
                .ok()
                .map(|sym| *sym),
            set_view_adblock: lib
                .get(b"gork_backend_set_view_adblock\0")
                .ok()
                .map(|sym| *sym),
            view_blocked_count: lib
                .get(b"gork_backend_view_blocked_count\0")
                .ok()
                .map(|sym| *sym),
            view_blocked_domains: lib
                .get(b"gork_backend_view_blocked_domains\0")
                .ok()
                .map(|sym| *sym),
            rewrite_adblock_url: lib
                .get(b"gork_backend_rewrite_adblock_url\0")
                .ok()
                .map(|sym| *sym),
            reset_view_adblock_stats: lib
                .get(b"gork_backend_reset_view_adblock_stats\0")
                .ok()
                .map(|sym| *sym),
        })
    }
}

unsafe fn load<'a, T>(
    lib: &'a Library,
    name: &'static [u8],
) -> Result<libloading::Symbol<'a, T>, BackendError> {
    lib.get(name).map_err(|_| {
        BackendError::MissingExport(
            std::str::from_utf8(&name[..name.len() - 1]).unwrap_or("export"),
        )
    })
}

impl Backend {
    fn api(&self) -> &Api {
        unsafe { &*self.api }
    }

    /// # Safety
    /// `parent` must be a live parent window handle, or null on non-Windows hosts.
    pub unsafe fn create_view(
        &self,
        parent: GorkHwnd,
        url: &str,
        callbacks: Option<&GorkViewCallbacks>,
    ) -> Result<ViewHandle, BackendError> {
        let url = CString::new(url).map_err(|_| BackendError::InvalidString)?;
        let cb = callbacks
            .map(|c| c as *const GorkViewCallbacks)
            .unwrap_or(ptr::null());
        let hwnd = (self.api().create_view)(self.raw, parent, url.as_ptr(), cb);
        if hwnd.is_null() {
            return Err(BackendError::CreateFailed);
        }
        Ok(ViewHandle(hwnd))
    }

    /// # Safety
    /// `parent` must be a live parent window handle, or null on non-Windows hosts.
    pub unsafe fn create_view_ex(
        &self,
        parent: GorkHwnd,
        url: &str,
        callbacks: Option<&GorkViewCallbacks>,
        container_id: &str,
        private_mode: bool,
    ) -> Result<ViewHandle, BackendError> {
        if let Some(create_ex) = self.api().create_view_ex {
            let url = CString::new(url).map_err(|_| BackendError::InvalidString)?;
            let container = CString::new(container_id).map_err(|_| BackendError::InvalidString)?;
            let cb = callbacks
                .map(|c| c as *const GorkViewCallbacks)
                .unwrap_or(ptr::null());
            let hwnd = create_ex(
                self.raw,
                parent,
                url.as_ptr(),
                cb,
                container.as_ptr(),
                i32::from(private_mode),
            );
            if hwnd.is_null() {
                return Err(BackendError::CreateFailed);
            }
            return Ok(ViewHandle(hwnd));
        }
        unsafe { self.create_view(parent, url, callbacks) }
    }

    pub fn set_private_mode(&self, private_mode: bool) {
        if let Some(set) = self.api().set_private_mode {
            unsafe { set(self.raw, i32::from(private_mode)) }
        }
    }

    /// # Safety
    /// `user` must remain valid until the callback fires or the backend is destroyed.
    pub unsafe fn evaluate_javascript_async(
        &self,
        view: ViewHandle,
        script: &str,
        callback: Option<gork_backend_sys::GorkJsResultFn>,
        user: *mut std::ffi::c_void,
    ) -> bool {
        let Some(eval) = self.api().evaluate_javascript_async else {
            return false;
        };
        let Ok(script) = CString::new(script) else {
            return false;
        };
        eval(self.raw, view.0, script.as_ptr(), callback, user) != 0
    }

    /// # Safety
    /// `user` must remain valid until the callback is cleared or the backend is destroyed.
    pub unsafe fn set_script_message_callback(
        &self,
        callback: Option<gork_backend_sys::GorkScriptMessageFn>,
        user: *mut std::ffi::c_void,
    ) {
        if let Some(set) = self.api().set_script_message_callback {
            set(self.raw, callback, user);
        }
    }

    pub fn set_login_capture_enabled(&self, enabled: bool) {
        if let Some(set) = self.api().set_login_capture_enabled {
            unsafe { set(self.raw, i32::from(enabled)) }
        }
    }

    pub fn autofill_totp(&self, view: ViewHandle, code: &str, expected_origin: &str) -> bool {
        let Some(fill) = self.api().autofill_totp else {
            return false;
        };
        let Ok(code) = CString::new(code) else {
            return false;
        };
        let Ok(origin) = CString::new(expected_origin) else {
            return false;
        };
        unsafe { fill(self.raw, view.0, code.as_ptr(), origin.as_ptr()) != 0 }
    }

    /// # Safety
    /// `user` must remain valid until the callback is cleared or the backend is destroyed.
    pub unsafe fn set_security_callback(
        &self,
        callback: Option<gork_backend_sys::GorkSecurityEventFn>,
        user: *mut std::ffi::c_void,
    ) {
        if let Some(set) = self.api().set_security_callback {
            set(self.raw, callback, user);
        }
    }

    pub fn set_security_flags(
        &self,
        https_first: bool,
        block_third_party_cookies: bool,
        block_popups: bool,
    ) {
        if let Some(set) = self.api().set_security_flags {
            unsafe {
                set(
                    self.raw,
                    i32::from(https_first),
                    i32::from(block_third_party_cookies),
                    i32::from(block_popups),
                )
            }
        }
    }

    pub fn security_respond(&self, request_id: u64, decision: i32, extra: &str) -> bool {
        let Some(respond) = self.api().security_respond else {
            return false;
        };
        let Ok(extra) = CString::new(extra) else {
            return false;
        };
        unsafe { respond(self.raw, request_id, decision, extra.as_ptr()) != 0 }
    }

    pub fn load_html(&self, view: ViewHandle, html: &str, base_url: &str) -> bool {
        let Some(load) = self.api().load_html else {
            return false;
        };
        let Ok(html) = CString::new(html) else {
            return false;
        };
        let Ok(base) = CString::new(base_url) else {
            return false;
        };
        unsafe { load(self.raw, view.0, html.as_ptr(), base.as_ptr()) != 0 }
    }

    pub fn allow_http_host(&self, host: &str) {
        let Some(allow) = self.api().allow_http_host else {
            return;
        };
        let Ok(host) = CString::new(host) else {
            return;
        };
        unsafe { allow(self.raw, host.as_ptr()) }
    }

    pub fn clear_http_hosts(&self) {
        if let Some(clear) = self.api().clear_http_hosts {
            unsafe { clear(self.raw) }
        }
    }

    pub fn destroy_view(&self, view: ViewHandle) {
        unsafe { (self.api().destroy_view)(self.raw, view.0) }
    }

    pub fn resize_view(&self, view: ViewHandle, rect: GorkViewRect) {
        unsafe { (self.api().resize_view)(self.raw, view.0, rect) }
    }

    pub fn load_url(&self, view: ViewHandle, url: &str) -> Result<(), BackendError> {
        let url = CString::new(url).map_err(|_| BackendError::InvalidString)?;
        let ok = unsafe { (self.api().load_url)(self.raw, view.0, url.as_ptr()) };
        if ok == 0 {
            return Err(BackendError::CreateFailed);
        }
        Ok(())
    }

    pub fn go_back(&self, view: ViewHandle) {
        unsafe { (self.api().go_back)(self.raw, view.0) }
    }

    pub fn go_forward(&self, view: ViewHandle) {
        unsafe { (self.api().go_forward)(self.raw, view.0) }
    }

    pub fn reload(&self, view: ViewHandle, bypass_cache: bool) {
        unsafe { (self.api().reload)(self.raw, view.0, i32::from(bypass_cache)) }
    }

    pub fn stop(&self, view: ViewHandle) {
        unsafe { (self.api().stop)(self.raw, view.0) }
    }

    pub fn sleep_view(&self, view: ViewHandle) {
        unsafe { (self.api().sleep_view)(self.raw, view.0) }
    }

    pub fn wake_view(&self, view: ViewHandle) -> ViewHandle {
        let hwnd = unsafe { (self.api().wake_view_hwnd)(self.raw, view.0) };
        ViewHandle(if hwnd.is_null() { view.0 } else { hwnd })
    }

    pub fn live_view(&self, view: ViewHandle) -> ViewHandle {
        let hwnd = unsafe { (self.api().live_view)(self.raw, view.0) };
        ViewHandle(if hwnd.is_null() { view.0 } else { hwnd })
    }

    pub fn view_is_sleeping(&self, view: ViewHandle) -> bool {
        unsafe { (self.api().view_is_sleeping)(self.raw, view.0) != 0 }
    }

    pub fn view_is_loading(&self, view: ViewHandle) -> bool {
        unsafe { (self.api().view_is_loading)(self.raw, view.0) != 0 }
    }

    pub fn set_view_focused(&self, view: ViewHandle, focused: bool) -> ViewHandle {
        unsafe { (self.api().set_view_focused)(self.raw, view.0, i32::from(focused)) }
        self.live_view(view)
    }

    pub fn set_idle_threshold_ms(&self, idle_threshold_ms: u32) {
        unsafe { (self.api().set_idle_threshold_ms)(self.raw, idle_threshold_ms) }
    }

    pub fn tick_idle(&self, elapsed_ms: u32) {
        unsafe { (self.api().tick_idle)(self.raw, elapsed_ms) }
    }

    pub fn set_adblock_enabled(&self, enabled: bool) {
        unsafe { (self.api().set_adblock_enabled)(self.raw, i32::from(enabled)) }
    }

    pub fn adblock_enabled(&self) -> bool {
        unsafe { (self.api().adblock_enabled)(self.raw) != 0 }
    }

    pub fn set_adblock_domains(&self, newline_separated: &str) -> Result<(), BackendError> {
        let list = CString::new(newline_separated).map_err(|_| BackendError::InvalidString)?;
        let ok = unsafe { (self.api().set_adblock_domains)(self.raw, list.as_ptr()) };
        if ok == 0 {
            return Err(BackendError::CreateFailed);
        }
        Ok(())
    }

    pub fn present_view(&self, view: ViewHandle) {
        unsafe { (self.api().present_view)(self.raw, view.0) }
    }

    pub fn set_page_zoom(&self, view: ViewHandle, zoom: f64) -> bool {
        unsafe { (self.api().set_page_zoom)(self.raw, view.0, zoom) != 0 }
    }

    pub fn page_zoom(&self, view: ViewHandle) -> f64 {
        unsafe { (self.api().get_page_zoom)(self.raw, view.0) }
    }

    pub fn find_in_page(
        &self,
        view: ViewHandle,
        query: &str,
        forward: bool,
        match_case: bool,
    ) -> bool {
        let Ok(query) = CString::new(query) else {
            return false;
        };
        unsafe {
            (self.api().find_in_page)(
                self.raw,
                view.0,
                query.as_ptr(),
                i32::from(forward),
                i32::from(match_case),
            ) != 0
        }
    }

    pub fn find_match_count(&self, view: ViewHandle) -> u32 {
        unsafe { (self.api().find_match_count)(self.raw, view.0) }
    }

    pub fn hide_find_ui(&self, view: ViewHandle) {
        unsafe { (self.api().hide_find_ui)(self.raw, view.0) }
    }

    /// # Safety
    /// `user` must remain valid until the callback is cleared or the backend is destroyed.
    pub unsafe fn set_find_count_callback(
        &self,
        callback: Option<gork_backend_sys::GorkFindCountFn>,
        user: *mut std::ffi::c_void,
    ) {
        if let Some(set) = self.api().set_find_count_callback {
            unsafe { set(self.raw, callback, user) }
        }
    }

    /// # Safety
    /// `user` must remain valid until the callback is cleared or the backend is destroyed.
    pub unsafe fn set_glance_callback(
        &self,
        callback: Option<gork_backend_sys::GorkGlanceRequestFn>,
        user: *mut std::ffi::c_void,
    ) {
        if let Some(set) = self.api().set_glance_callback {
            unsafe { set(self.raw, callback, user) }
        }
    }

    /// # Safety
    /// `user` must remain valid until the callback is cleared or the backend is destroyed.
    pub unsafe fn set_download_callback(
        &self,
        callback: Option<gork_backend_sys::GorkDownloadEventFn>,
        user: *mut std::ffi::c_void,
    ) {
        if let Some(set) = self.api().set_download_callback {
            unsafe { set(self.raw, callback, user) }
        }
    }

    /// # Safety
    /// `user` must remain valid until the callback is cleared or the backend is destroyed.
    pub unsafe fn set_media_callback(
        &self,
        callback: Option<gork_backend_sys::GorkMediaEventFn>,
        user: *mut std::ffi::c_void,
    ) {
        if let Some(set) = self.api().set_media_callback {
            unsafe { set(self.raw, callback, user) }
        }
    }

    pub fn cancel_download(&self, download_id: u64) -> bool {
        self.api()
            .cancel_download
            .map(|f| unsafe { f(self.raw, download_id) != 0 })
            .unwrap_or(false)
    }

    pub fn set_view_muted(&self, view: ViewHandle, muted: bool) -> bool {
        self.api()
            .set_view_muted
            .map(|f| unsafe { f(self.raw, view.0, i32::from(muted)) != 0 })
            .unwrap_or(false)
    }

    pub fn view_is_muted(&self, view: ViewHandle) -> bool {
        self.api()
            .view_is_muted
            .map(|f| unsafe { f(self.raw, view.0) != 0 })
            .unwrap_or(false)
    }

    pub fn view_is_audible(&self, view: ViewHandle) -> bool {
        self.api()
            .view_is_audible
            .map(|f| unsafe { f(self.raw, view.0) != 0 })
            .unwrap_or(false)
    }

    pub fn media_play_pause(&self, view: ViewHandle) -> bool {
        self.api()
            .media_play_pause
            .map(|f| unsafe { f(self.raw, view.0) != 0 })
            .unwrap_or(false)
    }

    pub fn refresh_media_state(&self, view: ViewHandle) -> bool {
        self.api()
            .refresh_media_state
            .map(|f| unsafe { f(self.raw, view.0) != 0 })
            .unwrap_or(false)
    }

    pub fn url_is_blocked(&self, url: &str) -> bool {
        let Ok(url) = CString::new(url) else {
            return false;
        };
        unsafe { (self.api().url_is_blocked)(self.raw, url.as_ptr()) != 0 }
    }

    /// On-demand bounded page text. Call only after an explicit This Page Ask Gork action.
    pub fn extract_page_context(
        &self,
        view: ViewHandle,
        max_chars: u32,
    ) -> Result<String, BackendError> {
        let cap = max_chars.clamp(1, 16_384);
        let mut buf = vec![0u8; (cap as usize).saturating_mul(4).saturating_add(1)];
        let written = unsafe {
            (self.api().extract_page_context)(
                self.raw,
                view.0,
                cap,
                buf.as_mut_ptr() as *mut std::os::raw::c_char,
                buf.len() as u32,
            )
        };
        if written < 0 {
            return Err(BackendError::CreateFailed);
        }
        let end = (written as usize).min(buf.len().saturating_sub(1));
        Ok(String::from_utf8_lossy(&buf[..end]).into_owned())
    }

    /// Fill credentials after an explicit user account selection. Never call on page load.
    pub fn autofill_credentials(
        &self,
        view: ViewHandle,
        username: &str,
        password: &str,
        expected_origin: &str,
    ) -> Result<(), BackendError> {
        let username = CString::new(username).map_err(|_| BackendError::InvalidString)?;
        let password = CString::new(password).map_err(|_| BackendError::InvalidString)?;
        let expected_origin =
            CString::new(expected_origin).map_err(|_| BackendError::InvalidString)?;
        let ok = unsafe {
            (self.api().autofill_credentials)(
                self.raw,
                view.0,
                username.as_ptr(),
                password.as_ptr(),
                expected_origin.as_ptr(),
            )
        };
        if ok == 0 {
            return Err(BackendError::CreateFailed);
        }
        Ok(())
    }

    pub fn set_adblock_shield_mode(&self, mode: i32) {
        if let Some(set) = self.api().set_adblock_shield_mode {
            unsafe { set(self.raw, mode) }
        } else {
            self.set_adblock_enabled(mode != 0);
        }
    }

    pub fn adblock_shield_mode(&self) -> i32 {
        self.api()
            .adblock_shield_mode
            .map(|f| unsafe { f(self.raw) })
            .unwrap_or_else(|| i32::from(self.adblock_enabled()))
    }

    pub fn set_content_blocker_json(&self, json: &str) -> bool {
        let Ok(json) = CString::new(json) else {
            return false;
        };
        self.api()
            .set_content_blocker_json
            .map(|f| unsafe { f(self.raw, json.as_ptr()) != 0 })
            .unwrap_or(false)
    }

    pub fn set_view_adblock(
        &self,
        view: ViewHandle,
        mode: i32,
        cosmetic_css: &str,
        cosmetic_script: &str,
    ) -> bool {
        let Ok(css) = CString::new(cosmetic_css) else {
            return false;
        };
        let Ok(script) = CString::new(cosmetic_script) else {
            return false;
        };
        self.api()
            .set_view_adblock
            .map(|f| unsafe { f(self.raw, view.0, mode, css.as_ptr(), script.as_ptr()) != 0 })
            .unwrap_or(false)
    }

    pub fn view_blocked_count(&self, view: ViewHandle) -> u32 {
        self.api()
            .view_blocked_count
            .map(|f| unsafe { f(self.raw, view.0) })
            .unwrap_or(0)
    }

    pub fn view_blocked_domains(&self, view: ViewHandle) -> String {
        let Some(get) = self.api().view_blocked_domains else {
            return String::new();
        };
        let mut buf = vec![0u8; 2048];
        let written = unsafe {
            get(
                self.raw,
                view.0,
                buf.as_mut_ptr() as *mut _,
                buf.len() as u32,
            )
        };
        if written <= 0 {
            return String::new();
        }
        String::from_utf8_lossy(&buf[..written as usize]).into_owned()
    }

    pub fn rewrite_adblock_url(&self, url: &str) -> String {
        let Some(rewrite) = self.api().rewrite_adblock_url else {
            return url.to_string();
        };
        let Ok(input) = CString::new(url) else {
            return url.to_string();
        };
        let mut buf = vec![0u8; url.len().saturating_mul(2).saturating_add(16)];
        let written = unsafe {
            rewrite(
                self.raw,
                input.as_ptr(),
                buf.as_mut_ptr() as *mut _,
                buf.len() as u32,
            )
        };
        if written <= 0 {
            return url.to_string();
        }
        String::from_utf8_lossy(&buf[..written as usize]).into_owned()
    }

    pub fn reset_view_adblock_stats(&self, view: ViewHandle) {
        if let Some(reset) = self.api().reset_view_adblock_stats {
            unsafe { reset(self.raw, view.0) }
        }
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        if !self.raw.is_null() {
            unsafe { (self.api().destroy)(self.raw) }
            self.raw = ptr::null_mut();
        }
    }
}

fn optional_cstring(
    value: Option<std::borrow::Cow<'_, str>>,
) -> Result<Option<CString>, BackendError> {
    match value {
        Some(v) => Ok(Some(
            CString::new(v.as_bytes()).map_err(|_| BackendError::InvalidString)?,
        )),
        None => Ok(None),
    }
}

unsafe fn cstr_to_string(ptr: *const std::os::raw::c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    CStr::from_ptr(ptr).to_string_lossy().into_owned()
}

pub fn default_backend_candidates(exe_dir: &Path) -> Vec<PathBuf> {
    let dll = if cfg!(windows) {
        "gork_backend.dll"
    } else {
        "libgork_backend.so"
    };
    vec![
        exe_dir.join(dll),
        exe_dir.join("backend").join(dll),
        PathBuf::from(dll),
    ]
}
