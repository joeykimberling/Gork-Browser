#include "gork_backend.h"

#include <chrono>
#include <iostream>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

#if defined(_WIN32)
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>
#endif

namespace {

int g_fails = 0;
std::mutex g_mu;
std::vector<std::string> g_urls;
std::vector<std::string> g_titles;

void expect(bool cond, const char* msg)
{
    if (!cond) {
        std::cerr << "FAIL: " << msg << "\n";
        ++g_fails;
    }
}

void on_url(void*, const char* url)
{
    if (!url || !url[0])
        return;
    std::lock_guard<std::mutex> lock(g_mu);
    g_urls.emplace_back(url);
}

void on_title(void*, const char* title)
{
    if (!title || !title[0])
        return;
    std::lock_guard<std::mutex> lock(g_mu);
    g_titles.emplace_back(title);
}

bool wait_for_url(const std::string& needle, int timeout_ms)
{
    const auto deadline = std::chrono::steady_clock::now() + std::chrono::milliseconds(timeout_ms);
    while (std::chrono::steady_clock::now() < deadline) {
        {
            std::lock_guard<std::mutex> lock(g_mu);
            for (const auto& url : g_urls) {
                if (url == needle)
                    return true;
            }
        }
        std::this_thread::sleep_for(std::chrono::milliseconds(10));
    }
    return false;
}

bool saw_title()
{
    std::lock_guard<std::mutex> lock(g_mu);
    return !g_titles.empty();
}

}  // namespace

int main()
{
    GorkBackendConfig config {};
    config.abi_version = GORK_BACKEND_ABI_VERSION;
    config.user_data_dir = "gork-nav-callback-profile";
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
        L"gork-nav-parent",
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

    GorkViewCallbacks callbacks {};
    callbacks.on_url_changed = &on_url;
    callbacks.on_title_changed = &on_title;
    GorkHwnd view = gork_backend_create_view(backend, parent, "https://kagi.com", &callbacks);
    expect(view != nullptr, "view creates");
    expect(wait_for_url("https://kagi.com", 1000), "create emits on_url_changed");
    expect(saw_title(), "create emits on_title_changed");

    {
        std::lock_guard<std::mutex> lock(g_mu);
        g_urls.clear();
        g_titles.clear();
    }
    expect(gork_backend_load_url(backend, view, "https://example.com") == 1, "example.com load starts");
    expect(wait_for_url("https://example.com", 1000), "load emits requested URL");
    expect(
        wait_for_url("https://www.example.com/", 1000),
        "stub redirect emits committed www.example.com URL");
    expect(saw_title(), "redirect/load emits on_title_changed");

    {
        std::lock_guard<std::mutex> lock(g_mu);
        g_urls.clear();
        g_titles.clear();
    }
    gork_backend_go_back(backend, view);
    expect(wait_for_url("https://kagi.com", 1000), "go_back emits URL callback");

    gork_backend_destroy_view(backend, view);
    gork_backend_destroy(backend);
#if defined(_WIN32)
    if (parent)
        DestroyWindow(parent);
#endif

    if (g_fails) {
        std::cerr << g_fails << " navigation callback checks failed\n";
        return 1;
    }
    std::cout << "navigation_callback_tests passed\n";
    return 0;
}
