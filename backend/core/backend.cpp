#include "gork_backend.h"

#include "crash_dump.h"
#include "engine_loader.h"
#include "memory_config.h"
#include "profile_store.h"
#include "settings.h"
#include "tab_sleep.h"

#include <memory>
#include <string>
#include <unordered_map>

struct GorkBackend {
    gork::ProfileStore profiles;
    gork::TabSleepController sleep;
    gork::WebKitMemoryConfig memory;
    gork::EngineLoader loader;
    GorkEngine* engine = nullptr;
    bool qa_mode = false;
    std::string crash_dump_dir;
    std::unordered_map<void*, uint64_t> view_tabs;
    uint64_t next_tab = 1;

    explicit GorkBackend(std::string user_data_dir)
        : profiles(std::move(user_data_dir))
        , memory(gork::WebKitMemoryConfig::defaults())
    {
    }
};

namespace {

const char kVersion[] = "0.1.0";
std::string g_webkit_version = "WebKit PORT=Win";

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
        backend->sleep.on_focus(tab_id);
        backend->profiles.record_visit(url ? url : "about:blank", url ? url : "New Tab");
    }
    return view;
}

void gork_backend_destroy_view(GorkBackend* backend, GorkHwnd view)
{
    if (!backend || !backend->engine)
        return;
    auto it = backend->view_tabs.find(view);
    if (it != backend->view_tabs.end()) {
        backend->sleep.on_close(it->second);
        backend->view_tabs.erase(it);
    }
    backend->loader.vtable()->destroy_view(backend->engine, view);
}

void gork_backend_resize_view(GorkBackend* backend, GorkHwnd view, GorkViewRect rect)
{
    if (!backend || !backend->engine)
        return;
    backend->loader.vtable()->resize_view(backend->engine, view, rect);
}

int gork_backend_load_url(GorkBackend* backend, GorkHwnd view, const char* url)
{
    if (!backend || !backend->engine)
        return 0;
    backend->profiles.record_visit(url ? url : "", url ? url : "");
    return backend->loader.vtable()->load_url(backend->engine, view, url);
}

void gork_backend_go_back(GorkBackend* backend, GorkHwnd view)
{
    if (backend && backend->engine)
        backend->loader.vtable()->go_back(backend->engine, view);
}

void gork_backend_go_forward(GorkBackend* backend, GorkHwnd view)
{
    if (backend && backend->engine)
        backend->loader.vtable()->go_forward(backend->engine, view);
}

void gork_backend_reload(GorkBackend* backend, GorkHwnd view, int bypass_cache)
{
    if (backend && backend->engine)
        backend->loader.vtable()->reload(backend->engine, view, bypass_cache);
}

void gork_backend_stop(GorkBackend* backend, GorkHwnd view)
{
    if (backend && backend->engine)
        backend->loader.vtable()->stop(backend->engine, view);
}

void gork_backend_sleep_view(GorkBackend* backend, GorkHwnd view)
{
    if (!backend || !backend->engine)
        return;
    auto it = backend->view_tabs.find(view);
    if (it != backend->view_tabs.end())
        backend->sleep.on_blur(it->second);
    backend->loader.vtable()->sleep_view(backend->engine, view);
}

void gork_backend_wake_view(GorkBackend* backend, GorkHwnd view)
{
    if (!backend || !backend->engine)
        return;
    auto it = backend->view_tabs.find(view);
    if (it != backend->view_tabs.end())
        backend->sleep.on_focus(it->second);
    backend->loader.vtable()->wake_view(backend->engine, view);
}

int gork_backend_view_is_sleeping(GorkBackend* backend, GorkHwnd view)
{
    if (!backend || !backend->engine)
        return 0;
    return backend->loader.vtable()->view_is_sleeping(backend->engine, view);
}

int gork_backend_write_minidump(const char* dump_dir, int qa_mode)
{
    std::string error;
    return gork::write_minidump(dump_dir ? dump_dir : ".", qa_mode != 0, &error) ? 1 : 0;
}

void gork_backend_tick_idle(GorkBackend* backend, uint32_t elapsed_ms)
{
    if (!backend)
        return;
    backend->sleep.tick(elapsed_ms);
    if (!backend->engine)
        return;
    for (auto& [view, tab_id] : backend->view_tabs) {
        if (backend->sleep.should_unload(tab_id))
            backend->loader.vtable()->sleep_view(backend->engine, static_cast<GorkHwnd>(view));
    }
}

}  // extern "C"
