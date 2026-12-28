#include "gork_backend.h"

#include "adblock.h"
#include "adblock_runtime.h"
#include "crash_dump.h"
#include "engine_loader.h"
#include "memory_config.h"
#include "profile_store.h"
#include "settings.h"
#include "tab_sleep.h"

#include <cmath>
#include <cstdint>
#include <cstring>
#include <memory>
#include <string>
#include <unordered_map>
#include <vector>

constexpr uint32_t kIdleTrimIntervalMs = 30'000;

struct GorkBackend {
    gork::ProfileStore profiles;
    gork::TabSleepController sleep;
    gork::WebKitMemoryConfig memory;
    gork::EngineLoader loader;
    gork::DomainBlocker adblock;
    gork::AdblockRuntime adblock_runtime;
    GorkEngine* engine = nullptr;
    bool qa_mode = false;
    std::string crash_dump_dir;
    std::unordered_map<void*, uint64_t> view_tabs;
    std::unordered_map<void*, void*> live_views;
    uint64_t next_tab = 1;
    uint32_t idle_since_activity_ms = 0;
    uint32_t ms_since_trim = kIdleTrimIntervalMs;

    GorkHwnd resolve(GorkHwnd view) const
    {
        auto it = live_views.find(view);
        if (it != live_views.end())
            return static_cast<GorkHwnd>(it->second);
        return view;
    }

    explicit GorkBackend(std::string user_data_dir)
        : profiles(std::move(user_data_dir))
        , memory(gork::WebKitMemoryConfig::defaults())
    {
    }
};

namespace {

const char kVersion[] = "0.1.0";
std::string g_webkit_version = "WebKit PORT=Win";

void add_elapsed_ms(uint32_t& value, uint32_t elapsed_ms)
{
    if (value > UINT32_MAX - elapsed_ms)
        value = UINT32_MAX;
    else
        value += elapsed_ms;
}

void note_user_activity(GorkBackend* backend)
{
    if (backend)
        backend->idle_since_activity_ms = 0;
}

void fire_trim_memory(GorkBackend* backend)
{
    if (!backend || !backend->engine || !backend->memory.idle_trim_enabled)
        return;
    if (!backend->loader.vtable() || !backend->loader.vtable()->trim_memory)
        return;
    if (backend->ms_since_trim < kIdleTrimIntervalMs)
        return;
    backend->loader.vtable()->trim_memory(backend->engine);
    backend->idle_since_activity_ms = 0;
    backend->ms_since_trim = 0;
}

}  // namespace

extern "C" {

uint32_t gork_backend_abi_version(void)
{
    return GORK_BACKEND_ABI_VERSION;
}

const char* gork_backend_version(void)
{
    return kVersion;
}

const char* gork_backend_webkit_version(void)
{
    return g_webkit_version.c_str();
}

GorkBackend* gork_backend_create(const GorkBackendConfig* config)
{
    if (!config || config->abi_version != GORK_BACKEND_ABI_VERSION)
        return nullptr;

    std::string data_dir = config->user_data_dir ? config->user_data_dir : "gork-profile";
    auto backend = std::make_unique<GorkBackend>(data_dir);
    backend->qa_mode = config->qa_mode != 0;
    if (config->crash_dump_dir)
        backend->crash_dump_dir = config->crash_dump_dir;

    std::string error;
    if (!backend->loader.load(&error))
        return nullptr;
    backend->engine = backend->loader.vtable()->create(data_dir.c_str());
    if (!backend->engine)
        return nullptr;
    if (backend->loader.vtable()->webkit_version) {
        if (const char* version = backend->loader.vtable()->webkit_version())
            g_webkit_version = version;
    }
    if (backend->loader.vtable()->set_adblock_enabled)
        backend->loader.vtable()->set_adblock_enabled(backend->engine, 1);
    using SetQaFn = void (*)(GorkEngine*, int);
    if (auto* set_qa = reinterpret_cast<SetQaFn>(backend->loader.symbol("GorkEngineSetQaMode")))
        set_qa(backend->engine, backend->qa_mode ? 1 : 0);
    return backend.release();
}

void gork_backend_destroy(GorkBackend* backend)
{
    if (!backend)
        return;
    if (backend->engine && backend->loader.vtable())
        backend->loader.vtable()->destroy(backend->engine);
    backend->engine = nullptr;
    backend->loader.unload();
    delete backend;
}

GorkHwnd gork_backend_create_view(
    GorkBackend* backend,
    GorkHwnd parent,
    const char* url,
    const GorkViewCallbacks* callbacks)
{
    if (!backend || !backend->engine)
        return nullptr;
    GorkHwnd view = backend->loader.vtable()->create_view(backend->engine, parent, url, callbacks);
    if (view) {
        const uint64_t tab_id = backend->next_tab++;
        backend->view_tabs[view] = tab_id;
        backend->live_views[view] = view;
        backend->sleep.on_focus(tab_id);
        backend->profiles.record_visit(url ? url : "about:blank", url ? url : "New Tab");
        note_user_activity(backend);
    }
    return view;
}

void gork_backend_destroy_view(GorkBackend* backend, GorkHwnd view)
{
    if (!backend || !backend->engine)
        return;
    view = backend->resolve(view);
    auto it = backend->view_tabs.find(view);
    if (it != backend->view_tabs.end()) {
        backend->sleep.on_close(it->second);
        backend->view_tabs.erase(it);
    }
    backend->live_views.erase(view);
    backend->loader.vtable()->destroy_view(backend->engine, view);
}

void gork_backend_resize_view(GorkBackend* backend, GorkHwnd view, GorkViewRect rect)
{
    if (!backend || !backend->engine)
        return;
    backend->loader.vtable()->resize_view(backend->engine, backend->resolve(view), rect);
}

int gork_backend_load_url(GorkBackend* backend, GorkHwnd view, const char* url)
{
    if (!backend || !backend->engine)
        return 0;
    GorkHwnd resolved = backend->resolve(view);
    const bool shield_on = backend->adblock_runtime.view_enabled(view);
    if (shield_on && backend->adblock.url_is_blocked(url)) {
        backend->loader.vtable()->load_url(backend->engine, resolved, url);
        return 0;
    }
    backend->profiles.record_visit(url ? url : "", url ? url : "");
    note_user_activity(backend);
    return backend->loader.vtable()->load_url(backend->engine, backend->resolve(view), url);
}

void gork_backend_go_back(GorkBackend* backend, GorkHwnd view)
{
    if (backend && backend->engine) {
        note_user_activity(backend);
        backend->loader.vtable()->go_back(backend->engine, backend->resolve(view));
    }
}

void gork_backend_go_forward(GorkBackend* backend, GorkHwnd view)
{
    if (backend && backend->engine) {
        note_user_activity(backend);
        backend->loader.vtable()->go_forward(backend->engine, backend->resolve(view));
    }
}

void gork_backend_reload(GorkBackend* backend, GorkHwnd view, int bypass_cache)
{
    if (backend && backend->engine) {
        note_user_activity(backend);
        backend->loader.vtable()->reload(backend->engine, backend->resolve(view), bypass_cache);
    }
}

void gork_backend_stop(GorkBackend* backend, GorkHwnd view)
{
    if (backend && backend->engine) {
        note_user_activity(backend);
        backend->loader.vtable()->stop(backend->engine, backend->resolve(view));
    }
}

void gork_backend_sleep_view(GorkBackend* backend, GorkHwnd view)
{
    if (!backend || !backend->engine || !view)
        return;
    view = backend->resolve(view);
    if (!view)
        return;
    auto it = backend->view_tabs.find(view);
    if (it == backend->view_tabs.end())
        return;
    backend->sleep.on_blur(it->second);
    const int was_sleeping = backend->loader.vtable()->view_is_sleeping(backend->engine, view);
    if (was_sleeping)
        return;
    backend->loader.vtable()->sleep_view(backend->engine, view);
    const int now_sleeping = backend->loader.vtable()->view_is_sleeping(backend->engine, view);
    if (!was_sleeping && now_sleeping)
        fire_trim_memory(backend);
}

GorkHwnd gork_backend_wake_view_hwnd(GorkBackend* backend, GorkHwnd view)
{
    if (!backend || !backend->engine)
        return view;
    GorkHwnd live = backend->resolve(view);
    auto it = backend->view_tabs.find(live);
    uint64_t tab_id = it != backend->view_tabs.end() ? it->second : 0;
    if (tab_id)
        backend->sleep.on_focus(tab_id);
    note_user_activity(backend);
    GorkHwnd woken = backend->loader.vtable()->wake_view(backend->engine, live);
    if (!woken)
        woken = live;
    if (woken != live) {
        if (tab_id) {
            backend->view_tabs.erase(live);
            backend->view_tabs[woken] = tab_id;
        }
        backend->live_views[view] = woken;
        backend->live_views[live] = woken;
        backend->live_views[woken] = woken;
    }
    return woken;
}

void gork_backend_wake_view(GorkBackend* backend, GorkHwnd view)
{
    (void)gork_backend_wake_view_hwnd(backend, view);
}

GorkHwnd gork_backend_live_view(GorkBackend* backend, GorkHwnd view)
{
    if (!backend)
        return view;
    return backend->resolve(view);
}

int gork_backend_view_is_sleeping(GorkBackend* backend, GorkHwnd view)
{
    if (!backend || !backend->engine)
        return 0;
    return backend->loader.vtable()->view_is_sleeping(backend->engine, backend->resolve(view));
}

int gork_backend_view_is_loading(GorkBackend* backend, GorkHwnd view)
{
    if (!backend || !backend->engine || !backend->loader.vtable()->view_is_loading)
        return 0;
    return backend->loader.vtable()->view_is_loading(backend->engine, backend->resolve(view));
}

void gork_backend_set_view_focused(GorkBackend* backend, GorkHwnd view, int focused)
{
    if (!backend || !backend->engine)
        return;
    view = backend->resolve(view);
    auto it = backend->view_tabs.find(view);
    if (it == backend->view_tabs.end())
        return;
    if (focused) {
        backend->sleep.on_focus(it->second);
        note_user_activity(backend);
        if (backend->loader.vtable()->view_is_sleeping(backend->engine, view))
            (void)gork_backend_wake_view_hwnd(backend, view);
    } else {
        backend->sleep.on_blur(it->second);
    }
}

void gork_backend_set_idle_threshold_ms(GorkBackend* backend, uint32_t idle_threshold_ms)
{
    if (backend)
        backend->sleep.set_idle_threshold_ms(idle_threshold_ms);
}

int gork_backend_write_minidump(const char* dump_dir, int qa_mode)
{
    std::string error;
    return gork::write_minidump(dump_dir ? dump_dir : ".", qa_mode != 0, &error) ? 1 : 0;
}

void gork_backend_set_adblock_enabled(GorkBackend* backend, int enabled)
{
    if (!backend)
        return;
    backend->adblock.set_enabled(enabled != 0);
    if (backend->engine && backend->loader.vtable()->set_adblock_enabled)
        backend->loader.vtable()->set_adblock_enabled(backend->engine, enabled);
}

int gork_backend_adblock_enabled(GorkBackend* backend)
{
    return backend && backend->adblock.enabled() ? 1 : 0;
}

int gork_backend_set_adblock_domains(GorkBackend* backend, const char* newline_separated)
{
    if (!backend)
        return 0;
    backend->adblock.set_domains_from_text(newline_separated);
    if (backend->engine && backend->loader.vtable()->set_adblock_domains)
        backend->loader.vtable()->set_adblock_domains(backend->engine, newline_separated);
    return 1;
}

int gork_backend_url_is_blocked(GorkBackend* backend, const char* url)
{
    return backend && backend->adblock.url_is_blocked(url) ? 1 : 0;
}

int gork_backend_last_reload_bypass_cache(GorkBackend* backend, GorkHwnd view)
{
    if (!backend || !backend->engine || !backend->loader.vtable()->last_reload_bypass_cache)
        return -1;
    return backend->loader.vtable()->last_reload_bypass_cache(
        backend->engine, backend->resolve(view));
}

int gork_extract_page_context(
    GorkBackend* handle,
    GorkHwnd view,
    uint32_t max_chars,
    char* out_buf,
    uint32_t out_buf_len)
{
    if (!out_buf || out_buf_len == 0)
        return -1;
    out_buf[0] = '\0';
    if (!handle || !handle->engine || !handle->loader.vtable()
        || !handle->loader.vtable()->extract_page_context)
        return -1;
    return handle->loader.vtable()->extract_page_context(
        handle->engine, handle->resolve(view), max_chars, out_buf, out_buf_len);
}

int gork_autofill_credentials(
    GorkBackend* handle,
    GorkHwnd view,
    const char* username_utf8,
    const char* password_utf8,
    const char* expected_origin_utf8)
{
    if (!handle || !handle->engine || !view || !username_utf8 || !password_utf8
        || !expected_origin_utf8 || !expected_origin_utf8[0]
        || !handle->loader.vtable() || !handle->loader.vtable()->autofill_credentials)
        return 0;
    return handle->loader.vtable()->autofill_credentials(
        handle->engine,
        handle->resolve(view),
        username_utf8,
        password_utf8,
        expected_origin_utf8);
}

void gork_backend_tick_idle(GorkBackend* backend, uint32_t elapsed_ms)
{
    if (!backend)
        return;
    backend->sleep.tick(elapsed_ms);
    add_elapsed_ms(backend->idle_since_activity_ms, elapsed_ms);
    add_elapsed_ms(backend->ms_since_trim, elapsed_ms);
    if (!backend->engine)
        return;
    std::vector<GorkHwnd> to_sleep;
    for (auto& [view, tab_id] : backend->view_tabs) {
        if (backend->sleep.should_unload(tab_id)
            && !backend->loader.vtable()->view_is_sleeping(
                backend->engine, static_cast<GorkHwnd>(view)))
            to_sleep.push_back(static_cast<GorkHwnd>(view));
    }
    bool slept = false;
    for (GorkHwnd view : to_sleep) {
        const int was_sleeping = backend->loader.vtable()->view_is_sleeping(backend->engine, view);
        if (was_sleeping)
            continue;
        backend->loader.vtable()->sleep_view(backend->engine, view);
        const int now_sleeping = backend->loader.vtable()->view_is_sleeping(backend->engine, view);
        if (!was_sleeping && now_sleeping)
            slept = true;
    }
    if (slept) {
        fire_trim_memory(backend);
        return;
    }
    if (backend->idle_since_activity_ms >= kIdleTrimIntervalMs
        && backend->ms_since_trim >= kIdleTrimIntervalMs)
        fire_trim_memory(backend);
}

void gork_backend_present_view(GorkBackend* backend, GorkHwnd view)
{
    if (!backend || !backend->engine)
        return;
    using Fn = void (*)(GorkEngine*, GorkHwnd);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEnginePresentView"));
    if (fn)
        fn(backend->engine, backend->resolve(view));
}

int gork_backend_set_page_zoom(GorkBackend* backend, GorkHwnd view, double zoom)
{
    if (!backend || !backend->engine)
        return 0;
    if (!std::isfinite(zoom))
        zoom = 1.0;
    if (zoom < 0.5)
        zoom = 0.5;
    if (zoom > 3.0)
        zoom = 3.0;
    using Fn = int (*)(GorkEngine*, GorkHwnd, double);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineSetPageZoom"));
    if (!fn)
        return 0;
    return fn(backend->engine, backend->resolve(view), zoom);
}

double gork_backend_get_page_zoom(GorkBackend* backend, GorkHwnd view)
{
    if (!backend || !backend->engine)
        return 1.0;
    using Fn = double (*)(GorkEngine*, GorkHwnd);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineGetPageZoom"));
    if (!fn)
        return 1.0;
    return fn(backend->engine, backend->resolve(view));
}

int gork_backend_find_in_page(
    GorkBackend* backend,
    GorkHwnd view,
    const char* query_utf8,
    int forward,
    int match_case)
{
    if (!backend || !backend->engine || !query_utf8)
        return 0;
    using Fn = int (*)(GorkEngine*, GorkHwnd, const char*, int, int);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineFindInPage"));
    if (!fn)
        return 0;
    return fn(backend->engine, backend->resolve(view), query_utf8, forward, match_case);
}

unsigned gork_backend_find_match_count(GorkBackend* backend, GorkHwnd view)
{
    if (!backend || !backend->engine)
        return 0;
    using Fn = unsigned (*)(GorkEngine*, GorkHwnd);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineFindMatchCount"));
    if (!fn)
        return 0;
    return fn(backend->engine, backend->resolve(view));
}

void gork_backend_hide_find_ui(GorkBackend* backend, GorkHwnd view)
{
    if (!backend || !backend->engine)
        return;
    using Fn = void (*)(GorkEngine*, GorkHwnd);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineHideFindUi"));
    if (fn)
        fn(backend->engine, backend->resolve(view));
}

void gork_backend_set_find_count_callback(
    GorkBackend* backend,
    GorkFindCountFn callback,
    void* user)
{
    if (!backend || !backend->engine)
        return;
    using Fn = void (*)(GorkEngine*, GorkFindCountFn, void*);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineSetFindCountCallback"));
    if (fn)
        fn(backend->engine, callback, user);
}

void gork_backend_set_glance_callback(
    GorkBackend* backend,
    GorkGlanceRequestFn callback,
    void* user)
{
    if (!backend || !backend->engine)
        return;
    using Fn = void (*)(GorkEngine*, GorkGlanceRequestFn, void*);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineSetGlanceCallback"));
    if (fn)
        fn(backend->engine, callback, user);
}

void gork_backend_set_download_callback(
    GorkBackend* backend,
    GorkDownloadEventFn callback,
    void* user)
{
    if (!backend || !backend->engine)
        return;
    using Fn = void (*)(GorkEngine*, GorkDownloadEventFn, void*);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineSetDownloadCallback"));
    if (fn)
        fn(backend->engine, callback, user);
}

void gork_backend_set_media_callback(
    GorkBackend* backend,
    GorkMediaEventFn callback,
    void* user)
{
    if (!backend || !backend->engine)
        return;
    using Fn = void (*)(GorkEngine*, GorkMediaEventFn, void*);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineSetMediaCallback"));
    if (fn)
        fn(backend->engine, callback, user);
}

int gork_backend_cancel_download(GorkBackend* backend, uint64_t download_id)
{
    if (!backend || !backend->engine)
        return 0;
    using Fn = int (*)(GorkEngine*, uint64_t);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineCancelDownload"));
    return fn ? fn(backend->engine, download_id) : 0;
}

int gork_backend_set_view_muted(GorkBackend* backend, GorkHwnd view, int muted)
{
    if (!backend || !backend->engine)
        return 0;
    using Fn = int (*)(GorkEngine*, GorkHwnd, int);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineSetViewMuted"));
    return fn ? fn(backend->engine, backend->resolve(view), muted) : 0;
}

int gork_backend_view_is_muted(GorkBackend* backend, GorkHwnd view)
{
    if (!backend || !backend->engine)
        return 0;
    using Fn = int (*)(GorkEngine*, GorkHwnd);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineViewIsMuted"));
    return fn ? fn(backend->engine, backend->resolve(view)) : 0;
}

int gork_backend_view_is_audible(GorkBackend* backend, GorkHwnd view)
{
    if (!backend || !backend->engine)
        return 0;
    using Fn = int (*)(GorkEngine*, GorkHwnd);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineViewIsAudible"));
    return fn ? fn(backend->engine, backend->resolve(view)) : 0;
}

int gork_backend_media_play_pause(GorkBackend* backend, GorkHwnd view)
{
    if (!backend || !backend->engine)
        return 0;
    using Fn = int (*)(GorkEngine*, GorkHwnd);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineMediaPlayPause"));
    return fn ? fn(backend->engine, backend->resolve(view)) : 0;
}

int gork_backend_refresh_media_state(GorkBackend* backend, GorkHwnd view)
{
    if (!backend || !backend->engine)
        return 0;
    using Fn = int (*)(GorkEngine*, GorkHwnd);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineRefreshMediaState"));
    return fn ? fn(backend->engine, backend->resolve(view)) : 0;
}

GorkHwnd gork_backend_create_view_ex(
    GorkBackend* backend,
    GorkHwnd parent,
    const char* url,
    const GorkViewCallbacks* callbacks,
    const char* container_id,
    int private_mode)
{
    if (!backend || !backend->engine)
        return nullptr;
    using Fn = GorkHwnd (*)(
        GorkEngine*, GorkHwnd, const char*, const GorkViewCallbacks*, const char*, int);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineCreateViewEx"));
    GorkHwnd view = nullptr;
    if (fn) {
        view = fn(backend->engine, parent, url, callbacks, container_id, private_mode);
    } else if (backend->loader.vtable() && backend->loader.vtable()->create_view) {
        view = backend->loader.vtable()->create_view(backend->engine, parent, url, callbacks);
    }
    if (view) {
        const uint64_t tab_id = backend->next_tab++;
        backend->view_tabs[view] = tab_id;
        backend->live_views[view] = view;
        backend->sleep.on_focus(tab_id);
        if (!private_mode)
            backend->profiles.record_visit(url ? url : "about:blank", url ? url : "New Tab");
        note_user_activity(backend);
    }
    return view;
}

void gork_backend_set_private_mode(GorkBackend* backend, int private_mode)
{
    if (!backend || !backend->engine)
        return;
    using Fn = void (*)(GorkEngine*, int);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineSetPrivateMode"));
    if (fn)
        fn(backend->engine, private_mode);
}

int gork_backend_evaluate_javascript_async(
    GorkBackend* backend,
    GorkHwnd view,
    const char* script_utf8,
    GorkJsResultFn callback,
    void* user)
{
    if (!backend || !backend->engine || !script_utf8)
        return 0;
    using Fn = int (*)(GorkEngine*, GorkHwnd, const char*, GorkEngineJsResultFn, void*);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineEvaluateJavaScriptAsync"));
    if (!fn)
        return 0;
    return fn(
        backend->engine,
        backend->resolve(view),
        script_utf8,
        reinterpret_cast<GorkEngineJsResultFn>(callback),
        user);
}

void gork_backend_set_script_message_callback(
    GorkBackend* backend,
    GorkScriptMessageFn callback,
    void* user)
{
    if (!backend || !backend->engine)
        return;
    using Fn = void (*)(GorkEngine*, GorkEngineScriptMessageFn, void*);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineSetScriptMessageCallback"));
    if (fn)
        fn(backend->engine, reinterpret_cast<GorkEngineScriptMessageFn>(callback), user);
}

void gork_backend_set_login_capture_enabled(GorkBackend* backend, int enabled)
{
    if (!backend || !backend->engine)
        return;
    using Fn = void (*)(GorkEngine*, int);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineSetLoginCaptureEnabled"));
    if (fn)
        fn(backend->engine, enabled);
}

int gork_backend_autofill_totp(
    GorkBackend* backend,
    GorkHwnd view,
    const char* code_utf8,
    const char* expected_origin_utf8)
{
    if (!backend || !backend->engine || !code_utf8 || !expected_origin_utf8)
        return 0;
    using Fn = int (*)(GorkEngine*, GorkHwnd, const char*, const char*);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineAutofillTotp"));
    if (!fn)
        return 0;
    return fn(backend->engine, backend->resolve(view), code_utf8, expected_origin_utf8);
}

void gork_backend_set_security_callback(
    GorkBackend* backend,
    GorkSecurityEventFn callback,
    void* user)
{
    if (!backend || !backend->engine)
        return;
    using Fn = void (*)(GorkEngine*, GorkEngineSecurityFn, void*);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineSetSecurityCallback"));
    if (fn)
        fn(backend->engine, reinterpret_cast<GorkEngineSecurityFn>(callback), user);
}

void gork_backend_set_security_flags(
    GorkBackend* backend,
    int https_first,
    int block_third_party_cookies,
    int block_popups)
{
    if (!backend || !backend->engine)
        return;
    using Fn = void (*)(GorkEngine*, int, int, int);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineSetSecurityFlags"));
    if (fn)
        fn(backend->engine, https_first, block_third_party_cookies, block_popups);
}

int gork_backend_security_respond(
    GorkBackend* backend,
    uint64_t request_id,
    int decision,
    const char* extra_utf8)
{
    if (!backend || !backend->engine)
        return 0;
    using Fn = int (*)(GorkEngine*, uint64_t, int, const char*);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineSecurityRespond"));
    if (!fn)
        return 0;
    return fn(backend->engine, request_id, decision, extra_utf8);
}

int gork_backend_load_html(
    GorkBackend* backend,
    GorkHwnd view,
    const char* html_utf8,
    const char* base_url_utf8)
{
    if (!backend || !backend->engine || !html_utf8)
        return 0;
    using Fn = int (*)(GorkEngine*, GorkHwnd, const char*, const char*);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineLoadHtml"));
    if (!fn)
        return 0;
    note_user_activity(backend);
    return fn(backend->engine, backend->resolve(view), html_utf8, base_url_utf8);
}

void gork_backend_allow_http_host(GorkBackend* backend, const char* host_utf8)
{
    if (!backend || !backend->engine)
        return;
    using Fn = void (*)(GorkEngine*, const char*);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineAllowHttpHost"));
    if (fn)
        fn(backend->engine, host_utf8);
}

void gork_backend_clear_http_hosts(GorkBackend* backend)
{
    if (!backend || !backend->engine)
        return;
    using Fn = void (*)(GorkEngine*);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineClearHttpHosts"));
    if (fn)
        fn(backend->engine);
}

int gork_backend_client_certificate_mtls_available(GorkBackend* backend)
{
    if (!backend || !backend->engine)
        return 0;
    using Fn = int (*)(GorkEngine*);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineClientCertificateMtlsAvailable"));
    if (!fn)
        return 0;
    return fn(backend->engine);
}

void gork_backend_set_adblock_shield_mode(GorkBackend* backend, int mode)
{
    if (!backend)
        return;
    backend->adblock_runtime.set_shield_mode(mode);
    backend->adblock.set_enabled(mode != 0);
    if (backend->engine && backend->loader.vtable()->set_adblock_enabled)
        backend->loader.vtable()->set_adblock_enabled(backend->engine, mode != 0 ? 1 : 0);
    if (!backend->engine)
        return;
    using Fn = void (*)(GorkEngine*, int);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineSetAdblockShieldMode"));
    if (fn)
        fn(backend->engine, mode);
}

int gork_backend_adblock_shield_mode(GorkBackend* backend)
{
    return backend ? backend->adblock_runtime.shield_mode() : 1;
}

int gork_backend_set_content_blocker_json(GorkBackend* backend, const char* json_utf8)
{
    if (!backend)
        return 0;
    backend->adblock_runtime.set_content_blocker_json(json_utf8);
    if (!backend->engine)
        return 1;
    using Fn = int (*)(GorkEngine*, const char*);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineSetContentBlockerJson"));
    if (!fn)
        return 1;
    return fn(backend->engine, json_utf8);
}

int gork_backend_set_view_adblock(
    GorkBackend* backend,
    GorkHwnd view,
    int mode,
    const char* cosmetic_css_utf8,
    const char* cosmetic_script_utf8)
{
    if (!backend)
        return 0;
    backend->adblock_runtime.set_view_state(
        view, mode, cosmetic_css_utf8, cosmetic_script_utf8);
    if (!backend->engine)
        return 1;
    using Fn = int (*)(GorkEngine*, GorkHwnd, int, const char*, const char*);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineSetViewAdblock"));
    if (!fn)
        return 1;
    return fn(
        backend->engine,
        backend->resolve(view),
        mode,
        cosmetic_css_utf8,
        cosmetic_script_utf8);
}

unsigned gork_backend_view_blocked_count(GorkBackend* backend, GorkHwnd view)
{
    if (!backend || !backend->engine)
        return 0;
    using Fn = unsigned (*)(GorkEngine*, GorkHwnd);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineViewBlockedCount"));
    if (!fn)
        return backend->adblock_runtime.view_blocked_count(view);
    return fn(backend->engine, backend->resolve(view));
}

int gork_backend_view_blocked_domains(
    GorkBackend* backend,
    GorkHwnd view,
    char* out_buf,
    uint32_t out_buf_len)
{
    if (!backend || !out_buf || out_buf_len == 0)
        return -1;
    out_buf[0] = '\0';
    if (!backend->engine)
        return 0;
    using Fn = int (*)(GorkEngine*, GorkHwnd, char*, uint32_t);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineViewBlockedDomains"));
    if (!fn)
        return 0;
    return fn(backend->engine, backend->resolve(view), out_buf, out_buf_len);
}

int gork_backend_rewrite_adblock_url(
    GorkBackend* backend,
    const char* url_utf8,
    char* out_buf,
    uint32_t out_buf_len)
{
    if (!backend || !url_utf8 || !out_buf || out_buf_len == 0)
        return -1;
    const std::string rewritten = backend->adblock_runtime.rewrite_url(url_utf8);
    if (rewritten.size() + 1 > out_buf_len)
        return -1;
    std::memcpy(out_buf, rewritten.c_str(), rewritten.size() + 1);
    return static_cast<int>(rewritten.size());
}

void gork_backend_reset_view_adblock_stats(GorkBackend* backend, GorkHwnd view)
{
    if (!backend)
        return;
    backend->adblock_runtime.reset_view_stats(view);
    if (!backend->engine)
        return;
    using Fn = void (*)(GorkEngine*, GorkHwnd);
    auto* fn = reinterpret_cast<Fn>(backend->loader.symbol("GorkEngineResetViewAdblockStats"));
    if (fn)
        fn(backend->engine, backend->resolve(view));
}

}  // extern "C"
