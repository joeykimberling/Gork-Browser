#pragma once

#include "gork_backend.h"

#ifdef __cplusplus
extern "C" {
#endif

#define GORK_ENGINE_ABI_VERSION 2

typedef struct GorkEngine GorkEngine;

typedef struct GorkEngineVTable {
    uint32_t abi_version;
    GorkEngine* (*create)(const char* user_data_dir);
    void (*destroy)(GorkEngine* engine);
    GorkHwnd (*create_view)(GorkEngine* engine, GorkHwnd parent, const char* url, const GorkViewCallbacks* callbacks);
    void (*destroy_view)(GorkEngine* engine, GorkHwnd view);
    void (*resize_view)(GorkEngine* engine, GorkHwnd view, GorkViewRect rect);
    int (*load_url)(GorkEngine* engine, GorkHwnd view, const char* url);
    void (*go_back)(GorkEngine* engine, GorkHwnd view);
    void (*go_forward)(GorkEngine* engine, GorkHwnd view);
    void (*reload)(GorkEngine* engine, GorkHwnd view, int bypass_cache);
    void (*stop)(GorkEngine* engine, GorkHwnd view);
    void (*sleep_view)(GorkEngine* engine, GorkHwnd view);
    GorkHwnd (*wake_view)(GorkEngine* engine, GorkHwnd view);
    int (*view_is_sleeping)(GorkEngine* engine, GorkHwnd view);
    int (*view_is_loading)(GorkEngine* engine, GorkHwnd view);
    const char* (*webkit_version)(void);
    void (*set_adblock_enabled)(GorkEngine* engine, int enabled);
    void (*set_adblock_domains)(GorkEngine* engine, const char* newline_separated);
    int (*url_is_blocked)(GorkEngine* engine, const char* url);
    int (*last_reload_bypass_cache)(GorkEngine* engine, GorkHwnd view);
    int (*extract_page_context)(GorkEngine* engine, GorkHwnd view, uint32_t max_chars, char* out_buf, uint32_t out_buf_len);
    int (*autofill_credentials)(GorkEngine* engine, GorkHwnd view, const char* username_utf8, const char* password_utf8, const char* expected_origin_utf8);
    void (*trim_memory)(GorkEngine* engine);
} GorkEngineVTable;

#if defined(_WIN32) && defined(GORK_ENGINE_EXPORTS)
#  define GORK_ENGINE_API __declspec(dllexport)
#else
#  define GORK_ENGINE_API
#endif

/* Single plugin export. WebKit-only; there is no CEF/Blink counterpart. */
GORK_ENGINE_API const GorkEngineVTable* GorkCreateEngine(void);

/* Optional daily-driver exports. Loaded with GetProcAddress so ABI 2 stays stable. */
GORK_ENGINE_API void GorkEnginePresentView(GorkEngine* engine, GorkHwnd view);
GORK_ENGINE_API int GorkEngineSetPageZoom(GorkEngine* engine, GorkHwnd view, double zoom);
GORK_ENGINE_API double GorkEngineGetPageZoom(GorkEngine* engine, GorkHwnd view);
GORK_ENGINE_API int GorkEngineFindInPage(
    GorkEngine* engine,
    GorkHwnd view,
    const char* query_utf8,
    int forward,
    int match_case);
GORK_ENGINE_API unsigned GorkEngineFindMatchCount(GorkEngine* engine, GorkHwnd view);
GORK_ENGINE_API void GorkEngineHideFindUi(GorkEngine* engine, GorkHwnd view);
typedef void (*GorkFindCountFn)(void* user, unsigned count, unsigned generation);
GORK_ENGINE_API void GorkEngineSetFindCountCallback(
    GorkEngine* engine,
    GorkFindCountFn callback,
    void* user);

#ifdef __cplusplus
}
#endif
