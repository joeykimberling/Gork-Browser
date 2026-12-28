//! Raw `extern "C"` bindings for `backend/include/gork_backend.h`.
//!
//! The DLL is loaded at runtime by `gork-backend`; this crate only describes
//! the ABI so layout tests can run on Linux and Windows.

#![allow(non_camel_case_types)]

use std::os::raw::{c_char, c_int, c_void};

pub const GORK_BACKEND_ABI_VERSION: u32 = 2;

pub type GorkHwnd = *mut c_void;
pub type GorkBackend = c_void;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct GorkBackendConfig {
    pub abi_version: u32,
    pub user_data_dir: *const c_char,
    pub crash_dump_dir: *const c_char,
    pub qa_mode: c_int,
    pub initial_url: *const c_char,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct GorkViewCallbacks {
    pub on_title_changed: Option<unsafe extern "C" fn(*mut c_void, *const c_char)>,
    pub on_url_changed: Option<unsafe extern "C" fn(*mut c_void, *const c_char)>,
    pub on_loading_changed: Option<unsafe extern "C" fn(*mut c_void, c_int, f64)>,
    pub user: *mut c_void,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GorkViewRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

pub type FnAbiVersion = unsafe extern "C" fn() -> u32;
pub type FnVersion = unsafe extern "C" fn() -> *const c_char;
pub type FnCreate = unsafe extern "C" fn(*const GorkBackendConfig) -> *mut GorkBackend;
pub type FnDestroy = unsafe extern "C" fn(*mut GorkBackend);
pub type FnCreateView = unsafe extern "C" fn(
    *mut GorkBackend,
    GorkHwnd,
    *const c_char,
    *const GorkViewCallbacks,
) -> GorkHwnd;
pub type FnDestroyView = unsafe extern "C" fn(*mut GorkBackend, GorkHwnd);
pub type FnResizeView = unsafe extern "C" fn(*mut GorkBackend, GorkHwnd, GorkViewRect);
pub type FnLoadUrl = unsafe extern "C" fn(*mut GorkBackend, GorkHwnd, *const c_char) -> c_int;
pub type FnViewCmd = unsafe extern "C" fn(*mut GorkBackend, GorkHwnd);
pub type FnReload = unsafe extern "C" fn(*mut GorkBackend, GorkHwnd, c_int);
pub type FnViewFlag = unsafe extern "C" fn(*mut GorkBackend, GorkHwnd) -> c_int;
pub type FnWriteMinidump = unsafe extern "C" fn(*const c_char, c_int) -> c_int;
pub type FnTickIdle = unsafe extern "C" fn(*mut GorkBackend, u32);
pub type FnWakeHwnd = unsafe extern "C" fn(*mut GorkBackend, GorkHwnd) -> GorkHwnd;
pub type FnLiveView = unsafe extern "C" fn(*mut GorkBackend, GorkHwnd) -> GorkHwnd;
pub type FnSetFocused = unsafe extern "C" fn(*mut GorkBackend, GorkHwnd, c_int);
pub type FnSetIdle = unsafe extern "C" fn(*mut GorkBackend, u32);
pub type FnSetAdblockEnabled = unsafe extern "C" fn(*mut GorkBackend, c_int);
pub type FnAdblockEnabled = unsafe extern "C" fn(*mut GorkBackend) -> c_int;
pub type FnSetAdblockDomains = unsafe extern "C" fn(*mut GorkBackend, *const c_char) -> c_int;
pub type FnUrlBlocked = unsafe extern "C" fn(*mut GorkBackend, *const c_char) -> c_int;
pub type FnExtractPageContext =
    unsafe extern "C" fn(*mut GorkBackend, GorkHwnd, u32, *mut c_char, u32) -> c_int;
pub type FnPresentView = unsafe extern "C" fn(*mut GorkBackend, GorkHwnd);
pub type FnSetPageZoom = unsafe extern "C" fn(*mut GorkBackend, GorkHwnd, f64) -> c_int;
pub type FnGetPageZoom = unsafe extern "C" fn(*mut GorkBackend, GorkHwnd) -> f64;
pub type FnFindInPage =
    unsafe extern "C" fn(*mut GorkBackend, GorkHwnd, *const c_char, c_int, c_int) -> c_int;
pub type FnFindMatchCount = unsafe extern "C" fn(*mut GorkBackend, GorkHwnd) -> u32;
pub type FnHideFindUi = unsafe extern "C" fn(*mut GorkBackend, GorkHwnd);
pub type GorkFindCountFn = unsafe extern "C" fn(*mut c_void, u32, u32);
pub type FnSetFindCountCallback =
    unsafe extern "C" fn(*mut GorkBackend, Option<GorkFindCountFn>, *mut c_void);

pub type FnAutofillCredentials = unsafe extern "C" fn(
    *mut GorkBackend,
    GorkHwnd,
    *const c_char,
    *const c_char,
    *const c_char,
) -> c_int;

pub type GorkGlanceRequestFn = unsafe extern "C" fn(*mut c_void, GorkHwnd, *const c_char);
pub type GorkDownloadEventFn = unsafe extern "C" fn(
    *mut c_void,
    u64,
    c_int,
    *const c_char,
    *const c_char,
    *const c_char,
    u64,
    u64,
);
pub type GorkMediaEventFn = unsafe extern "C" fn(*mut c_void, GorkHwnd, c_int, c_int);
pub type FnSetGlanceCallback =
    unsafe extern "C" fn(*mut GorkBackend, Option<GorkGlanceRequestFn>, *mut c_void);
pub type FnSetDownloadCallback =
    unsafe extern "C" fn(*mut GorkBackend, Option<GorkDownloadEventFn>, *mut c_void);
pub type FnSetMediaCallback =
    unsafe extern "C" fn(*mut GorkBackend, Option<GorkMediaEventFn>, *mut c_void);
pub type FnCancelDownload = unsafe extern "C" fn(*mut GorkBackend, u64) -> c_int;
pub type FnSetViewMuted = unsafe extern "C" fn(*mut GorkBackend, GorkHwnd, c_int) -> c_int;
pub type FnViewMediaFlag = unsafe extern "C" fn(*mut GorkBackend, GorkHwnd) -> c_int;
pub type FnCreateViewEx = unsafe extern "C" fn(
    *mut GorkBackend,
    GorkHwnd,
    *const c_char,
    *const GorkViewCallbacks,
    *const c_char,
    c_int,
) -> GorkHwnd;
pub type FnSetPrivateMode = unsafe extern "C" fn(*mut GorkBackend, c_int);
pub type GorkJsResultFn = unsafe extern "C" fn(*mut c_void, GorkHwnd, *const c_char);
pub type FnEvaluateJavascriptAsync = unsafe extern "C" fn(
    *mut GorkBackend,
    GorkHwnd,
    *const c_char,
    Option<GorkJsResultFn>,
    *mut c_void,
) -> c_int;
pub type GorkScriptMessageFn =
    unsafe extern "C" fn(*mut c_void, GorkHwnd, *const c_char, *const c_char);
pub type FnSetScriptMessageCallback =
    unsafe extern "C" fn(*mut GorkBackend, Option<GorkScriptMessageFn>, *mut c_void);
pub type FnSetLoginCapture = unsafe extern "C" fn(*mut GorkBackend, c_int);
pub type FnAutofillTotp =
    unsafe extern "C" fn(*mut GorkBackend, GorkHwnd, *const c_char, *const c_char) -> c_int;
pub type GorkSecurityEventFn = unsafe extern "C" fn(*mut c_void, GorkHwnd, c_int, *const c_char);
pub type FnSetSecurityCallback =
    unsafe extern "C" fn(*mut GorkBackend, Option<GorkSecurityEventFn>, *mut c_void);
pub type FnSetSecurityFlags = unsafe extern "C" fn(*mut GorkBackend, c_int, c_int, c_int);
pub type FnSecurityRespond =
    unsafe extern "C" fn(*mut GorkBackend, u64, c_int, *const c_char) -> c_int;
pub type FnLoadHtml =
    unsafe extern "C" fn(*mut GorkBackend, GorkHwnd, *const c_char, *const c_char) -> c_int;
pub type FnAllowHttpHost = unsafe extern "C" fn(*mut GorkBackend, *const c_char);
pub type FnClearHttpHosts = unsafe extern "C" fn(*mut GorkBackend);
pub type FnSetAdblockShieldMode = unsafe extern "C" fn(*mut GorkBackend, c_int);
pub type FnAdblockShieldMode = unsafe extern "C" fn(*mut GorkBackend) -> c_int;
pub type FnSetContentBlockerJson = unsafe extern "C" fn(*mut GorkBackend, *const c_char) -> c_int;
pub type FnSetViewAdblock =
    unsafe extern "C" fn(*mut GorkBackend, GorkHwnd, c_int, *const c_char, *const c_char) -> c_int;
pub type FnViewBlockedCount = unsafe extern "C" fn(*mut GorkBackend, GorkHwnd) -> u32;
pub type FnViewBlockedDomains =
    unsafe extern "C" fn(*mut GorkBackend, GorkHwnd, *mut c_char, u32) -> c_int;
pub type FnRewriteAdblockUrl =
    unsafe extern "C" fn(*mut GorkBackend, *const c_char, *mut c_char, u32) -> c_int;
pub type FnResetViewAdblockStats = unsafe extern "C" fn(*mut GorkBackend, GorkHwnd);
