use gork_core_types::{domain_emphasis, resolve_omnibar, OmnibarResolution, KAGI_SEARCH_TEMPLATE};

#[test]
fn default_template_is_kagi() {
    assert_eq!(KAGI_SEARCH_TEMPLATE, "https://kagi.com/search?q=%s");
}

#[test]
fn urls_navigate_directly() {
    assert_eq!(
        resolve_omnibar("https://example.com/path"),
        OmnibarResolution::Url {
            url: "https://example.com/path".into()
        }
    );
    assert_eq!(
        resolve_omnibar("example.com/docs"),
        OmnibarResolution::Url {
            url: "https://example.com/docs".into()
        }
    );
    assert_eq!(
        resolve_omnibar("localhost:8080/smoke.html"),
        OmnibarResolution::Url {
            url: "https://localhost:8080/smoke.html".into()
        }
    );
}

#[test]
fn localhost_http_fixture_keeps_explicit_scheme() {
    assert_eq!(
        resolve_omnibar("http://127.0.0.1:8080/smoke.html")
            .target_url()
            .unwrap(),
        "http://127.0.0.1:8080/smoke.html"
    );
}

#[test]
fn search_queries_route_to_kagi_only() {
    let resolved = resolve_omnibar("qa test");
    match resolved {
        OmnibarResolution::Search { query, url } => {
            assert_eq!(query, "qa test");
            assert_eq!(url, "https://kagi.com/search?q=qa%20test");
        }
        other => panic!("expected search, got {other:?}"),
    }
}

#[test]
fn kagi_bangs_stay_on_kagi() {
    let resolved = resolve_omnibar("!w rust");
    match resolved {
        OmnibarResolution::Bang { bang, query, url } => {
            assert_eq!(bang, "w");
            assert_eq!(query, "rust");
            assert!(url.starts_with("https://kagi.com/search?q="));
            assert!(!url.contains("google."));
        }
        other => panic!("expected bang, got {other:?}"),
    }
}

#[test]
fn typing_without_enter_is_resolver_only() {
    // The resolver never performs network I/O; callers decide when to navigate.
    let resolved = resolve_omnibar("qa test");
    assert!(resolved.is_search());
}

#[test]
fn domain_emphasis_splits_host_and_path() {
    let (host, rest) = domain_emphasis("https://example.com/path");
    assert_eq!(host, "example.com");
    assert_eq!(rest, "/path");
}
