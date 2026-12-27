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
    config.user_data_dir = "gork-shutdown-order-profile";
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
        L"gork-shutdown-parent",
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

    GorkHwnd view = gork_backend_create_view(backend, parent, "about:blank", nullptr);
    expect(view != nullptr, "view creates");

    // qa-smoke S6: WM_CLOSE destroys views, then the parent HWND, then the
    // backend. Destroying the parent first matches DestroyWindow after
    // shutdown() has already torn down WebKit children.
    gork_backend_destroy_view(backend, view);
#if defined(_WIN32)
    if (parent) {
        DestroyWindow(parent);
        parent = nullptr;
    }
#endif
    gork_backend_destroy(backend);

    GorkBackend* again = gork_backend_create(&config);
    expect(again != nullptr, "backend recreates after parent-then-backend teardown");
    if (again)
        gork_backend_destroy(again);

    if (g_fails) {
        std::cerr << g_fails << " shutdown order checks failed\n";
        return 1;
    }
    std::cout << "shutdown_order_tests passed\n";
    return 0;
}
