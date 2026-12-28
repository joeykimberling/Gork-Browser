# Gork Browser CI contract (Phase 2)

Browser Ops owns `.github/workflows/`. This file is the build/test contract
those workflows should call. Do not assume extra flags.

## Artifacts

| Artifact | Produced by |
| --- | --- |
| `gork-browser.exe` | `cargo build -p gork-browser --release` |
| `gork_backend.dll` | CMake target `gork_backend` (production; ignores `GORK_ENGINE_DLL`) |
| `gork_engine_wk.dll` | CMake target `gork_engine_wk` |
| `gork_engine_stub.dll` | Test-only CMake target `gork_engine_stub` (not packaged) |
| `gork_backend_test.dll` | Test-only CMake target `gork_backend_test` under `tests/` (defines `GORK_ALLOW_ENGINE_OVERRIDE`; not packaged) |

Place both DLLs next to `gork-browser.exe`. The shell loads them with
`LoadLibrary`; it does not link them at compile time.

Backend and engine ABI version is `2` (`GORK_BACKEND_ABI_VERSION` and
`GORK_ENGINE_ABI_VERSION`). Runtime checks reject ABI version `1`.

Default profile directory when `--user-data-dir` is omitted:
`%LOCALAPPDATA%\GorkBrowser`.

## Linux / any host: Rust checks

These crates are platform-independent or cfg-gated and must pass on Linux
and `windows-latest`:

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Covered tests include CLI/QA flags, Kagi omnibar resolution, tab/layout
state, tab-sleep policy, feedback payload redaction, UIA id constants,
FFI ABI layout, and the zero-telemetry static scan.

## Windows: C++ backend

Stub engine (no WebKit SDK):

```bat
cmake -S backend -B backend/build -G "Visual Studio 17 2022" -A x64 -DGORK_USE_STUB_WEBKIT=ON
cmake --build backend/build --config Release
ctest --test-dir backend/build -C Release --output-on-failure
```

Ninja + clang-cl is also supported:

```bat
cmake -S backend -B backend/build -G Ninja -DCMAKE_CXX_COMPILER=clang-cl -DGORK_USE_STUB_WEBKIT=ON
cmake --build backend/build
ctest --test-dir backend/build --output-on-failure
```

Real upstream WebKit `PORT=Win`:

```bat
cmake -S backend -B backend/build -G "Visual Studio 17 2022" -A x64 ^
  -DGORK_USE_STUB_WEBKIT=OFF ^
  -DGORK_WEBKIT_SDK_DIR=%WEBKIT_SDK%
cmake --build backend/build --config Release
```

`GORK_WEBKIT_SDK_DIR` must contain `include/WebKit/` headers and `lib/WebKit2.lib`.
Passing `-DGORK_WEBKIT_SDK_DIR` selects the real plugin even if the stub option
default is still ON, matching the Windows CI job that restores the keyed SDK.

Linux can compile the stub backend and `gork_core_tests` with GCC/Clang:

```bash
cmake -S backend -B backend/build -DGORK_USE_STUB_WEBKIT=ON
cmake --build backend/build
ctest --test-dir backend/build --output-on-failure
```

## CLI flags the QA harness may pass

| Flag | Notes |
| --- | --- |
| `--qa-mode` | Disables modal crash/backend `MessageBox` dialogs |
| `--user-data-dir=<path>` | Isolated profile |
| `--crash-dump-dir=<path>` | Local minidump directory |
| `<url>` | Positional first navigation |
| `--feedback-endpoint=http://127.0.0.1:<port>` | QA-only; requires `--qa-mode` |
| `--qa-crash-ui` | QA-only UI crash hook; requires `--qa-mode` |
| `--qa-crash-web` | QA-only web crash hook; requires `--qa-mode` |
| `--qa-adblock-verify=<report.json>` | Loopback WebKit2 adblock QA; writes a JSON report and exits 0 on pass |

`--engine=` is rejected.

## UIA AutomationIds

`OmnibarInput`, `VerticalTabStrip`, `HorizontalTabStrip`, `NewTabButton`,
`TabLayoutToggle`, `FeedbackButton`, `FeedbackModal`, `FeedbackSendButton`,
`CrashRecoveryBanner`, `CrashReportReviewButton`.

Stable Win32 control ids live in `gork_core_types::uia::control_id`.

## RAM audit checkpoints

The shell and backend expose idle tab sleep (`TabSleepController`) and
WebKit memory caps (`WebKitMemoryConfig`: DocumentViewer cache model,
disabled page cache, no process prewarm, idle JS/resource trim) so QA can sample:

1. R1a / R1b cold idle
2. R2 active single tab
3. R3 five active tabs
4. R4 post-close reclaim

Until a `windows-latest` baseline exists, RAM status stays `record_only`.

## Out of scope for this contract

- `.github/workflows/` YAML (Ops)
- Shipping a WebKit SDK Release asset
- Linux desktop or macOS shells
