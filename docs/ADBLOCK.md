# Hybrid adblocker (Phase 10b)

Gork Browser blocks ads and trackers with a hybrid pipeline:

1. **brave/adblock-rust** (`adblock` 0.9.4, MPL-2.0) matches ABP/uBO rules, cosmetics, `$removeparam`, and allowlist exceptions.
2. **WebKit Content Extensions** apply compiled Safari-style JSON through `WKUserContentExtensionStoreCompile` / `WKUserContentControllerAddUserContentFilter` on the pinned Windows SDK built with `-DENABLE_CONTENT_EXTENSIONS=ON`.
3. Cosmetic CSS is injected with a per-origin document-start user script.

## Zero telemetry

- Bundled starter lists live in `crates/gork-adblock/lists/*.txt.gz` and decode in memory. Gzip keeps real EasyList/EasyPrivacy hostnames out of the shipped `gork-browser.exe` string table.
- Nothing is fetched on startup, idle, or a timer.
- Filter lists refresh **only** when the user clicks **Refresh filter lists**.
- Refresh is `https://`-only, capped at 8 MiB per list, and runs on a detached worker so shutdown never `join()`s the UI thread.
- `qa-zero-telemetry` must still report `attributed=0`, `attributed_dns=0`, and `requests.json: []`.

## Shield modes

| Mode | Behavior |
| --- | --- |
| Off | No network blocking, cosmetics, or param stripping |
| Standard (default) | EasyList-style ads, EasyPrivacy trackers, `$removeparam` |
| Aggressive | Standard plus cookie/annoyance rules |

Global default and per-site overrides persist atomically in `<user_data_dir>/adblock.json`. Private Windows keep overrides in memory only and never write `adblock.json`, engine cache, or visited domains.

The sidebar Shield indicator opens an in-memory popover with the current tab's mode, blocked count, and blocked domains. Clicking Shield again cycles the per-site mode. Counts reset on navigation and are discarded when the tab closes.

## Settings

`gork-ui://settings` exposes:

- Global Shield selector
- Per-site override list
- Custom filter list URLs (`https://` only) with enable/disable
- Custom ABP/uBO rules textarea
- Manual **Refresh filter lists** button

## Local verification (no external network)

```bash
cargo test -p gork-adblock --test hybrid
```

`loopback_fixture_blocks_when_shield_on_and_allows_when_off` starts a `127.0.0.1` HTTP fixture that serves:

- `/qa-adblock.html` with `<div class="ad-banner">`, `/ads/ad-banner.js`, `/ads/tracking-pixel.gif`, and `fetch('/ads/tracker')`
- matching bundled path rules

The test proves Standard/Aggressive blocks those requests and hides `.ad-banner`, and that a per-site Off override allows them. The fixture never leaves loopback.

C++ stub coverage:

```bash
cmake -S backend -B backend/build -DGORK_USE_STUB_WEBKIT=ON
cmake --build backend/build
ctest --test-dir backend/build --output-on-failure
```

`gork_adblock_phase10b_tests` checks the optional ABI 2 exports: Shield mode, content-blocker JSON, URL rewrite, per-view stats.

## Real WebKit2

On Windows with the content-extensions SDK, the shell pushes compiled JSON to the backend. The real plugin resolves:

- `WKUserContentExtensionStoreCreate`
- `WKUserContentExtensionStoreCompile`
- `WKUserContentControllerAddUserContentFilter`
- `WKUserContentControllerAddUserScript`

Private Windows do not compile into the on-disk WebKit store. They reuse the process-wide compiled `WKUserContentFilterRef` when the JSON matches, or compile in memory, so native content blocking still applies with zero disk writes.

## Real WebKit2 QA

```
gork-browser.exe --qa-adblock-verify <report.json>
```

This mode starts a `127.0.0.1` fixture, loads it in real WebKit2 under Shield Standard, asserts the ad script/image/fetch are blocked and `.ad-banner` is hidden, then repeats with Shield Off and asserts the resources load and the banner is visible. The JSON report includes per-check booleans, blocked counts, server-observed paths, and `passed`. Exit code is `0` on pass.
