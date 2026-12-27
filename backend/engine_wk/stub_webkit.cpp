#include "engine_internal.h"

#include <chrono>
#include <cstring>
#include <string>
#include <thread>

#if defined(_WIN32)
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>
#endif

namespace {

#if defined(_WIN32)
const wchar_t kStubClass[] = L"GorkStubWebKitView";

LRESULT CALLBACK StubProc(HWND hwnd, UINT msg, WPARAM wparam, LPARAM lparam)
{
    switch (msg) {
    case WM_PAINT: {
        PAINTSTRUCT ps;
        HDC hdc = BeginPaint(hwnd, &ps);
        RECT rc;
        GetClientRect(hwnd, &rc);
        FillRect(hdc, &rc, reinterpret_cast<HBRUSH>(GetStockObject(WHITE_BRUSH)));
        const wchar_t* text = L"Gork WebKit stub view";
        DrawTextW(hdc, text, -1, &rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        EndPaint(hwnd, &ps);
        return 0;
    }
    default:
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
}

void ensure_class()
{
    static bool registered = false;
    if (registered)
        return;
    WNDCLASSW wc {};
    wc.lpfnWndProc = StubProc;
    wc.hInstance = GetModuleHandleW(nullptr);
    wc.lpszClassName = kStubClass;
    wc.hbrBackground = reinterpret_cast<HBRUSH>(GetStockObject(WHITE_BRUSH));
    RegisterClassW(&wc);
    registered = true;
}
#endif

}  // namespace

GorkHwnd engine_create_native_view(
    GorkEngine* engine,
    GorkHwnd parent,
    const char* url,
    const GorkViewCallbacks* callbacks)
{
    EngineView view;
    view.parent = parent;
    view.url = url ? url : "about:blank";
    view.title = view.url;
    view.history.push_back(view.url);
    view.history_index = 0;
    if (callbacks)
        view.callbacks = *callbacks;

#if defined(_WIN32)
    ensure_class();
    const DWORD style = parent ? (WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS) : WS_POPUP;
    HWND hwnd = CreateWindowExW(
        0,
        kStubClass,
        L"GorkStubWebKitView",
        style,
        0,
        0,
        100,
        100,
        parent,
        nullptr,
        GetModuleHandleW(nullptr),
        nullptr);
    view.hwnd = hwnd;
#else
    static uintptr_t next = 1;
    view.hwnd = reinterpret_cast<GorkHwnd>(next++);
#endif

    if (view.callbacks.on_url_changed)
        view.callbacks.on_url_changed(view.callbacks.user, view.url.c_str());
    if (view.callbacks.on_title_changed)
        view.callbacks.on_title_changed(view.callbacks.user, view.title.c_str());

    GorkHwnd view_hwnd = view.hwnd;
    engine->views[view_hwnd] = std::move(view);
    return view_hwnd;
}

void engine_destroy_native_view(GorkEngine* engine, GorkHwnd view)
{
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return;
#if defined(_WIN32)
    if (it->second.hwnd && IsWindow(it->second.hwnd))
        DestroyWindow(it->second.hwnd);
#endif
    engine->views.erase(it);
}

void engine_resize_native_view(GorkEngine* engine, GorkHwnd view, GorkViewRect rect)
{
    auto it = engine->views.find(view);
    if (it == engine->views.end() || it->second.sleeping)
        return;
#if defined(_WIN32)
    MoveWindow(it->second.hwnd, rect.x, rect.y, rect.width, rect.height, TRUE);
#else
    (void)rect;
#endif
}

int engine_load_native_url(GorkEngine* engine, GorkHwnd view, const char* url)
{
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return 0;
    if (it->second.sleeping)
        engine_wake_native_view(engine, view);
    const std::string next = url ? url : "about:blank";
    if (it->second.history.empty() || it->second.history[it->second.history_index] != next) {
        if (!it->second.history.empty() && it->second.history_index + 1 < it->second.history.size())
            it->second.history.resize(it->second.history_index + 1);
        it->second.history.push_back(next);
        it->second.history_index = it->second.history.size() - 1;
    }
    it->second.url = next;
    it->second.title = it->second.url;
    it->second.loading = true;
    const uint64_t generation = ++it->second.load_generation;
    if (it->second.callbacks.on_loading_changed)
        it->second.callbacks.on_loading_changed(it->second.callbacks.user, 1, 0.1);
    if (it->second.callbacks.on_url_changed)
        it->second.callbacks.on_url_changed(it->second.callbacks.user, it->second.url.c_str());
    if (it->second.callbacks.on_title_changed)
        it->second.callbacks.on_title_changed(it->second.callbacks.user, it->second.title.c_str());
    GorkEngine* engine_ptr = engine;
    GorkHwnd view_hwnd = view;
    std::thread([engine_ptr, view_hwnd, generation]() {
        std::this_thread::sleep_for(std::chrono::milliseconds(250));
        auto it = engine_ptr->views.find(view_hwnd);
        if (it == engine_ptr->views.end())
            return;
        if (it->second.load_generation != generation || !it->second.loading)
            return;
        it->second.loading = false;
        if (it->second.callbacks.on_loading_changed)
            it->second.callbacks.on_loading_changed(it->second.callbacks.user, 0, 1.0);
    }).detach();
#if defined(_WIN32)
    InvalidateRect(it->second.hwnd, nullptr, TRUE);
#endif
    return 1;
}

void engine_go_back_native_view(GorkEngine* engine, GorkHwnd view)
{
    auto it = engine->views.find(view);
    if (it == engine->views.end() || it->second.history_index == 0)
        return;
    it->second.history_index -= 1;
    const std::string url = it->second.history[it->second.history_index];
    it->second.url = url;
    it->second.title = url;
    if (it->second.callbacks.on_url_changed)
        it->second.callbacks.on_url_changed(it->second.callbacks.user, it->second.url.c_str());
    if (it->second.callbacks.on_title_changed)
        it->second.callbacks.on_title_changed(it->second.callbacks.user, it->second.title.c_str());
#if defined(_WIN32)
    InvalidateRect(it->second.hwnd, nullptr, TRUE);
#endif
}

void engine_go_forward_native_view(GorkEngine* engine, GorkHwnd view)
{
    auto it = engine->views.find(view);
    if (it == engine->views.end() || it->second.history.empty())
        return;
    if (it->second.history_index + 1 >= it->second.history.size())
        return;
    it->second.history_index += 1;
    const std::string url = it->second.history[it->second.history_index];
    it->second.url = url;
    it->second.title = url;
    if (it->second.callbacks.on_url_changed)
        it->second.callbacks.on_url_changed(it->second.callbacks.user, it->second.url.c_str());
    if (it->second.callbacks.on_title_changed)
        it->second.callbacks.on_title_changed(it->second.callbacks.user, it->second.title.c_str());
#if defined(_WIN32)
    InvalidateRect(it->second.hwnd, nullptr, TRUE);
#endif
}

void engine_stop_native_view(GorkEngine* engine, GorkHwnd view)
{
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return;
    it->second.loading = false;
    ++it->second.load_generation;
    if (it->second.callbacks.on_loading_changed)
        it->second.callbacks.on_loading_changed(it->second.callbacks.user, 0, 1.0);
}

void engine_sleep_native_view(GorkEngine* engine, GorkHwnd view)
{
    auto it = engine->views.find(view);
    if (it == engine->views.end() || it->second.sleeping)
        return;
    it->second.sleeping = true;
#if defined(_WIN32)
    ShowWindow(it->second.hwnd, SW_HIDE);
#endif
}

GorkHwnd engine_wake_native_view(GorkEngine* engine, GorkHwnd view)
{
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return view;
    if (!it->second.sleeping)
        return view;
    it->second.sleeping = false;
#if defined(_WIN32)
    ShowWindow(it->second.hwnd, SW_SHOW);
#endif
    engine_load_native_url(engine, view, it->second.url.c_str());
    return view;
}

int engine_view_is_loading(GorkEngine* engine, GorkHwnd view)
{
    auto it = engine->views.find(view);
    return it != engine->views.end() && it->second.loading ? 1 : 0;
}

const char* engine_webkit_version_string(void)
{
    return "WebKit PORT=Win stub";
}
