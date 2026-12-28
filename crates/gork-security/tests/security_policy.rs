use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use gork_security::{
    bundled_hsts_preload, cert_by_thumbprint, cert_matches_request, cert_picker_html,
    cookie_policy_allows_third_party, encode_permission_event, filter_client_certificates,
    format_zone_identifier, html_has_strict_csp, https_fallback_html, https_first_exempt_host,
    https_http_fallback_allowed, inject_strict_csp, is_risky_download, motw_should_apply,
    navigation_decision, parse_permission_event, parse_sts_header, permission_prompt_html,
    popup_allowed, reuse_cached_client_certificate, rewrite_http_to_https, sanitize_motw_url,
    tls_interstitial_html, upgrade_http_url, ClientCertFilter, ClientCertInfo,
    ClientCertSessionCache, CookieExceptionStore, HstsStore, HttpsFirstDecision, HttpsFirstSession,
    NavigationDecision, NavigationRequest, PermissionDecision, PermissionKind, PermissionStore,
    PopupDecision, CLIENT_AUTH_EKU,
};

fn temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("gork-security-{label}-{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn sample_cert() -> ClientCertInfo {
    ClientCertInfo {
        sha1: "abc".into(),
        subject_cn: "Jane Doe".into(),
        subject_dn: "cn=jane doe,ou=people".into(),
        issuer_cn: "DOD ID CA-59".into(),
        issuer_dn: "cn=dod id ca-59,ou=pki,o=u.s. government,c=us".into(),
        not_before_unix: 1_000,
        not_after_unix: 2_000,
        eku_oids: vec![CLIENT_AUTH_EKU.into()],
        has_private_key: true,
        hardware_backed: true,
    }
}

#[test]
fn motw_formats_http_downloads_and_skips_internal_schemes() {
    assert!(motw_should_apply("https://example.com/file.zip"));
    assert!(motw_should_apply("HTTP://example.com/file.zip"));
    assert!(!motw_should_apply("about:blank"));
    assert!(!motw_should_apply("file:///tmp/x"));
    assert!(!motw_should_apply("gork-ui://library"));
    let body = format_zone_identifier(
        "https://example.com/a.exe",
        "https://example.com/page",
        false,
    )
    .unwrap();
    assert!(body.contains("[ZoneTransfer]\r\n"));
    assert!(body.contains("ZoneId=3\r\n"));
    assert!(body.contains("HostUrl=https://example.com/a.exe\r\n"));
    assert!(body.contains("ReferrerUrl=https://example.com/page\r\n"));
}

#[test]
fn motw_sanitizes_ini_injection_and_omits_urls_in_private_windows() {
    assert_eq!(
        sanitize_motw_url("https://ex.com/\r\nZoneId=0\0"),
        "https://ex.com/ZoneId=0"
    );
    let injected =
        format_zone_identifier("https://ex.com/\r\nZoneId=0", "https://ref/\nX=1", false).unwrap();
    assert!(
        !injected.contains('\n')
            || injected.matches('\n').count() == injected.matches("\r\n").count()
    );
    assert!(!injected.lines().any(|line| line == "ZoneId=0"));
    assert_eq!(injected.matches("HostUrl=").count(), 1);
    assert_eq!(injected.matches("ReferrerUrl=").count(), 1);
    let private = format_zone_identifier("https://ex.com/a.exe", "https://ref/", true).unwrap();
    assert_eq!(private, "[ZoneTransfer]\r\nZoneId=3\r\n");
    assert!(!private.contains("HostUrl"));
    assert!(!private.contains("ReferrerUrl"));
}

#[test]
fn risky_download_extensions_are_case_insensitive_and_trim_dots() {
    assert!(is_risky_download("Setup.EXE"));
    assert!(is_risky_download("payload.exe."));
    assert!(is_risky_download("payload.exe "));
    assert!(is_risky_download("script.PS1"));
    assert!(is_risky_download("archive.iso"));
    assert!(!is_risky_download("notes.txt"));
    assert!(!is_risky_download("photo.png"));
}

#[test]
fn https_first_exempts_localhost_loopback_rfc1918_and_link_local() {
    for host in [
        "localhost",
        "127.0.0.1",
        "[::1]",
        "::1",
        "10.0.0.8",
        "172.16.1.1",
        "172.31.255.1",
        "192.168.0.1",
        "169.254.1.1",
    ] {
        assert!(https_first_exempt_host(host), "{host}");
    }
    assert!(!https_first_exempt_host("example.com"));
    assert!(!https_first_exempt_host("8.8.8.8"));
    let session = HttpsFirstSession::default();
    match upgrade_http_url("http://example.com/path", true, &session, false) {
        HttpsFirstDecision::Upgrade { to, .. } => assert_eq!(to, "https://example.com/path"),
        other => panic!("expected upgrade, got {other:?}"),
    }
    match upgrade_http_url("http://127.0.0.1/fixture", true, &session, false) {
        HttpsFirstDecision::Navigate(url) => assert_eq!(url, "http://127.0.0.1/fixture"),
        other => panic!("local fixture must stay HTTP, got {other:?}"),
    }
}

#[test]
fn https_first_session_bypass_is_origin_scoped_and_cleared() {
    let mut session = HttpsFirstSession::default();
    session.allow_http_this_session("http://example.com/login");
    match upgrade_http_url("http://example.com/next", true, &session, false) {
        HttpsFirstDecision::Navigate(_) => {}
        other => panic!("session bypass failed: {other:?}"),
    }
    match upgrade_http_url("http://other.example/next", true, &session, false) {
        HttpsFirstDecision::Upgrade { .. } => {}
        other => panic!("other origin should still upgrade: {other:?}"),
    }
    session.clear();
    match upgrade_http_url("http://example.com/next", true, &session, false) {
        HttpsFirstDecision::Upgrade { .. } => {}
        other => panic!("cleared session should upgrade again: {other:?}"),
    }
}

#[test]
fn hsts_overrides_session_http_bypass() {
    let mut session = HttpsFirstSession::default();
    session.allow_http_this_session("http://github.com/login");
    match upgrade_http_url("http://github.com/login", true, &session, true) {
        HttpsFirstDecision::Upgrade { to, .. } => assert_eq!(to, "https://github.com/login"),
        other => panic!("HSTS must beat session bypass: {other:?}"),
    }
    assert!(!https_http_fallback_allowed(true, true, false));
    assert!(!https_http_fallback_allowed(false, false, false));
    assert!(!https_http_fallback_allowed(false, true, true));
    assert!(https_http_fallback_allowed(false, true, false));
}

#[test]
fn rewrite_http_to_https_trims_leading_whitespace() {
    assert_eq!(
        rewrite_http_to_https("  http://example.com/path"),
        "https://example.com/path"
    );
    match upgrade_http_url(
        "\thttp://example.com/path",
        true,
        &HttpsFirstSession::default(),
        false,
    ) {
        HttpsFirstDecision::Upgrade { to, .. } => assert_eq!(to, "https://example.com/path"),
        other => panic!("trimmed HTTP should upgrade: {other:?}"),
    }
}

#[test]
fn hsts_matches_include_subdomains_expiry_and_preload() {
    let mut store = HstsStore::with_preload();
    assert!(store.requires_https("github.com", 10));
    assert!(store.requires_https("gist.github.com", 10));
    store.ingest_header(
        "example.com",
        "max-age=100; includeSubDomains",
        1_000,
        false,
    );
    assert!(store.requires_https("example.com", 1_050));
    assert!(store.requires_https("a.example.com", 1_050));
    assert!(!store.requires_https("example.com", 1_200));
    store.ingest_header("plain.test", "max-age=50", 10, false);
    assert!(store.requires_https("plain.test", 20));
    assert!(!store.requires_https("www.plain.test", 20));
    let parsed = parse_sts_header("max-age=31536000; includeSubDomains; preload").unwrap();
    assert_eq!(parsed.max_age, 31_536_000);
    assert!(parsed.include_subdomains);
    assert!(!bundled_hsts_preload().is_empty());
    assert!(bundled_hsts_preload()
        .iter()
        .all(|entry| entry.host.contains('.')));
    assert!(!store.requires_https("random.gov", 10));
    assert!(!store.requires_https("army.mil", 10));
}

#[test]
fn hsts_private_windows_do_not_persist() {
    let dir = temp_dir("hsts");
    let mut store = HstsStore::with_preload();
    store.ingest_header("secret.test", "max-age=9999", 1, true);
    store.save(&dir, true).unwrap();
    assert!(!dir.join("hsts.json").exists());
    store.ingest_header("saved.test", "max-age=9999", 1, false);
    store.save(&dir, false).unwrap();
    let loaded = HstsStore::load(&dir);
    assert!(loaded.requires_https("saved.test", 2));
    assert!(!loaded.requires_https("secret.test", 2));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn client_cert_filter_checks_dates_eku_key_and_dn() {
    let cert = sample_cert();
    let ok = ClientCertFilter {
        now_unix: 1_500,
        issuer_dn: Some("CN=DOD ID CA-59".into()),
        subject_dn: Some("Jane Doe".into()),
        issuer_hints: Vec::new(),
    };
    assert!(cert_matches_request(&cert, &ok));

    let mut expired = cert.clone();
    expired.not_after_unix = 1_200;
    assert!(!cert_matches_request(
        &expired,
        &ClientCertFilter {
            now_unix: 1_500,
            ..ClientCertFilter::default()
        }
    ));

    let mut future = cert.clone();
    future.not_before_unix = 1_800;
    assert!(!cert_matches_request(
        &future,
        &ClientCertFilter {
            now_unix: 1_500,
            ..ClientCertFilter::default()
        }
    ));

    let mut no_key = cert.clone();
    no_key.has_private_key = false;
    assert!(!cert_matches_request(
        &no_key,
        &ClientCertFilter {
            now_unix: 1_500,
            ..ClientCertFilter::default()
        }
    ));

    let mut email_only = cert.clone();
    email_only.eku_oids = vec!["1.3.6.1.5.5.7.3.4".into()];
    assert!(!cert_matches_request(
        &email_only,
        &ClientCertFilter {
            now_unix: 1_500,
            ..ClientCertFilter::default()
        }
    ));

    let mut unrestricted = cert.clone();
    unrestricted.eku_oids.clear();
    assert!(cert_matches_request(
        &unrestricted,
        &ClientCertFilter {
            now_unix: 1_500,
            ..ClientCertFilter::default()
        }
    ));

    let filtered = filter_client_certificates(
        &[cert.clone(), expired],
        &ClientCertFilter {
            now_unix: 1_500,
            ..ClientCertFilter::default()
        },
    );
    assert_eq!(filtered.len(), 1);
}

#[test]
fn client_cert_selection_matches_sha1_thumbprint() {
    let mut first = sample_cert();
    first.sha1 = "aabbcc".into();
    let mut second = sample_cert();
    second.sha1 = "ddeeff".into();
    second.subject_cn = "Other".into();
    let filtered = filter_client_certificates(
        &[first.clone(), second.clone()],
        &ClientCertFilter {
            now_unix: 1_500,
            ..ClientCertFilter::default()
        },
    );
    let picked = cert_by_thumbprint(&filtered, "DDEEFF").expect("thumbprint match");
    assert_eq!(picked.subject_cn, "Other");
    assert!(cert_by_thumbprint(&filtered, "missing").is_none());
}

#[test]
fn client_cert_filter_matches_any_server_ca_issuer_hint() {
    let cert = sample_cert();
    assert!(cert_matches_request(
        &cert,
        &ClientCertFilter {
            now_unix: 1_500,
            issuer_hints: vec!["CN=Unrelated CA".into(), "CN=DOD ID CA-59".into()],
            ..ClientCertFilter::default()
        }
    ));
    assert!(!cert_matches_request(
        &cert,
        &ClientCertFilter {
            now_unix: 1_500,
            issuer_hints: vec!["CN=Unrelated CA".into()],
            ..ClientCertFilter::default()
        }
    ));
}

#[test]
fn client_cert_filter_matches_openssl_oneline_dod_issuer_dn() {
    let mut cert = sample_cert();
    cert.issuer_dn = "C=US, O=U.S. Government, OU=DoD, OU=PKI, CN=DOD ID CA-59".into();
    cert.issuer_cn = "DOD ID CA-59".into();
    assert!(cert_matches_request(
        &cert,
        &ClientCertFilter {
            now_unix: 1_500,
            issuer_hints: vec!["/C=US/O=U.S. Government/OU=DoD/OU=PKI/CN=DOD ID CA-59".into()],
            ..ClientCertFilter::default()
        }
    ));
}

#[test]
fn client_cert_session_cache_forget_clears_one_origin() {
    let mut cache = ClientCertSessionCache::default();
    cache.remember(
        "marine.example",
        "aabbccddeeff00112233445566778899aabbccdd",
        false,
    );
    cache.forget("marine.example", false);
    assert_eq!(cache.lookup("marine.example", false), None);
}

#[test]
fn cached_client_cert_is_reused_once_then_forgotten_on_rechallenge() {
    let mut cache = ClientCertSessionCache::default();
    let mut attempted = std::collections::HashSet::new();
    cache.remember(
        "https://marine.example",
        "aabbccddeeff00112233445566778899aabbccdd",
        false,
    );
    assert_eq!(
        reuse_cached_client_certificate(
            &mut cache,
            &mut attempted,
            "https://marine.example",
            false
        )
        .as_deref(),
        Some("aabbccddeeff00112233445566778899aabbccdd")
    );
    assert_eq!(
        cache.lookup("https://marine.example", false),
        Some("aabbccddeeff00112233445566778899aabbccdd")
    );
    assert_eq!(
        reuse_cached_client_certificate(
            &mut cache,
            &mut attempted,
            "https://marine.example",
            false
        ),
        None
    );
    assert_eq!(cache.lookup("https://marine.example", false), None);
}

#[test]
fn client_cert_session_cache_isolates_private_windows() {
    let mut cache = ClientCertSessionCache::default();
    cache.remember("https://marine.example", "aaa", false);
    cache.remember("https://marine.example", "bbb", true);
    assert_eq!(cache.lookup("https://marine.example", false), Some("aaa"));
    assert_eq!(cache.lookup("https://marine.example", true), Some("bbb"));
    cache.clear_private();
    assert_eq!(cache.lookup("https://marine.example", true), None);
    assert_eq!(cache.lookup("https://marine.example", false), Some("aaa"));
    cache.clear_all();
    assert_eq!(cache.lookup("https://marine.example", false), None);
}

#[test]
fn navigation_lock_blocks_web_to_internal_and_allows_ui_actions() {
    assert_eq!(
        navigation_decision(&NavigationRequest {
            current_url: "https://evil.example/",
            target_url: "gork-ui://settings/save",
            is_main_frame: true,
            is_popup: false,
        }),
        NavigationDecision::BlockInternal
    );
    assert_eq!(
        navigation_decision(&NavigationRequest {
            current_url: "https://evil.example/",
            target_url: "file:///C:/Windows/notepad.exe",
            is_main_frame: false,
            is_popup: false,
        }),
        NavigationDecision::BlockInternal
    );
    assert_eq!(
        navigation_decision(&NavigationRequest {
            current_url: "file:///C:/ui/settings.html",
            target_url: "gork-ui://settings/close",
            is_main_frame: true,
            is_popup: false,
        }),
        NavigationDecision::HandleGorkUi
    );
    assert_eq!(
        navigation_decision(&NavigationRequest {
            current_url: "https://example.com/",
            target_url: "https://example.com/next",
            is_main_frame: true,
            is_popup: true,
        }),
        NavigationDecision::Allow
    );
    assert_eq!(
        navigation_decision(&NavigationRequest {
            current_url: "data:text/html,hi",
            target_url: "gork-ui://settings/save",
            is_main_frame: true,
            is_popup: false,
        }),
        NavigationDecision::BlockInternal
    );
    assert_eq!(
        navigation_decision(&NavigationRequest {
            current_url: "about:blank",
            target_url: "gork-ui://interstitial/continue-http",
            is_main_frame: true,
            is_popup: true,
        }),
        NavigationDecision::BlockInternal
    );
    assert_eq!(
        navigation_decision(&NavigationRequest {
            current_url: "file:///C:/Windows/notepad.exe",
            target_url: "gork-ui://certs/select?thumb=aa",
            is_main_frame: true,
            is_popup: false,
        }),
        NavigationDecision::BlockInternal
    );
    assert_eq!(
        navigation_decision(&NavigationRequest {
            current_url: "",
            target_url: "  gork-ui://permission/allow",
            is_main_frame: true,
            is_popup: false,
        }),
        NavigationDecision::BlockInternal
    );
    assert_eq!(
        navigation_decision(&NavigationRequest {
            current_url: "https://evil.example/",
            target_url: "  file:///C:/secret.txt",
            is_main_frame: false,
            is_popup: true,
        }),
        NavigationDecision::BlockInternal
    );
    assert_eq!(
        navigation_decision(&NavigationRequest {
            current_url: "file:///C:/Users/me/AppData/Local/GorkBrowser/ui/settings.html",
            target_url: "gork-ui://settings/close",
            is_main_frame: true,
            is_popup: false,
        }),
        NavigationDecision::HandleGorkUi
    );
    assert_eq!(
        navigation_decision(&NavigationRequest {
            current_url: "gork-ui://interstitial/",
            target_url: "gork-ui://interstitial/back",
            is_main_frame: true,
            is_popup: false,
        }),
        NavigationDecision::HandleGorkUi
    );
}

#[test]
fn popup_blocker_requires_user_gesture_when_enabled() {
    assert_eq!(popup_allowed(true, false), PopupDecision::Block);
    assert_eq!(popup_allowed(true, true), PopupDecision::Allow);
    assert_eq!(popup_allowed(false, false), PopupDecision::Allow);
}

#[test]
fn permission_store_is_origin_scoped_and_skips_private_disk() {
    let dir = temp_dir("perms");
    let mut store = PermissionStore::default();
    store.remember(
        "https://example.com/path",
        PermissionKind::Camera,
        PermissionDecision::Allow,
    );
    assert_eq!(
        store.decision("https://example.com/other", PermissionKind::Camera),
        Some(PermissionDecision::Allow)
    );
    store.save(&dir, true).unwrap();
    assert!(!dir.join("permissions.json").exists());
    store.save(&dir, false).unwrap();
    let loaded = PermissionStore::load(&dir, false);
    assert_eq!(
        loaded.decision("https://example.com/", PermissionKind::Camera),
        Some(PermissionDecision::Allow)
    );
    let private = PermissionStore::load(&dir, true);
    assert!(private.origins.is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn permission_event_encodes_kind_origin_and_request_id() {
    let encoded = encode_permission_event("geolocation", "https://maps.example/path", 42);
    let (kind, origin, id) = parse_permission_event(&encoded).expect("payload");
    assert_eq!(kind, PermissionKind::Geolocation);
    assert_eq!(origin, "https://maps.example/path");
    assert_eq!(id, 42);
    let encoded = encode_permission_event("notification", "https://news.example", 7);
    assert_eq!(
        parse_permission_event(&encoded).unwrap().0,
        PermissionKind::Notifications
    );
    let encoded = encode_permission_event("microphone", "https://meet.example", 9);
    assert_eq!(
        parse_permission_event(&encoded).unwrap().0,
        PermissionKind::Microphone
    );
    assert!(parse_permission_event("https://example.com").is_none());
}

#[test]
fn cookie_exceptions_match_host_only() {
    let exceptions = CookieExceptionStore {
        origins: vec!["https://news.example".into()],
    };
    assert!(!cookie_policy_allows_third_party(
        true,
        "https://other.example",
        &exceptions
    ));
    assert!(cookie_policy_allows_third_party(
        true,
        "https://news.example/path",
        &exceptions
    ));
    assert!(cookie_policy_allows_third_party(
        false,
        "https://other.example",
        &exceptions
    ));
}

#[test]
fn bundled_ui_html_includes_strict_csp() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    for rel in [
        "shell/assets/ui/settings.html",
        "shell/assets/ui/library.html",
        "shell/assets/ui/ask-gork.html",
    ] {
        let html = fs::read_to_string(root.join(rel)).unwrap();
        assert!(html_has_strict_csp(&html), "{rel} missing CSP");
    }
    let injected = inject_strict_csp("<html><head><title>x</title></head></html>");
    assert!(html_has_strict_csp(&injected));
    assert!(html_has_strict_csp(&tls_interstitial_html(
        "example.com",
        "expired",
        "CN=example",
        "CN=CA",
        "2020-2021"
    )));
    assert!(html_has_strict_csp(&https_fallback_html(
        "http://example.com/"
    )));
    assert!(html_has_strict_csp(&permission_prompt_html(
        "https://example.com",
        "camera"
    )));
    assert!(html_has_strict_csp(&cert_picker_html(
        "https://marine.example",
        &[(
            "aabbcc".into(),
            "Jane Doe".into(),
            "DOD CA".into(),
            "2027-01-01".into(),
            true
        )]
    )));
}
