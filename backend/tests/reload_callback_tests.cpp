#include "gork_backend.h"

#include <atomic>
#include <chrono>
#include <iostream>
#include <thread>

#if defined(_WIN32)
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>
#endif

namespace {

int g_fails = 0;
std::atomic<int> g_finished { 0 };
std::atomic<bool> g_in_callback { false };
std::atomic<bool> g_release_callback { false };
std::atomic<bool> g_destroy_returned { false };
std::atomic<bool> g_destroy_waited { false };

void expect(bool cond, const char* msg)
{
    if (!cond) {
        std::cerr << "FAIL: " << msg << "\n";
        ++g_fails;
    }
}

void on_loading(void*, int loading, double)
{
    if (loading)
        return;
    g_in_callback = true;
    while (!g_release_callback.load())
        std::this_thread::sleep_for(std::chrono::milliseconds(5));
    ++g_finished;
}

void on_loading_fast(void*, int loading, double)
{
    if (!loading)
        ++g_finished;
}

}  // namespace

int main()
{
    GorkBackendConfig config {};
    config.abi_version = GORK_BACKEND_ABI_VERSION;
    config.user_data_dir = "gork-reload-callback-profile";
    config.qa_mode = 1;
    GorkBackend* backend = gork_backend_create(&config);
    expect(backend != nullptr, "backend creates");
    if (!backend)
        return 1;

    GorkHwnd parent = nullptr;
#if defined(_WIN32)
    parent = CreateWindowExW(
        0,
        L"STATIC",
        L"gork-reload-parent",
        WS_OVERLAPPED,
        0,
        0,
        320,
        240,
        nullptr,
        nullptr,
        GetModuleHandleW(nullptr),
        nullptr);
#endif

    GorkViewCallbacks reload_callbacks {};
    reload_callbacks.on_loading_changed = &on_loading_fast;
    GorkHwnd reload_view =
        gork_backend_create_view(backend, parent, "https://kagi.com", &reload_callbacks);
    expect(reload_view != nullptr, "reload view creates");

    g_finished = 0;
    gork_backend_reload(backend, reload_view, 0);
    expect(
        gork_backend_last_reload_bypass_cache(backend, reload_view) == 0,
        "reload without bypass records bypass_cache 0");
    gork_backend_reload(backend, reload_view, 1);
    expect(
        gork_backend_last_reload_bypass_cache(backend, reload_view) == 1,
        "hard reload records bypass_cache 1");
    gork_backend_destroy_view(backend, reload_view);

    GorkViewCallbacks callbacks {};
    callbacks.on_loading_changed = &on_loading;
    GorkHwnd view = gork_backend_create_view(backend, parent, "https://example.com", &callbacks);
    expect(view != nullptr, "callback view creates");
    expect(gork_backend_load_url(backend, view, "https://example.com/slow") == 1, "slow load starts");

    const auto wait_until = std::chrono::steady_clock::now() + std::chrono::seconds(3);
    while (!g_in_callback.load() && std::chrono::steady_clock::now() < wait_until)
        std::this_thread::sleep_for(std::chrono::milliseconds(10));
    expect(g_in_callback.load(), "stub load-finished callback starts");

    // Destroy on the same thread that created the HWND. Win32 DestroyWindow
    // from a worker thread raises STATUS_FATAL_USER_CALLBACK_EXCEPTION.
    std::atomic<bool> destroy_started { false };
    std::thread releaser([&] {
        while (!destroy_started.load())
            std::this_thread::sleep_for(std::chrono::milliseconds(1));
        std::this_thread::sleep_for(std::chrono::milliseconds(80));
        g_destroy_waited = !g_destroy_returned.load();
        g_release_callback = true;
    });
    destroy_started = true;
    gork_backend_destroy_view(backend, view);
    g_destroy_returned = true;
    releaser.join();
    expect(g_destroy_waited.load(), "destroy waits for in-flight stub callback");
    expect(g_destroy_returned.load(), "destroy returns after callback drains");
    expect(g_finished.load() >= 1, "in-flight callback completed before destroy returned");

    gork_backend_destroy(backend);
#if defined(_WIN32)
    if (parent)
        DestroyWindow(parent);
#endif

    if (g_fails) {
        std::cerr << g_fails << " checks failed\n";
        return 1;
    }
    std::cout << "reload_callback_tests passed\n";
    return 0;
}
