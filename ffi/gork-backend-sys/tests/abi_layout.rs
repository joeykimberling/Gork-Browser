use std::mem::{align_of, size_of};

use gork_backend_sys::{
    GorkBackendConfig, GorkViewCallbacks, GorkViewRect, GORK_BACKEND_ABI_VERSION,
};

#[test]
fn abi_version_matches_header() {
    assert_eq!(GORK_BACKEND_ABI_VERSION, 2);
    let header = include_str!("../../../backend/include/gork_backend.h");
    assert!(header.contains("#define GORK_BACKEND_ABI_VERSION 2"));
    let engine = include_str!("../../../backend/include/gork_engine.h");
    assert!(engine.contains("#define GORK_ENGINE_ABI_VERSION 2"));
}

#[test]
fn config_is_repr_c_and_pointer_aligned() {
    assert_eq!(align_of::<GorkBackendConfig>(), align_of::<*const u8>());
    // abi_version + padding + 3 pointers + qa_mode + padding + pointer
    assert!(size_of::<GorkBackendConfig>() >= size_of::<u32>() + 4 * size_of::<*const u8>());
}

#[test]
fn view_rect_is_four_i32s() {
    assert_eq!(size_of::<GorkViewRect>(), 16);
    assert_eq!(align_of::<GorkViewRect>(), align_of::<i32>());
}

#[test]
fn callbacks_are_function_pointers_plus_user() {
    assert!(size_of::<GorkViewCallbacks>() >= 4 * size_of::<*const ()>());
}

#[test]
fn header_contains_no_cef_methods() {
    let header = include_str!("../../../backend/include/gork_backend.h");
    assert!(header.contains("gork_backend_create_view"));
    assert!(header.contains("gork_backend_set_adblock_enabled"));
    assert!(header.contains("gork_backend_set_adblock_domains"));
    assert!(header.contains("gork_extract_page_context"));
    assert!(header.contains("gork_autofill_credentials"));
    assert!(header.contains("extern \"C\""));
    assert!(!header.to_ascii_lowercase().contains("cef"));
    assert!(!header.contains("--engine"));
}
