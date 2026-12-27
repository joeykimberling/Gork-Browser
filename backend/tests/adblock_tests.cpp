#include "gork_backend.h"

#include <iostream>

#if defined(_WIN32)
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>
#endif

namespace {

int g_fails = 0;

void expect(bool cond, const char* msg)
{
    if (!cond) {
        std::cerr << "FAIL: " << msg << "\n";
        ++g_fails;
    }
}

}  // namespace

int main()
{
    GorkBackendConfig config {};
    config.abi_version = GORK_BACKEND_ABI_VERSION;
    config.user_data_dir = "gork-adblock-profile";
    config.qa_mode = 1;
    GorkBackend* backend = gork_backend_create(&config);
    expect(backend != nullptr, "backend creates");
    if (!backend)
        return 1;

    expect(gork_backend_adblock_enabled(backend) == 1, "adblock enabled by default");
    expect(
        gork_backend_set_adblock_domains(backend, "doubleclick.net\nads.example\n") == 1,
        "domain list copies across FFI");
    expect(
        gork_backend_url_is_blocked(backend, "https://ads.doubleclick.net/pixel") == 1,
        "subdomain blocked");
    expect(
        gork_backend_url_is_blocked(backend, "https://notdoubleclick.net/") == 0,
        "lookalike host allowed");
    expect(gork_backend_url_is_blocked(backend, "https://kagi.com") == 0, "kagi allowed");

    GorkHwnd parent = nullptr;
#if defined(_WIN32)
    parent = CreateWindowExW(
        0,
        L"STATIC",
        L"gork-adblock-parent",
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
    GorkHwnd view = gork_backend_create_view(backend, parent, "https://kagi.com", nullptr);
    expect(view != nullptr, "view creates");

    expect(
        gork_backend_load_url(backend, view, "https://ads.doubleclick.net/pagead") == 0,
        "blocked navigation rejected while enabled");
    expect(
        gork_backend_load_url(backend, view, "https://example.com") == 1,
        "unblocked navigation allowed");

    gork_backend_set_adblock_enabled(backend, 0);
    expect(gork_backend_adblock_enabled(backend) == 0, "toggle disables adblock");
    expect(
        gork_backend_url_is_blocked(backend, "https://ads.doubleclick.net/pixel") == 0,
        "disabled matcher reports allowed");
    expect(
        gork_backend_load_url(backend, view, "https://ads.doubleclick.net/pagead") == 1,
        "blocked domain allowed when toggled off");

    gork_backend_set_adblock_enabled(backend, 1);
    expect(
        gork_backend_load_url(backend, view, "https://tracker.ads.example/x") == 0,
        "re-enabled matcher rejects again");

    gork_backend_destroy_view(backend, view);
    gork_backend_destroy(backend);
#if defined(_WIN32)
    if (parent)
        DestroyWindow(parent);
#endif

    GorkBackend* again = gork_backend_create(&config);
    expect(again != nullptr, "backend recreates after shutdown");
    if (again)
        gork_backend_destroy(again);

    if (g_fails) {
        std::cerr << g_fails << " checks failed\n";
        return 1;
    }
    std::cout << "adblock_tests passed\n";
    return 0;
}
