//! Win32 shutdown ordering for `WM_CLOSE` → process exit.
//!
//! Direct2D `ID2D1HwndRenderTarget` objects and UI Automation providers are
//! bound to an HWND. They must be released while that HWND is still valid.
//! `gork_backend_destroy` / `FreeLibrary` run only after the message loop
//! exits, once the parent window is gone.

/// Phases of a clean main-window shutdown after `WM_CLOSE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HwndTeardownPhase {
    /// Window is live and may paint, host UIA providers, and talk to WebKit.
    Running,
    /// `WM_CLOSE`: stop painting, destroy child views, keep the HWND alive.
    Close,
    /// `WM_DESTROY`: HWND is still valid; last safe point for HWND-bound COM.
    Destroy,
    /// `WM_NCDESTROY`: HWND is still valid until the handler returns.
    NcDestroy,
    /// Message loop has exited and the HWND is gone.
    AfterLoop,
}

/// Direct2D must not create or reuse an HWND render target once close starts.
pub fn may_create_d2d_hwnd_target(phase: HwndTeardownPhase) -> bool {
    matches!(phase, HwndTeardownPhase::Running)
}

/// Release the HWND render target on close/destroy while the HWND is valid.
pub fn must_release_d2d_hwnd_target(phase: HwndTeardownPhase) -> bool {
    matches!(
        phase,
        HwndTeardownPhase::Close | HwndTeardownPhase::Destroy | HwndTeardownPhase::NcDestroy
    )
}

/// The HWND remains valid through `WM_NCDESTROY`.
pub fn hwnd_still_valid(phase: HwndTeardownPhase) -> bool {
    !matches!(phase, HwndTeardownPhase::AfterLoop)
}

/// UIA must not be given a new provider once teardown has started.
pub fn may_return_uia_provider(phase: HwndTeardownPhase) -> bool {
    matches!(phase, HwndTeardownPhase::Running)
}

/// Tell UIA the provider HWND is going away (`UiaReturnRawElementProvider` null).
pub fn must_notify_uia_provider_removed(phase: HwndTeardownPhase) -> bool {
    matches!(
        phase,
        HwndTeardownPhase::Destroy | HwndTeardownPhase::NcDestroy
    )
}

/// `UiaDisconnectAllProviders` cannot run inside `SendMessage` (`WM_DESTROY`).
pub fn may_disconnect_all_uia_providers(phase: HwndTeardownPhase) -> bool {
    matches!(phase, HwndTeardownPhase::AfterLoop)
}

/// Keep `gork_backend.dll` / `gork_engine_wk.dll` loaded until the HWND is gone.
pub fn may_unload_backend(phase: HwndTeardownPhase) -> bool {
    matches!(phase, HwndTeardownPhase::AfterLoop)
}

/// Holding an HWND render target after the window is destroyed is an AV risk.
pub fn d2d_target_outliving_hwnd_is_unsafe(hwnd_alive: bool, target_held: bool) -> bool {
    !hwnd_alive && target_held
}

/// D3D11 / DirectComposition / liquid-verre resources follow the same HWND lifetime
/// as the Direct2D target: create only while running, release on close while the
/// HWND is still valid.
pub fn may_create_optical_glass(phase: HwndTeardownPhase) -> bool {
    may_create_d2d_hwnd_target(phase)
}

pub fn must_release_optical_glass(phase: HwndTeardownPhase) -> bool {
    must_release_d2d_hwnd_target(phase)
}
