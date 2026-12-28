# Windows CAC / Smart-Card mTLS SDK Patch

This document is the Browser Ops handoff for completing DoD / Marine OnLine
client-certificate TLS in Gork Browser.

The pinned Windows WebKit revision is
`52009c01cc593c04dfdb76d6c1a9adbdb4cfd0be` (`PORT=Win`, libcurl + OpenSSL).
Windows CI today still restores the existing unpatched SDK
(`e95ddcc346e6`). Gork therefore resolves the new `WebKit2.dll` exports with
`GetProcAddress` and fails closed until Ops rebuilds the SDK with this patch.

## Patch file

```
patches/webkit/0001-windows-cac-mtls-client-certificate.patch
```

Apply it to a clean checkout of the pinned WebKit tree **after** clone/fetch
and **before** CMake configure:

```bat
cd /d D:\WebKit
git apply --check C:\path\to\Gork-Browser\patches\webkit\0001-windows-cac-mtls-client-certificate.patch
git apply C:\path\to\Gork-Browser\patches\webkit\0001-windows-cac-mtls-client-certificate.patch
```

Wire those two commands into `scripts/ci/build-webkit-sdk.ps1` immediately
after `git checkout --force FETCH_HEAD` (and the existing CONTENT_EXTENSIONS
repairs). Do not change TLS verification flags. The patch keeps
`CURLOPT_SSL_VERIFYPEER`, `CURLOPT_SSL_VERIFYHOST`, and
`CURLSSLOPT_NATIVE_CA` so user-installed DoD roots in the Windows `ROOT` /
`CA` stores stay trusted.

`.github/workflows/` and `scripts/ci/` are intentionally unchanged in this
PR. After Ops adds the `git apply` step, bump the SDK key inputs so CI
publishes a new asset instead of reusing `e95ddcc346e6`.

## What the patch changes

1. `CurlHandle::willSetupSslCtx` installs `SSL_CTX_set_cert_cb`.
2. The callback records the server CertificateRequest and acceptable CA /
   issuer DN hints from `SSL_get_client_CA_list`.
3. If no thumbprint has been selected, the handshake fails and
   `NetworkDataTaskCurl` emits
   `ClientCertificateRequested` through the existing
   `didReceiveAuthenticationChallenge` C API. HTTP Basic / Digest / NTLM
   and ordinary HTTPS are unchanged.
4. The UI process answers with
   `WKCredentialCreateWithWindowsStoreThumbprint` (SHA-1 of a `MY`-store
   cert). The network process looks the certificate up again, installs
   the leaf with `SSL_use_certificate` / `SSL_use_PrivateKey`, then
   attaches intermediate DoD CA certificates (self-signed roots omitted).
   Signing uses `NCryptSignHash` or `CryptSignHash`: PKCS#1 v1.5 for TLS
   1.2 RSA, `BCRYPT_PAD_PSS` for TLS 1.3 RSA-PSS, and unpadded ECDSA
   `r||s` converted to ASN.1 for OpenSSL. Private keys are never
   exported, so ActivClient and the inbox CAC minidriver can show the
   native Windows PIN prompt.
5. Cancel, missing thumbprint, or a failed store lookup fails closed.
   The shell picker is a Win32 modal dialog so the paused provisional
   navigation is not replaced while the user chooses a certificate.

## WebKit2.dll exports to verify

After the patched SDK is built:

```bat
dumpbin /exports webkit-sdk-stage\bin\WebKit2.dll | findstr ClientCertificate
dumpbin /exports webkit-sdk-stage\bin\WebKit2.dll | findstr WindowsStoreThumbprint
```

Required symbols:

- `WKWindowsClientCertificateIsAvailable`
- `WKCredentialCreateWithWindowsStoreThumbprint`
- `WKAuthenticationDecisionListenerUseWindowsClientCertificate`

## Runtime wiring

```
TLS CertificateRequest
  -> patched libcurl / OpenSSL client-cert callback
  -> NetworkDataTaskCurl ClientCertificateRequested
  -> WKPageNavigationClient didReceiveAuthenticationChallenge
  -> gork_engine_wk (GetProcAddress; fail closed if exports are missing)
  -> shell MY-store enumeration (gork-certs) + Win32 modal SHA-1 picker
  -> session-only per-origin cache (cleared on Private Window close)
  -> gork_backend_security_respond(request_id, allow, thumbprint)
  -> WKAuthenticationDecisionListenerUseWindowsClientCertificate
  -> CNG / CryptoAPI signing
  -> TLS handshake completes
```

ABI remains version 2. The new engine/backend symbols are optional
`GetProcAddress` exports:

- `GorkEngineClientCertificateMtlsAvailable`
- `gork_backend_client_certificate_mtls_available`

## Verification matrix

| Check | Now (unpatched SDK `e95ddcc346e6`) | After Ops rebuild + live CAC on JoesRig |
| --- | --- | --- |
| `cargo fmt` / clippy / `cargo test --workspace` | Yes | Yes |
| Stub `ctest` C-ABI round-trip, thumbprint validation, cancel fail-closed | Yes | Yes |
| Real engine compiles against the current SDK | Yes (`GetProcAddress`, capability `0`) | Yes |
| Picker + MY-store enumeration | Yes | Yes |
| Unpatched SDK mTLS handshake | Fail closed | n/a |
| Patched SDK exports present | No | `dumpbin` as above |
| End-to-end CAC / Marine OnLine login | No | Yes, with native PIN prompt |
| TLS server certificate validation | Never bypassed | Never bypassed |
| Private key / PIN persistence | Never | Never |

## Guardrails

- Zero telemetry.
- No Windows Hello lock.
- Never disable peer or host verification.
- Never export or persist private keys or PINs.
