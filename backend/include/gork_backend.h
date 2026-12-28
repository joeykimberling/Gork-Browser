#pragma once

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#if defined(_WIN32)
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>
typedef HWND GorkHwnd;
#  if defined(GORK_BACKEND_EXPORTS)
#    define GORK_API __declspec(dllexport)
#  else
#    define GORK_API
#  endif
#else
typedef void* GorkHwnd;
#  define GORK_API
#endif

#define GORK_BACKEND_ABI_VERSION 2

typedef struct GorkBackend GorkBackend;

typedef struct GorkBackendConfig {
    uint32_t abi_version;
    const char* user_data_dir;
    const char* crash_dump_dir;
    int qa_mode;
    const char* initial_url;
} GorkBackendConfig;

typedef struct GorkViewCallbacks {
    void (*on_title_changed)(void* user, const char* title);
    void (*on_url_changed)(void* user, const char* url);
    void (*on_loading_changed)(void* user, int loading, double progress);
    void* user;
} GorkViewCallbacks;

typedef struct GorkViewRect {
    int32_t x;
    int32_t y;
    int32_t width;
    int32_t height;
} GorkViewRect;

GORK_API uint32_t gork_backend_abi_version(void);
GORK_API const char* gork_backend_version(void);
GORK_API const char* gork_backend_webkit_version(void);

GORK_API GorkBackend* gork_backend_create(const GorkBackendConfig* config);
GORK_API void gork_backend_destroy(GorkBackend* backend);

GORK_API GorkHwnd gork_backend_create_view(
    GorkBackend* backend,
    GorkHwnd parent,
    const char* url,
    const GorkViewCallbacks* callbacks);
GORK_API void gork_backend_destroy_view(GorkBackend* backend, GorkHwnd view);
GORK_API void gork_backend_resize_view(GorkBackend* backend, GorkHwnd view, GorkViewRect rect);

GORK_API int gork_backend_load_url(GorkBackend* backend, GorkHwnd view, const char* url);
GORK_API void gork_backend_go_back(GorkBackend* backend, GorkHwnd view);
GORK_API void gork_backend_go_forward(GorkBackend* backend, GorkHwnd view);
GORK_API void gork_backend_reload(GorkBackend* backend, GorkHwnd view, int bypass_cache);
GORK_API void gork_backend_stop(GorkBackend* backend, GorkHwnd view);

GORK_API void gork_backend_sleep_view(GorkBackend* backend, GorkHwnd view);
GORK_API void gork_backend_wake_view(GorkBackend* backend, GorkHwnd view);
GORK_API GorkHwnd gork_backend_wake_view_hwnd(GorkBackend* backend, GorkHwnd view);
GORK_API GorkHwnd gork_backend_live_view(GorkBackend* backend, GorkHwnd view);
GORK_API int gork_backend_view_is_sleeping(GorkBackend* backend, GorkHwnd view);
GORK_API int gork_backend_view_is_loading(GorkBackend* backend, GorkHwnd view);
GORK_API void gork_backend_set_view_focused(GorkBackend* backend, GorkHwnd view, int focused);
GORK_API void gork_backend_set_idle_threshold_ms(GorkBackend* backend, uint32_t idle_threshold_ms);

GORK_API int gork_backend_write_minidump(const char* dump_dir, int qa_mode);
GORK_API void gork_backend_tick_idle(GorkBackend* backend, uint32_t elapsed_ms);

GORK_API void gork_backend_set_adblock_enabled(GorkBackend* backend, int enabled);
GORK_API int gork_backend_adblock_enabled(GorkBackend* backend);
GORK_API int gork_backend_set_adblock_domains(GorkBackend* backend, const char* newline_separated);
GORK_API int gork_backend_url_is_blocked(GorkBackend* backend, const char* url);
GORK_API int gork_backend_last_reload_bypass_cache(GorkBackend* backend, GorkHwnd view);

/* On-demand bounded page text. Call only after an explicit This Page Ask Gork action.
   max_chars is capped at 16384. Returns bytes written excluding NUL, or -1 on error. */
GORK_API int gork_extract_page_context(
    GorkBackend* handle,
    GorkHwnd view,
    uint32_t max_chars,
    char* out_buf,
    uint32_t out_buf_len);

/* Fill username/password on explicit user selection only. Never call on page load.
   expected_origin_utf8 is the normalized https://host[:port] of the active tab.
   Returns 1 on success, 0 on invalid handle or arguments. */
GORK_API void gork_backend_present_view(GorkBackend* backend, GorkHwnd view);
GORK_API int gork_backend_set_page_zoom(GorkBackend* backend, GorkHwnd view, double zoom);
GORK_API double gork_backend_get_page_zoom(GorkBackend* backend, GorkHwnd view);
GORK_API int gork_backend_find_in_page(
    GorkBackend* backend,
    GorkHwnd view,
    const char* query_utf8,
    int forward,
    int match_case);
GORK_API unsigned gork_backend_find_match_count(GorkBackend* backend, GorkHwnd view);
GORK_API void gork_backend_hide_find_ui(GorkBackend* backend, GorkHwnd view);
typedef void (*GorkFindCountFn)(void* user, unsigned count, unsigned generation);
GORK_API void gork_backend_set_find_count_callback(
    GorkBackend* backend,
    GorkFindCountFn callback,
    void* user);

GORK_API int gork_autofill_credentials(
    GorkBackend* handle,
    GorkHwnd view,
    const char* username_utf8,
    const char* password_utf8,
    const char* expected_origin_utf8);

/* Optional Phase 9 exports. Loaded with GetProcAddress so ABI 2 stays stable. */
typedef void (*GorkGlanceRequestFn)(void* user, GorkHwnd view, const char* url);
typedef void (*GorkDownloadEventFn)(
    void* user,
    uint64_t download_id,
    int state,
    const char* url,
    const char* filename,
    const char* path,
    uint64_t received,
    uint64_t total);
typedef void (*GorkMediaEventFn)(void* user, GorkHwnd view, int audible, int muted);

GORK_API void gork_backend_set_glance_callback(
    GorkBackend* backend,
    GorkGlanceRequestFn callback,
    void* user);
GORK_API void gork_backend_set_download_callback(
    GorkBackend* backend,
    GorkDownloadEventFn callback,
    void* user);
GORK_API void gork_backend_set_media_callback(
    GorkBackend* backend,
    GorkMediaEventFn callback,
    void* user);
GORK_API int gork_backend_cancel_download(GorkBackend* backend, uint64_t download_id);
GORK_API int gork_backend_set_view_muted(GorkBackend* backend, GorkHwnd view, int muted);
GORK_API int gork_backend_view_is_muted(GorkBackend* backend, GorkHwnd view);
GORK_API int gork_backend_view_is_audible(GorkBackend* backend, GorkHwnd view);
GORK_API int gork_backend_media_play_pause(GorkBackend* backend, GorkHwnd view);
GORK_API int gork_backend_refresh_media_state(GorkBackend* backend, GorkHwnd view);

/* Optional Phase 10a exports. Loaded with GetProcAddress so ABI 2 stays stable. */
typedef void (*GorkJsResultFn)(void* user, GorkHwnd view, const char* utf8);
typedef void (*GorkScriptMessageFn)(void* user, GorkHwnd view, const char* name, const char* body_utf8);

GORK_API GorkHwnd gork_backend_create_view_ex(
    GorkBackend* backend,
    GorkHwnd parent,
    const char* url,
    const GorkViewCallbacks* callbacks,
    const char* container_id,
    int private_mode);
GORK_API void gork_backend_set_private_mode(GorkBackend* backend, int private_mode);
GORK_API int gork_backend_evaluate_javascript_async(
    GorkBackend* backend,
    GorkHwnd view,
    const char* script_utf8,
    GorkJsResultFn callback,
    void* user);
GORK_API void gork_backend_set_script_message_callback(
    GorkBackend* backend,
    GorkScriptMessageFn callback,
    void* user);
GORK_API void gork_backend_set_login_capture_enabled(GorkBackend* backend, int enabled);
GORK_API int gork_backend_autofill_totp(
    GorkBackend* backend,
    GorkHwnd view,
    const char* code_utf8,
    const char* expected_origin_utf8);

/* Optional Phase Security Hardening exports. Loaded with GetProcAddress so ABI 2 stays stable. */
typedef void (*GorkSecurityEventFn)(
    void* user,
    GorkHwnd view,
    int kind,
    const char* payload_utf8);

GORK_API void gork_backend_set_security_callback(
    GorkBackend* backend,
    GorkSecurityEventFn callback,
    void* user);
GORK_API void gork_backend_set_security_flags(
    GorkBackend* backend,
    int https_first,
    int block_third_party_cookies,
    int block_popups);
GORK_API int gork_backend_security_respond(
    GorkBackend* backend,
    uint64_t request_id,
    int decision,
    const char* extra_utf8);
GORK_API int gork_backend_load_html(
    GorkBackend* backend,
    GorkHwnd view,
    const char* html_utf8,
    const char* base_url_utf8);
GORK_API void gork_backend_allow_http_host(GorkBackend* backend, const char* host_utf8);
GORK_API void gork_backend_clear_http_hosts(GorkBackend* backend);
GORK_API int gork_backend_client_certificate_mtls_available(GorkBackend* backend);

/* Optional Phase 10b exports. Loaded with GetProcAddress so ABI 2 stays stable. */
GORK_API void gork_backend_set_adblock_shield_mode(GorkBackend* backend, int mode);
GORK_API int gork_backend_adblock_shield_mode(GorkBackend* backend);
GORK_API int gork_backend_set_content_blocker_json(GorkBackend* backend, const char* json_utf8);
GORK_API int gork_backend_set_view_adblock(
    GorkBackend* backend,
    GorkHwnd view,
    int mode,
    const char* cosmetic_css_utf8,
    const char* cosmetic_script_utf8);
GORK_API unsigned gork_backend_view_blocked_count(GorkBackend* backend, GorkHwnd view);
GORK_API int gork_backend_view_blocked_domains(
    GorkBackend* backend,
    GorkHwnd view,
    char* out_buf,
    uint32_t out_buf_len);
GORK_API int gork_backend_rewrite_adblock_url(
    GorkBackend* backend,
    const char* url_utf8,
    char* out_buf,
    uint32_t out_buf_len);
GORK_API void gork_backend_reset_view_adblock_stats(GorkBackend* backend, GorkHwnd view);

#ifdef __cplusplus
}
#endif
