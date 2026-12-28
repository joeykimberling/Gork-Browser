# Gork Browser

Windows-only WebKit browser with a native Rust Win32 shell, a thin C ABI,
and a C++20 WebKit2 backend.

Phase 6 ships the Zen + Liquid Glass v4.0 chrome: an 8 DIP bezel, 214 DIP fused sidebar, floating caption capsule, and both Split View WebKit2 panes painting. The shell is Windows-only.
Platform-independent crates and the C++ core tests also run on Linux. Headless CI
falls back to airy 22–32% luminous glass when optical capture is unavailable.

## Architecture

```
gork-browser.exe          Rust Win32 chrome (windows-rs, D2D/DirectWrite, DWM)
        │  LoadLibrary
        ▼
gork_backend.dll          C ABI facade (backend/include/gork_backend.h)
        │  LoadLibrary
        ▼
gork_engine_wk.dll        WebKit2 C API plugin (WKViewCreate child HWND)
```

- Default search: Kagi (`https://kagi.com/search?q=%s`)
- Zero telemetry; crash/feedback payloads send only after an explicit Send click
- Default chrome: 214 DIP fused Zen sidebar, 8 DIP glass bezel, floating 88×24 caption capsule, no grey header bar
- `Ctrl+Shift+V` toggles horizontal top tabs; `Ctrl+B` / `Ctrl+Alt+C` hides the sidebar
- `Ctrl+L` opens the floating Kagi omnibar; `Ctrl+Shift+F` opens Quick Feedback
- `Ctrl+Alt+S` toggles split view; `Ctrl+Alt+Left` / `Ctrl+Alt+Right` focus a pane
- `Ctrl+Shift+G` opens Glance preview; `Ctrl+Shift+E` expands Glance to a tab; `Esc` closes Glance
- `Ctrl+Shift+P` opens the Passwords autofill dropdown; `Esc` closes it
- `Ctrl+Alt+F` creates a tab folder from the active tab
- `Ctrl+Shift+A` opens Ask Gork; `Esc` dismisses the dropdown
- `Ctrl+N` opens a new window; `Ctrl+Shift+O` / `Ctrl+H` open the Unified Library
- Per-site Boosts, custom shortcuts, local import, Live Folders, and Little Gork windows stay on-device
- `Ctrl+Shift+N` opens a Private Window; `Alt+G` asks Gork about the current selection
- Named containers (`Personal`, `Work`, `Shopping`) isolate cookies and storage; Private Windows keep website data in memory only
- Official `gork-browser.ico` is embedded in `gork-browser.exe`

## Layout

| Path | Role |
| --- | --- |
| `crates/gork-core-types` | CLI, omnibar resolver, tab/layout state, tab sleep, feedback payloads, UIA ids |
| `crates/gork-passwords` | HTTPS origin matching, Apple Passwords CSV import, DPAPI vault |
| `ffi/gork-backend-sys` | `extern "C"` bindings |
| `ffi/gork-backend` | Safe runtime loader for `gork_backend.dll` |
| `shell/` | `gork-browser` Win32 binary |
| `backend/` | CMake C++20 backend + WebKit engine plugin |
| `docs/CI_CONTRACT.md` | Exact build/test commands for Browser Ops |
| `docs/SECURITY_HARDENING.md` | Phase 1 security controls and WebKit SDK gaps |
| `docs/CAC_MTLS_SDK_PATCH.md` | Windows CAC / smart-card mTLS SDK patch and Ops handoff |
| `docs/ADBLOCK.md` | Hybrid adblock-rust + WebKit Content Extensions |

## Build (Windows)

Rust workspace:

```bat
cargo build --workspace --release
cargo test --workspace
```

C++ backend with the stub engine (no WebKit SDK required):

```bat
cmake -S backend -B backend/build -DGORK_USE_STUB_WEBKIT=ON
cmake --build backend/build --config Release
ctest --test-dir backend/build -C Release --output-on-failure
```

C++ backend against upstream WebKit `PORT=Win`:

```bat
cmake -S backend -B backend/build -DGORK_USE_STUB_WEBKIT=OFF -DGORK_WEBKIT_SDK_DIR=C:\webkit-sdk
cmake --build backend/build --config Release
```

Copy `gork_backend.dll` and `gork_engine_wk.dll` next to `gork-browser.exe`.

## CLI

```
gork-browser.exe [--qa-mode] [--user-data-dir=<path>] [--crash-dump-dir=<path>]
                 [--feedback-endpoint=http://127.0.0.1:<port>]
                 [--qa-crash-ui] [--qa-crash-web]
                 [--qa-adblock-verify=<report.json>] [<url>]
```

`--feedback-endpoint`, `--qa-crash-ui`, and `--qa-crash-web` require `--qa-mode`.
There is no `--engine=` flag.

## License

Apache-2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
