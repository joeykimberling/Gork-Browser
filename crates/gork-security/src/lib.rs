//! Platform-independent security policy for Gork Browser.
//!
//! This crate never opens sockets, never fetches remote lists, and never
//! talks to OCSP/CRL endpoints. Callers persist stores only when the window
//! is not a Private Window.

pub mod certs;
pub mod cookies;
pub mod csp;
pub mod hsts;
pub mod https_first;
pub mod interstitial;
pub mod motw;
pub mod navigation;
pub mod permissions;
pub mod popups;
pub mod risky_download;

pub use certs::{
    cert_by_thumbprint, cert_matches_request, filter_client_certificates,
    reuse_cached_client_certificate, ClientCertFilter, ClientCertInfo, ClientCertSessionCache,
    CLIENT_AUTH_EKU,
};
pub use cookies::{cookie_policy_allows_third_party, CookieExceptionStore};
pub use csp::{html_has_strict_csp, inject_strict_csp, GORK_UI_CSP, GORK_UI_CSP_META};
pub use hsts::{bundled_hsts_preload, parse_sts_header, HstsEntry, HstsStore, HSTS_FILE};
pub use https_first::{
    https_first_exempt_host, https_http_fallback_allowed, rewrite_http_to_https, upgrade_http_url,
    HttpsFirstDecision, HttpsFirstSession,
};
pub use interstitial::{
    cert_picker_html, https_fallback_html, https_fallback_html_with_http, permission_prompt_html,
    tls_interstitial_html,
};
pub use motw::{format_zone_identifier, motw_should_apply, sanitize_motw_url, MOTW_ZONE_ID};
pub use navigation::{
    is_bundled_ui_file, is_file_url, is_gork_ui, is_trusted_internal_caller, navigation_decision,
    NavigationDecision, NavigationRequest,
};
pub use permissions::{
    encode_permission_event, parse_permission_event, PermissionDecision, PermissionKind,
    PermissionStore, PERMISSIONS_FILE,
};
pub use popups::{popup_allowed, PopupDecision};
pub use risky_download::{is_risky_download, RISKY_DOWNLOAD_EXTENSIONS};
