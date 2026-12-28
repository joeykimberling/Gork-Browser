#include "engine_internal.h"

#include <atomic>
#include <cstring>
#include <memory>
#include <string>

#if defined(_WIN32)
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>
#endif

namespace {

GorkEngine* create_engine(const char* user_data_dir)
{
    auto* engine = new GorkEngine();
    engine->user_data_dir = user_data_dir ? user_data_dir : "";
#if !defined(GORK_USE_STUB_WEBKIT)
    engine->content_compile_alive = std::make_shared<std::atomic<bool>>(true);
#endif
    return engine;
}

void destroy_engine(GorkEngine* engine)
{
    if (!engine)
        return;
    engine_prepare_destroy(engine);
    while (!engine->views.empty()) {
        auto it = engine->views.begin();
        engine_destroy_native_view(engine, it->second.hwnd);
    }
    engine_release_shared(engine);
#if defined(_WIN32)
    // Drain HWND/COM callbacks posted during WKView/WKContext release before
    // gork_backend_destroy FreeLibrary's this plugin.
    MSG msg;
    for (int i = 0; i < 1024 && PeekMessageW(&msg, nullptr, 0, 0, PM_REMOVE); ++i) {
        if (msg.message == WM_QUIT) {
            PostQuitMessage(static_cast<int>(msg.wParam));
            break;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
#endif
    delete engine;
}

void go_back(GorkEngine* engine, GorkHwnd view)
{
    engine_go_back_native_view(engine, view);
}

void go_forward(GorkEngine* engine, GorkHwnd view)
{
    engine_go_forward_native_view(engine, view);
}

void reload(GorkEngine* engine, GorkHwnd view, int bypass_cache)
{
    engine_reload_native_view(engine, view, bypass_cache);
}

int last_reload_bypass_cache(GorkEngine* engine, GorkHwnd view)
{
    return engine_last_reload_bypass_cache(engine, view);
}

int extract_page_context(
    GorkEngine* engine,
    GorkHwnd view,
    uint32_t max_chars,
    char* out_buf,
    uint32_t out_buf_len)
{
    return engine_extract_page_context(engine, view, max_chars, out_buf, out_buf_len);
}

int autofill_credentials(
    GorkEngine* engine,
    GorkHwnd view,
    const char* username_utf8,
    const char* password_utf8,
    const char* expected_origin_utf8)
{
    return engine_autofill_credentials(
        engine, view, username_utf8, password_utf8, expected_origin_utf8);
}

void trim_memory(GorkEngine* engine)
{
    engine_trim_memory(engine);
}

void stop(GorkEngine* engine, GorkHwnd view)
{
    engine_stop_native_view(engine, view);
}

GorkHwnd wake_view(GorkEngine* engine, GorkHwnd view)
{
    return engine_wake_native_view(engine, view);
}

int view_is_sleeping(GorkEngine* engine, GorkHwnd view)
{
    auto it = engine->views.find(view);
    return it != engine->views.end() && it->second.sleeping ? 1 : 0;
}

int view_is_loading(GorkEngine* engine, GorkHwnd view)
{
    return engine_view_is_loading(engine, view);
}

void set_adblock_enabled(GorkEngine* engine, int enabled)
{
    if (engine)
        engine->adblock.set_enabled(enabled != 0);
}

void set_adblock_domains(GorkEngine* engine, const char* newline_separated)
{
    if (engine)
        engine->adblock.set_domains_from_text(newline_separated);
}

int url_is_blocked(GorkEngine* engine, const char* url)
{
    return engine && engine->adblock.url_is_blocked(url) ? 1 : 0;
}

const GorkEngineVTable kVTable = {
    GORK_ENGINE_ABI_VERSION,
    &create_engine,
    &destroy_engine,
    &engine_create_native_view,
    &engine_destroy_native_view,
    &engine_resize_native_view,
    &engine_load_native_url,
    &go_back,
    &go_forward,
    &reload,
    &stop,
    &engine_sleep_native_view,
    &wake_view,
    &view_is_sleeping,
    &view_is_loading,
    &engine_webkit_version_string,
    &set_adblock_enabled,
    &set_adblock_domains,
    &url_is_blocked,
    &last_reload_bypass_cache,
    &extract_page_context,
    &autofill_credentials,
    &trim_memory,
};

}  // namespace

extern "C" const GorkEngineVTable* GorkCreateEngine(void)
{
    return &kVTable;
}

extern "C" void GorkEnginePresentView(GorkEngine* engine, GorkHwnd view)
{
    engine_present_native_view(engine, view);
}

extern "C" int GorkEngineSetPageZoom(GorkEngine* engine, GorkHwnd view, double zoom)
{
    return engine_set_page_zoom(engine, view, zoom);
}

extern "C" double GorkEngineGetPageZoom(GorkEngine* engine, GorkHwnd view)
{
    return engine_get_page_zoom(engine, view);
}

extern "C" int GorkEngineFindInPage(
    GorkEngine* engine,
    GorkHwnd view,
    const char* query_utf8,
    int forward,
    int match_case)
{
    return engine_find_in_page(engine, view, query_utf8, forward, match_case);
}

extern "C" unsigned GorkEngineFindMatchCount(GorkEngine* engine, GorkHwnd view)
{
    return engine_find_match_count(engine, view);
}

extern "C" void GorkEngineHideFindUi(GorkEngine* engine, GorkHwnd view)
{
    engine_hide_find_ui(engine, view);
}

extern "C" void GorkEngineSetFindCountCallback(
    GorkEngine* engine,
    GorkFindCountFn callback,
    void* user)
{
    engine_set_find_count_callback(engine, callback, user);
}

extern "C" void GorkEngineSetGlanceCallback(
    GorkEngine* engine,
    GorkEngineGlanceFn callback,
    void* user)
{
    engine_set_glance_callback(engine, callback, user);
}

extern "C" void GorkEngineSetDownloadCallback(
    GorkEngine* engine,
    GorkEngineDownloadFn callback,
    void* user)
{
    engine_set_download_callback(engine, callback, user);
}

extern "C" void GorkEngineSetMediaCallback(
    GorkEngine* engine,
    GorkEngineMediaFn callback,
    void* user)
{
    engine_set_media_callback(engine, callback, user);
}

extern "C" void GorkEngineSetQaMode(GorkEngine* engine, int qa_mode)
{
    engine_set_qa_mode(engine, qa_mode);
}

extern "C" int GorkEngineCancelDownload(GorkEngine* engine, uint64_t download_id)
{
    return engine_cancel_download(engine, download_id);
}

extern "C" int GorkEngineSetViewMuted(GorkEngine* engine, GorkHwnd view, int muted)
{
    return engine_set_view_muted(engine, view, muted);
}

extern "C" int GorkEngineViewIsMuted(GorkEngine* engine, GorkHwnd view)
{
    return engine_view_is_muted(engine, view);
}

extern "C" int GorkEngineViewIsAudible(GorkEngine* engine, GorkHwnd view)
{
    return engine_view_is_audible(engine, view);
}

extern "C" int GorkEngineMediaPlayPause(GorkEngine* engine, GorkHwnd view)
{
    return engine_media_play_pause(engine, view);
}

extern "C" int GorkEngineRefreshMediaState(GorkEngine* engine, GorkHwnd view)
{
    return engine_refresh_media_state(engine, view);
}

extern "C" GorkHwnd GorkEngineCreateViewEx(
    GorkEngine* engine,
    GorkHwnd parent,
    const char* url,
    const GorkViewCallbacks* callbacks,
    const char* container_id,
    int private_mode)
{
    return engine_create_native_view_ex(engine, parent, url, callbacks, container_id, private_mode);
}

extern "C" void GorkEngineSetPrivateMode(GorkEngine* engine, int private_mode)
{
    engine_set_private_mode(engine, private_mode);
}

extern "C" int GorkEngineEvaluateJavaScriptAsync(
    GorkEngine* engine,
    GorkHwnd view,
    const char* script_utf8,
    GorkEngineJsResultFn callback,
    void* user)
{
    return engine_evaluate_javascript_async(engine, view, script_utf8, callback, user);
}

extern "C" void GorkEngineSetScriptMessageCallback(
    GorkEngine* engine,
    GorkEngineScriptMessageFn callback,
    void* user)
{
    engine_set_script_message_callback(engine, callback, user);
}

extern "C" void GorkEngineSetLoginCaptureEnabled(GorkEngine* engine, int enabled)
{
    engine_set_login_capture_enabled(engine, enabled);
}

extern "C" int GorkEngineAutofillTotp(
    GorkEngine* engine,
    GorkHwnd view,
    const char* code_utf8,
    const char* expected_origin_utf8)
{
    return engine_autofill_totp(engine, view, code_utf8, expected_origin_utf8);
}

extern "C" void GorkEngineSetSecurityCallback(
    GorkEngine* engine,
    GorkEngineSecurityFn callback,
    void* user)
{
    engine_set_security_callback(engine, callback, user);
}

extern "C" void GorkEngineSetSecurityFlags(
    GorkEngine* engine,
    int https_first,
    int block_third_party_cookies,
    int block_popups)
{
    engine_set_security_flags(engine, https_first, block_third_party_cookies, block_popups);
}

extern "C" int GorkEngineSecurityRespond(
    GorkEngine* engine,
    uint64_t request_id,
    int decision,
    const char* extra_utf8)
{
    return engine_security_respond(engine, request_id, decision, extra_utf8);
}

extern "C" int GorkEngineLoadHtml(
    GorkEngine* engine,
    GorkHwnd view,
    const char* html_utf8,
    const char* base_url_utf8)
{
    return engine_load_native_html(engine, view, html_utf8, base_url_utf8);
}

extern "C" void GorkEngineAllowHttpHost(GorkEngine* engine, const char* host_utf8)
{
    engine_allow_http_host(engine, host_utf8);
}

extern "C" void GorkEngineClearHttpHosts(GorkEngine* engine)
{
    engine_clear_http_hosts(engine);
}

extern "C" int GorkEngineClientCertificateMtlsAvailable(GorkEngine* engine)
{
    return engine_client_certificate_mtls_available(engine);
}

extern "C" void GorkEngineSetAdblockShieldMode(GorkEngine* engine, int mode)
{
    if (!engine)
        return;
    engine->adblock_runtime.set_shield_mode(mode);
    engine->adblock.set_enabled(mode != 0);
    engine_apply_adblock_all_views(engine);
}

extern "C" int GorkEngineAdblockShieldMode(GorkEngine* engine)
{
    return engine ? engine->adblock_runtime.shield_mode() : 1;
}

extern "C" int GorkEngineSetContentBlockerJson(GorkEngine* engine, const char* json_utf8)
{
    if (!engine)
        return 0;
    engine->adblock_runtime.set_content_blocker_json(json_utf8);
    engine_apply_adblock_all_views(engine);
    return 1;
}

extern "C" int GorkEngineSetViewAdblock(
    GorkEngine* engine,
    GorkHwnd view,
    int mode,
    const char* cosmetic_css_utf8,
    const char* cosmetic_script_utf8)
{
    if (!engine || !view)
        return 0;
    engine->adblock_runtime.set_view_state(view, mode, cosmetic_css_utf8, cosmetic_script_utf8);
    engine_apply_adblock_to_view(engine, view);
    return 1;
}

extern "C" unsigned GorkEngineViewBlockedCount(GorkEngine* engine, GorkHwnd view)
{
    return engine ? engine->adblock_runtime.view_blocked_count(view) : 0;
}

extern "C" int GorkEngineViewBlockedDomains(
    GorkEngine* engine,
    GorkHwnd view,
    char* out_buf,
    uint32_t out_buf_len)
{
    if (!engine || !out_buf || out_buf_len == 0)
        return -1;
    const std::string domains = engine->adblock_runtime.view_blocked_domains(view);
    if (domains.size() + 1 > out_buf_len)
        return -1;
    std::memcpy(out_buf, domains.c_str(), domains.size() + 1);
    return static_cast<int>(domains.size());
}

extern "C" int GorkEngineRewriteAdblockUrl(
    GorkEngine* engine,
    const char* url_utf8,
    char* out_buf,
    uint32_t out_buf_len)
{
    if (!engine || !url_utf8 || !out_buf || out_buf_len == 0)
        return -1;
    const std::string rewritten = engine->adblock_runtime.rewrite_url(url_utf8);
    if (rewritten.size() + 1 > out_buf_len)
        return -1;
    std::memcpy(out_buf, rewritten.c_str(), rewritten.size() + 1);
    return static_cast<int>(rewritten.size());
}

extern "C" void GorkEngineResetViewAdblockStats(GorkEngine* engine, GorkHwnd view)
{
    if (engine)
        engine->adblock_runtime.reset_view_stats(view);
}

void engine_set_find_count_callback(GorkEngine* engine, GorkFindCountFn callback, void* user)
{
    if (!engine)
        return;
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    engine->find_count_cb = callback;
    engine->find_count_user = user;
}

void engine_notify_find_count(GorkEngine* engine, unsigned count, unsigned generation)
{
    if (!engine)
        return;
    GorkFindCountFn cb = nullptr;
    void* user = nullptr;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        cb = engine->find_count_cb;
        user = engine->find_count_user;
    }
    if (cb)
        cb(user, count, generation);
}
