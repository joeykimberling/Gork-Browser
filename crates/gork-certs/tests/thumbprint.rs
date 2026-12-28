use gork_certs::normalize_sha1_thumbprint;
use gork_security::ClientCertSessionCache;

#[test]
fn thumbprint_validation_accepts_forty_hex_chars_case_insensitively() {
    assert_eq!(
        normalize_sha1_thumbprint("AABBCCDDEEFF00112233445566778899AABBCCDD").as_deref(),
        Some("aabbccddeeff00112233445566778899aabbccdd")
    );
    assert_eq!(
        normalize_sha1_thumbprint("  aabbccddeeff00112233445566778899aabbccdd  ").as_deref(),
        Some("aabbccddeeff00112233445566778899aabbccdd")
    );
}

#[test]
fn thumbprint_validation_rejects_invalid_or_empty_values() {
    assert!(normalize_sha1_thumbprint("").is_none());
    assert!(normalize_sha1_thumbprint("   ").is_none());
    assert!(normalize_sha1_thumbprint("abc").is_none());
    assert!(normalize_sha1_thumbprint("aabbccddeeff00112233445566778899aabbccdg").is_none());
    assert!(normalize_sha1_thumbprint("aabbccddeeff00112233445566778899aabbccd").is_none());
    assert!(normalize_sha1_thumbprint("aabbccddeeff00112233445566778899aabbccdde").is_none());
}

#[test]
fn session_cache_is_session_only_and_isolates_private_windows() {
    let mut cache = ClientCertSessionCache::default();
    cache.remember(
        "https://mol.example.mil",
        "AABBCCDDEEFF00112233445566778899AABBCCDD",
        false,
    );
    cache.remember(
        "https://mol.example.mil",
        "11223344556677889900AABBCCDDEEFF00112233",
        true,
    );
    assert_eq!(
        cache.lookup("https://mol.example.mil", false),
        Some("aabbccddeeff00112233445566778899aabbccdd")
    );
    assert_eq!(
        cache.lookup("https://mol.example.mil", true),
        Some("11223344556677889900aabbccddeeff00112233")
    );
    cache.clear_private();
    assert_eq!(cache.lookup("https://mol.example.mil", true), None);
    assert_eq!(
        cache.lookup("https://mol.example.mil", false),
        Some("aabbccddeeff00112233445566778899aabbccdd")
    );
    cache.clear_all();
    assert_eq!(cache.lookup("https://mol.example.mil", false), None);
}

#[test]
fn non_windows_enumeration_is_empty() {
    assert!(gork_certs::enumerate_personal_client_certificates().is_empty() || cfg!(windows));
}
