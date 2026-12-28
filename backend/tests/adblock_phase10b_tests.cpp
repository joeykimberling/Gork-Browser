#include "gork_backend.h"

#include <cstring>
#include <iostream>

#if defined(_WIN32)
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>
#else
#  include <dlfcn.h>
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

void* load_backend_module()
{
#if defined(_WIN32)
    return LoadLibraryW(L"gork_backend_test.dll");
#else
    void* module = dlopen("./libgork_backend_test.so", RTLD_NOW);
    if (!module)
        module = dlopen("libgork_backend_test.so", RTLD_NOW);
    return module;
#endif
}

void* symbol(void* module, const char* name)
{
#if defined(_WIN32)
    return reinterpret_cast<void*>(GetProcAddress(static_cast<HMODULE>(module), name));
#else
    return dlsym(module, name);
#endif
}

}  // namespace

int main()
{
    GorkBackendConfig config {};
    config.abi_version = GORK_BACKEND_ABI_VERSION;
    config.user_data_dir = "gork-adblock-phase10b";
    config.qa_mode = 1;
    GorkBackend* backend = gork_backend_create(&config);
    expect(backend != nullptr, "backend creates");
    if (!backend)
        return 1;

    expect(gork_backend_set_content_blocker_json(
               backend,
               "[{\"trigger\":{\"url-filter\":\".*doubleclick\\\\.net\"},\"action\":{\"type\":\"block\"}}]")
            == 1,
        "content blocker JSON accepted");
    gork_backend_set_adblock_shield_mode(backend, 1);
    expect(gork_backend_adblock_shield_mode(backend) == 1, "standard shield mode");

    char rewritten[512];
    expect(
        gork_backend_rewrite_adblock_url(
            backend,
            "https://shop.example/item?id=7&utm_source=news&fbclid=abc",
            rewritten,
            sizeof(rewritten))
            > 0,
        "rewrite succeeds");
    expect(std::strstr(rewritten, "utm_source") == nullptr, "utm_source stripped");
    expect(std::strstr(rewritten, "fbclid") == nullptr, "fbclid stripped");
    expect(std::strstr(rewritten, "id=7") != nullptr, "non-tracking param kept");

    gork_backend_set_adblock_shield_mode(backend, 0);
    expect(
        gork_backend_rewrite_adblock_url(
            backend, "https://shop.example/item?utm_source=news", rewritten, sizeof(rewritten))
            > 0,
        "rewrite still returns a URL when shield is off");
    expect(std::strstr(rewritten, "utm_source") != nullptr, "shield off skips param strip");

    GorkHwnd parent = nullptr;
#if defined(_WIN32)
    parent = CreateWindowExW(
        0, L"STATIC", L"gork-adblock-10b", WS_OVERLAPPED, 0, 0, 320, 240, nullptr, nullptr,
        GetModuleHandleW(nullptr), nullptr);
#endif
    gork_backend_set_adblock_shield_mode(backend, 1);
    GorkHwnd view = gork_backend_create_view(backend, parent, "https://kagi.com", nullptr);
    expect(view != nullptr, "view creates");
    expect(
        gork_backend_set_view_adblock(backend, view, 1, ".ad-banner{display:none!important;}", "")
            == 1,
        "per-view shield state accepted");
    expect(
        gork_backend_load_url(backend, view, "https://ads.doubleclick.net/pagead") == 0,
        "blocked navigation rejected");
    expect(gork_backend_view_blocked_count(backend, view) >= 1, "blocked count increments");
    char domains[256];
    expect(
        gork_backend_view_blocked_domains(backend, view, domains, sizeof(domains)) >= 0,
        "blocked domains readable");
    expect(std::strstr(domains, "doubleclick.net") != nullptr, "blocked domain recorded");

    gork_backend_reset_view_adblock_stats(backend, view);
    expect(gork_backend_view_blocked_count(backend, view) == 0, "stats reset");

    expect(
        gork_backend_set_view_adblock(backend, view, 0, "", "") == 1,
        "per-view shield off accepted");
    expect(
        gork_backend_load_url(backend, view, "https://ads.doubleclick.net/pagead") == 1,
        "shield off allows previously blocked navigation");
    expect(
        gork_backend_rewrite_adblock_url(
            backend, "https://shop.example/item?utm_source=news", rewritten, sizeof(rewritten))
            > 0,
        "global rewrite still available");

    gork_backend_destroy_view(backend, view);
    gork_backend_destroy(backend);
#if defined(_WIN32)
    if (parent)
        DestroyWindow(parent);
#endif

    void* module = load_backend_module();
    expect(module != nullptr, "optional ABI module loads");
    if (module) {
        expect(symbol(module, "gork_backend_set_adblock_shield_mode") != nullptr, "shield export");
        expect(symbol(module, "gork_backend_set_content_blocker_json") != nullptr, "json export");
        expect(symbol(module, "gork_backend_set_view_adblock") != nullptr, "view adblock export");
        expect(symbol(module, "gork_backend_view_blocked_count") != nullptr, "count export");
    }

    if (g_fails) {
        std::cerr << g_fails << " checks failed\n";
        return 1;
    }
    std::cout << "adblock_phase10b_tests passed\n";
    return 0;
}
