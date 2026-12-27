#include "gork_backend.h"

#include <cmath>
#include <iostream>

#if defined(_WIN32)
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>
#endif

namespace {

int g_fails = 0;
int g_loading = 0;
int g_load_finished = 0;

void expect(bool cond, const char* msg)
{
    if (!cond) {
        std::cerr << "FAIL: " << msg << "\n";
        ++g_fails;
    }
}

void on_loading(void*, int loading, double)
{
    g_loading = loading;
    if (!loading)
        ++g_load_finished;
}

}  // namespace

int main()
{
    GorkBackendConfig config {};
    config.abi_version = GORK_BACKEND_ABI_VERSION;
    config.user_data_dir = "gork-lifecycle-profile";
    config.qa_mode = 1;
    GorkBackend* backend = gork_backend_create(&config);
    expect(backend != nullptr, "backend creates");
    if (!backend)
        return 1;

    gork_backend_set_idle_threshold_ms(backend, 50);

    GorkViewCallbacks callbacks {};
    callbacks.on_loading_changed = &on_loading;
    GorkHwnd parent = nullptr;
#if defined(_WIN32)
    parent = CreateWindowExW(
        0,
        L"STATIC",
        L"gork-lifecycle-parent",
        WS_OVERLAPPED,
        0,
        0,
        320,
        240,
        nullptr,
        nullptr,
        GetModuleHandleW(nullptr),
        nullptr);
    expect(parent != nullptr, "parent window creates");
#endif
    GorkHwnd view = gork_backend_create_view(backend, parent, "https://kagi.com", &callbacks);
    expect(view != nullptr, "view creates");
    GorkHwnd other = gork_backend_create_view(backend, parent, "https://example.com", &callbacks);
    expect(other != nullptr, "second tab view creates");

    gork_backend_set_view_focused(backend, view, 0);
    gork_backend_set_view_focused(backend, other, 1);
    expect(!gork_backend_view_is_sleeping(backend, view), "blur does not immediately sleep");
    expect(!gork_backend_view_is_sleeping(backend, other), "active tab stays awake");
    gork_backend_tick_idle(backend, 40);
    expect(!gork_backend_view_is_sleeping(backend, view), "idle view stays awake before threshold");
    gork_backend_tick_idle(backend, 20);
    expect(gork_backend_view_is_sleeping(backend, view), "inactive tab sleeps after threshold");
    expect(!gork_backend_view_is_sleeping(backend, other), "active tab is not unloaded");

    expect(gork_backend_set_page_zoom(backend, view, 1.4) == 1, "finite zoom applies");
    expect(gork_backend_get_page_zoom(backend, view) > 1.39
               && gork_backend_get_page_zoom(backend, view) < 1.41,
           "stored zoom is 1.4");
    expect(gork_backend_set_page_zoom(backend, other, std::nan("")) == 1, "NaN zoom is accepted");
    expect(gork_backend_get_page_zoom(backend, other) > 0.99
               && gork_backend_get_page_zoom(backend, other) < 1.01,
           "NaN zoom falls back to 1.0");

    gork_backend_set_view_focused(backend, view, 1);
    GorkHwnd live = gork_backend_live_view(backend, view);
    expect(live != nullptr, "wake returns a live view");
    expect(!gork_backend_view_is_sleeping(backend, live), "focused view wakes");
    expect(gork_backend_get_page_zoom(backend, live) > 1.39
               && gork_backend_get_page_zoom(backend, live) < 1.41,
           "wake keeps the stored zoom");

    g_loading = 0;
    g_load_finished = 0;
    expect(gork_backend_load_url(backend, live, "https://example.com") == 1, "load starts");
    expect(gork_backend_view_is_loading(backend, live) == 1, "view stays loading while in flight");
    gork_backend_stop(backend, live);
    expect(gork_backend_view_is_loading(backend, live) == 0, "stop clears loading");
    expect(g_loading == 0, "stop reports load finished");

    gork_backend_destroy_view(backend, live);
    gork_backend_destroy_view(backend, other);
    gork_backend_destroy(backend);
#if defined(_WIN32)
    if (parent)
        DestroyWindow(parent);
#endif

    if (g_fails) {
        std::cerr << g_fails << " checks failed\n";
        return 1;
    }
    std::cout << "backend_lifecycle_tests passed\n";
    return 0;
}
