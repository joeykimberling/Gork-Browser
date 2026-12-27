use gork_core_types::shutdown::{
    d2d_target_outliving_hwnd_is_unsafe, hwnd_still_valid, may_create_d2d_hwnd_target,
    may_create_optical_glass, may_disconnect_all_uia_providers, may_return_uia_provider,
    may_unload_backend, must_notify_uia_provider_removed, must_release_d2d_hwnd_target,
    must_release_optical_glass, HwndTeardownPhase,
};

#[test]
fn d2d_hwnd_target_is_created_only_while_running() {
    assert!(may_create_d2d_hwnd_target(HwndTeardownPhase::Running));
    for phase in [
        HwndTeardownPhase::Close,
        HwndTeardownPhase::Destroy,
        HwndTeardownPhase::NcDestroy,
        HwndTeardownPhase::AfterLoop,
    ] {
        assert!(
            !may_create_d2d_hwnd_target(phase),
            "WM_PAINT must not recreate an HWND render target during {phase:?}"
        );
    }
}

#[test]
fn d2d_hwnd_target_is_released_while_hwnd_is_still_valid() {
    assert!(!must_release_d2d_hwnd_target(HwndTeardownPhase::Running));
    assert!(must_release_d2d_hwnd_target(HwndTeardownPhase::Close));
    assert!(must_release_d2d_hwnd_target(HwndTeardownPhase::Destroy));
    assert!(must_release_d2d_hwnd_target(HwndTeardownPhase::NcDestroy));
    assert!(hwnd_still_valid(HwndTeardownPhase::NcDestroy));
    assert!(!must_release_d2d_hwnd_target(HwndTeardownPhase::AfterLoop));
    assert!(!hwnd_still_valid(HwndTeardownPhase::AfterLoop));
    assert!(d2d_target_outliving_hwnd_is_unsafe(false, true));
    assert!(!d2d_target_outliving_hwnd_is_unsafe(true, true));
    assert!(!d2d_target_outliving_hwnd_is_unsafe(false, false));
}

#[test]
fn uia_providers_are_not_returned_after_close_and_disconnect_after_loop() {
    assert!(may_return_uia_provider(HwndTeardownPhase::Running));
    assert!(!may_return_uia_provider(HwndTeardownPhase::Close));
    assert!(!may_return_uia_provider(HwndTeardownPhase::Destroy));
    assert!(must_notify_uia_provider_removed(HwndTeardownPhase::Destroy));
    assert!(must_notify_uia_provider_removed(
        HwndTeardownPhase::NcDestroy
    ));
    assert!(!must_notify_uia_provider_removed(HwndTeardownPhase::Close));
    assert!(!may_disconnect_all_uia_providers(
        HwndTeardownPhase::Destroy
    ));
    assert!(may_disconnect_all_uia_providers(
        HwndTeardownPhase::AfterLoop
    ));
}

#[test]
fn backend_dlls_unload_only_after_the_message_loop() {
    assert!(!may_unload_backend(HwndTeardownPhase::Close));
    assert!(!may_unload_backend(HwndTeardownPhase::Destroy));
    assert!(!may_unload_backend(HwndTeardownPhase::NcDestroy));
    assert!(may_unload_backend(HwndTeardownPhase::AfterLoop));
}

#[test]
fn optical_glass_is_released_before_the_hwnd_dies() {
    assert!(may_create_optical_glass(HwndTeardownPhase::Running));
    assert!(!may_create_optical_glass(HwndTeardownPhase::Close));
    assert!(must_release_optical_glass(HwndTeardownPhase::Close));
    assert!(!must_release_optical_glass(HwndTeardownPhase::Running));
}
