# Security Hardening Phase 1

This document records what Gork Browser wired directly against the pinned
Windows WebKit2 SDK (`52009c01cc593c04dfdb76d6c1a9adbdb4cfd0be`) and which
SDK-side gaps remain.

## Wired directly

- Third-party cookie blocking uses
  `kWKHTTPCookieAcceptPolicyOnlyFromMainDocumentDomain` through
  `WKHTTPCookieStoreSetHTTPCookieAcceptPolicy`.
- Intelligent Tracking Prevention is enabled with
  `WKWebsiteDataStoreSetResourceLoadStatisticsEnabled(true)` on persistent,
  container, and ephemeral (`WKWebsiteDataStoreCreateNonPersistentDataStore`)
  stores.
- `WKPageNavigationClient` handles navigation policy, HTTPS-First upgrades,
  `gork-ui://` interception, and authentication challenges.
- `WKPageUIClient` holds geolocation, notification, and user-media requests
  (`WKRetain`) until the shell Allow/Deny response, then calls the matching
  WebKit decision API. Prompts use a Win32 dialog so the active tab is not
  replaced. Stored per-origin decisions are applied without prompting.
- Unsolicited `window.open()` is blocked unless
  `WKNavigationActionHasUnconsumedUserGesture` is true. Popup targets of
  `gork-ui://` or `file://` from web content are rejected.
- TLS server-trust challenges are cancelled. Invalid certificates are never
  bypassed.
- On Windows, curl/WebKit enables `CURLOPT_SSL_OPTIONS` with
  `CURLSSLOPT_NATIVE_CA`, so user-installed DoD / enterprise roots in the
  Windows `ROOT` / `CA` stores are trusted by the OS store. Certificate
  validation stays on (`CURLOPT_SSL_VERIFYPEER` / `VERIFYHOST`).
- Mark-of-the-Web `Zone.Identifier` streams are written for completed
  `http://` / `https://` downloads. Private Windows still write `ZoneId=3`
  and omit `HostUrl` / `ReferrerUrl`.
- Windows Personal (`MY`) store enumeration uses CryptoAPI / CNG. Smart-card
  keys stay on the card; Windows shows the native PIN prompt when a key is
  acquired. No custom PKCS#11 stack is used.
- Passwords / Vault stay instant DPAPI access. There is no Windows Hello lock.

## SDK gaps (honest)

### Client-certificate TLS (CAC / mTLS)

The pinned C API exposes:

- `kWKProtectionSpaceAuthenticationSchemeClientCertificateRequested`
- `WKPageNavigationClient.didReceiveAuthenticationChallenge`
- deprecated `WKCredentialCreateWithCertificateInfo`

The pinned curl network stack does **not** surface TLS client-certificate
requests to the UI process:

- `NetworkDataTaskCurl` handles HTTP auth, proxy auth, and server-trust
  evaluation only.
- `CurlHandle::willSetupSslCtx` installs an SSL verifier and does not set
  `SSL_CTX_set_client_cert_cb` or a Schannel client-cert callback.
- `CurlRequest` can set username/password for HTTP auth; it has no client
  certificate setter.

Gork therefore implements MY-store enumeration, filtering, the in-app picker,
and a session-only origin cache, and hooks the C API challenge path. Completing
the TLS handshake with the chosen CAC certificate requires an SDK patch that:

1. Detects a TLS CertificateRequest in libcurl/OpenSSL.
2. Emits `ClientCertificateRequested` to `didReceiveAuthenticationChallenge`.
3. Accepts a credential that maps to a Windows MY-store cert / CNG key
   (including smart-card providers) without exporting the private key.

Until that patch ships, a site that requires mTLS fails closed after the
picker is shown.

### HSTS response-header ingestion

`WKURLResponse` in the pinned C API exposes URL, MIME type, status,
suggested filename, attachment, and expected length. It does **not** expose
HTTP response headers, so `Strict-Transport-Security` cannot be read from
`WKNavigationResponse`. libcurl HSTS (`CURLOPT_HSTS`) is also not enabled by
the pinned curl handle setup.

Gork still ships a local `hsts.json` store (atomic write, skipped in Private
Windows) and a compact bundled preload list with zero network fetch.
HTTPS-First upgrades public `http://` navigations independently of header
ingestion.

## Guardrails

- Zero telemetry: no startup pings, no remote preload fetch, no OCSP/CRL
  outside OS/WebKit on user navigation.
- ABI stays at version 2. Security exports are optional `GetProcAddress` /
  `dlsym` symbols resolved into the heap-stable `Box<Api>`, including
  `gork_backend_load_html`, `gork_backend_allow_http_host`, and
  `gork_backend_clear_http_hosts`.
- Security interstitials are rendered with `WKPageLoadHTMLString` and a
  `gork-ui://` base URL. Visited hosts are never written to
  `interstitial-live.html`.
- `.github/workflows/` and `scripts/ci/` are unchanged.
