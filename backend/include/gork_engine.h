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

typedef void (*GorkEngineGlanceFn)(void* user, GorkHwnd view, const char* url);
typedef void (*GorkEngineDownloadFn)(
    void* user,
    uint64_t download_id,
    int state,
    const char* url,
    const char* filename,
    const char* path,
    uint64_t received,
    uint64_t total);
typedef void (*GorkEngineMediaFn)(void* user, GorkHwnd view, int audible, int muted);

GORK_ENGINE_API void GorkEngineSetGlanceCallback(
    GorkEngine* engine,
    GorkEngineGlanceFn callback,
    void* user);
GORK_ENGINE_API void GorkEngineSetDownloadCallback(
    GorkEngine* engine,
    GorkEngineDownloadFn callback,
    void* user);
GORK_ENGINE_API void GorkEngineSetMediaCallback(
    GorkEngine* engine,
    GorkEngineMediaFn callback,
    void* user);
GORK_ENGINE_API void GorkEngineSetQaMode(GorkEngine* engine, int qa_mode);
GORK_ENGINE_API int GorkEngineCancelDownload(GorkEngine* engine, uint64_t download_id);
GORK_ENGINE_API int GorkEngineSetViewMuted(GorkEngine* engine, GorkHwnd view, int muted);
GORK_ENGINE_API int GorkEngineViewIsMuted(GorkEngine* engine, GorkHwnd view);
GORK_ENGINE_API int GorkEngineViewIsAudible(GorkEngine* engine, GorkHwnd view);
GORK_ENGINE_API int GorkEngineMediaPlayPause(GorkEngine* engine, GorkHwnd view);
GORK_ENGINE_API int GorkEngineRefreshMediaState(GorkEngine* engine, GorkHwnd view);

typedef void (*GorkEngineJsResultFn)(void* user, GorkHwnd view, const char* utf8);
typedef void (*GorkEngineScriptMessageFn)(
    void* user,
    GorkHwnd view,
    const char* name,
    const char* body_utf8);

GORK_ENGINE_API GorkHwnd GorkEngineCreateViewEx(
    GorkEngine* engine,
    GorkHwnd parent,
    const char* url,
    const GorkViewCallbacks* callbacks,
    const char* container_id,
    int private_mode);
GORK_ENGINE_API void GorkEngineSetPrivateMode(GorkEngine* engine, int private_mode);
GORK_ENGINE_API int GorkEngineEvaluateJavaScriptAsync(
    GorkEngine* engine,
    GorkHwnd view,
    const char* script_utf8,
    GorkEngineJsResultFn callback,
    void* user);
GORK_ENGINE_API void GorkEngineSetScriptMessageCallback(
    GorkEngine* engine,
    GorkEngineScriptMessageFn callback,
    void* user);
GORK_ENGINE_API void GorkEngineSetLoginCaptureEnabled(GorkEngine* engine, int enabled);
GORK_ENGINE_API int GorkEngineAutofillTotp(
    GorkEngine* engine,
    GorkHwnd view,
    const char* code_utf8,
    const char* expected_origin_utf8);

typedef void (*GorkEngineSecurityFn)(
    void* user,
    GorkHwnd view,
    int kind,
    const char* payload_utf8);

GORK_ENGINE_API void GorkEngineSetSecurityCallback(
    GorkEngine* engine,
    GorkEngineSecurityFn callback,
    void* user);
GORK_ENGINE_API void GorkEngineSetSecurityFlags(
    GorkEngine* engine,
    int https_first,
    int block_third_party_cookies,
    int block_popups);
GORK_ENGINE_API int GorkEngineSecurityRespond(
    GorkEngine* engine,
    uint64_t request_id,
    int decision,
    const char* extra_utf8);
GORK_ENGINE_API int GorkEngineLoadHtml(
    GorkEngine* engine,
    GorkHwnd view,
    const char* html_utf8,
    const char* base_url_utf8);
GORK_ENGINE_API void GorkEngineAllowHttpHost(GorkEngine* engine, const char* host_utf8);
GORK_ENGINE_API void GorkEngineClearHttpHosts(GorkEngine* engine);
GORK_ENGINE_API int GorkEngineClientCertificateMtlsAvailable(GorkEngine* engine);

GORK_ENGINE_API void GorkEngineSetAdblockShieldMode(GorkEngine* engine, int mode);
GORK_ENGINE_API int GorkEngineAdblockShieldMode(GorkEngine* engine);
GORK_ENGINE_API int GorkEngineSetContentBlockerJson(GorkEngine* engine, const char* json_utf8);
GORK_ENGINE_API int GorkEngineSetViewAdblock(
    GorkEngine* engine,
    GorkHwnd view,
    int mode,
    const char* cosmetic_css_utf8,
    const char* cosmetic_script_utf8);
GORK_ENGINE_API unsigned GorkEngineViewBlockedCount(GorkEngine* engine, GorkHwnd view);
GORK_ENGINE_API int GorkEngineViewBlockedDomains(
    GorkEngine* engine,
    GorkHwnd view,
    char* out_buf,
    uint32_t out_buf_len);
GORK_ENGINE_API int GorkEngineRewriteAdblockUrl(
    GorkEngine* engine,
    const char* url_utf8,
    char* out_buf,
    uint32_t out_buf_len);
GORK_ENGINE_API void GorkEngineResetViewAdblockStats(GorkEngine* engine, GorkHwnd view);

#ifdef __cplusplus
}
#endif
