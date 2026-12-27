// Upstream WebKit PORT=Win C API plugin.
// Kagi-fork-only APIs are intentionally unused so this compiles against
// upstream headers:
//   WKPageSetFullScreenClient, WKPageTakeSnapshotData, WKViewSetUseDarkAppearance,
//   WKInspectorSetWinClient, WKURLSchemeHandlerRef, WKNavigationActionGetModifiers,
//   WKURLResponseGetExpectedContentLength64.

#include "engine_internal.h"
#include "memory_config.h"

#if defined(_WIN32)
#  include <WebKit/WKContextConfigurationRef.h>
#  include <WebKit/WKContextRef.h>
#  include <WebKit/WKPageConfigurationRef.h>
#  include <WebKit/WKPageRef.h>
#  include <WebKit/WKStringRef.h>
#  include <WebKit/WKURLRef.h>
#  include <WebKit/WKURLRequestRef.h>
#  include <WebKit/WKView.h>
#  include <WebKit/WKWebsiteDataStoreConfigurationRef.h>
#  include <WebKit/WKWebsiteDataStoreRef.h>
#  include <WebKit/WebKit2_C.h>
#endif

#include <string>

#if defined(_WIN32)
namespace {

WKStringRef wk_string(const std::string& utf8)
{
    return WKStringCreateWithUTF8CString(utf8.c_str());
}

std::string from_wk(WKStringRef value)
{
    if (!value)
        return {};
    const size_t max = WKStringGetMaximumUTF8CStringSize(value);
    std::string out(max, '\0');
    const size_t n = WKStringGetUTF8CString(value, out.data(), max);
    if (n > 0)
        out.resize(n - 1);
    return out;
}

}  // namespace
#endif

GorkHwnd engine_create_native_view(
    GorkEngine* engine,
    GorkHwnd parent,
    const char* url,
    const GorkViewCallbacks* callbacks)
{
    EngineView view;
    view.parent = parent;
    const char* requested = url ? url : "about:blank";
    if (engine && engine->adblock.url_is_blocked(requested))
        requested = "about:blank";
    view.url = requested;
    view.title = view.url;
    view.history.push_back(view.url);
    view.history_index = 0;
    if (callbacks)
        view.callbacks = *callbacks;

#if defined(_WIN32)
    auto memory = gork::WebKitMemoryConfig::defaults();
    (void)memory;

    WKWebsiteDataStoreConfigurationRef store_conf = WKWebsiteDataStoreConfigurationCreate();
    WKWebsiteDataStoreRef store = WKWebsiteDataStoreCreateWithConfiguration(store_conf);
    WKRelease(store_conf);

    WKContextConfigurationRef context_conf = WKContextConfigurationCreate();
    WKContextRef context = WKContextCreateWithConfiguration(context_conf);
    WKRelease(context_conf);

    WKPageConfigurationRef page_conf = WKPageConfigurationCreate();
    WKPageConfigurationSetContext(page_conf, context);
    WKPageConfigurationSetWebsiteDataStore(page_conf, store);

    RECT rect { 0, 0, 100, 100 };
    WKViewRef wk_view = WKViewCreate(rect, page_conf, parent);
    WKPageRef page = WKViewGetPage(wk_view);
    view.wk_view = const_cast<void*>(static_cast<const void*>(wk_view));
    view.wk_page = const_cast<void*>(static_cast<const void*>(page));
    view.hwnd = WKViewGetWindow(wk_view);
    view.loading = true;
    WKPageLoaderClientV0 loader {};
    loader.base.version = 0;
    loader.base.clientInfo = engine;
    loader.didFinishLoadForFrame = [](WKPageRef page_ref, WKFrameRef, WKTypeRef, const void* info) {
        auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
        if (!eng)
            return;
        for (auto& [hwnd, item] : eng->views) {
            (void)hwnd;
            if (item.wk_page == page_ref) {
                item.loading = false;
                if (item.callbacks.on_loading_changed)
                    item.callbacks.on_loading_changed(item.callbacks.user, 0, 1.0);
            }
        }
    };
    loader.didFailLoadWithErrorForFrame =
        [](WKPageRef page_ref, WKFrameRef, WKErrorRef, WKTypeRef, const void* info) {
            auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
            if (!eng)
                return;
            for (auto& [hwnd, item] : eng->views) {
                (void)hwnd;
                if (item.wk_page == page_ref) {
                    item.loading = false;
                    if (item.callbacks.on_loading_changed)
                        item.callbacks.on_loading_changed(item.callbacks.user, 0, 1.0);
                }
            }
        };
    WKPageSetPageLoaderClient(page, &loader.base);

    WKPagePolicyClientV0 policy {};
    policy.base.version = 0;
    policy.base.clientInfo = engine;
    policy.decidePolicyForNavigationAction = [](WKPageRef,
                                                WKFrameRef,
                                                WKFrameNavigationType,
                                                WKEventModifiers,
                                                WKEventMouseButton,
                                                WKFrameRef,
                                                WKURLRequestRef request,
                                                WKFramePolicyListenerRef listener,
                                                WKTypeRef,
                                                const void* info) {
        auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
        bool blocked = false;
        if (eng && request) {
            WKURLRef request_url = WKURLRequestCopyURL(request);
            if (request_url) {
                WKStringRef host_or_url = WKURLCopyString(request_url);
                const std::string url = from_wk(host_or_url);
                blocked = eng->adblock.url_is_blocked(url.c_str());
                if (host_or_url)
                    WKRelease(host_or_url);
                WKRelease(request_url);
            }
        }
        if (blocked)
            WKFramePolicyListenerIgnore(listener);
        else
            WKFramePolicyListenerUse(listener);
    };
    WKPageSetPagePolicyClient(page, &policy.base);

    WKStringRef wk_url = wk_string(view.url);
    WKURLRef parsed = WKURLCreateWithUTF8CString(view.url.c_str());
    WKPageLoadURL(page, parsed);
    WKRelease(parsed);
    WKRelease(wk_url);
    WKRelease(page_conf);
    WKRelease(store);
    WKRelease(context);
#else
    static uintptr_t next = 1;
    view.hwnd = reinterpret_cast<GorkHwnd>(next++);
#endif

    GorkHwnd hwnd = view.hwnd;
    engine->views[hwnd] = std::move(view);
    return hwnd;
}

void engine_destroy_native_view(GorkEngine* engine, GorkHwnd view)
{
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return;
#if defined(_WIN32)
    if (it->second.wk_page)
        WKPageClose(static_cast<WKPageRef>(it->second.wk_page));
    if (it->second.hwnd)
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
    if (it->second.hwnd)
        MoveWindow(it->second.hwnd, rect.x, rect.y, rect.width, rect.height, TRUE);
    if (it->second.wk_view) {
        WKRect frame { { 0, 0 }, { static_cast<double>(rect.width), static_cast<double>(rect.height) } };
        WKViewSetViewFrame(static_cast<WKViewRef>(it->second.wk_view), frame);
    }
#else
    (void)rect;
#endif
}

int engine_load_native_url(GorkEngine* engine, GorkHwnd view, const char* url)
{
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return 0;
    const char* requested = url ? url : "about:blank";
    if (engine->adblock.url_is_blocked(requested))
        return 0;
    it->second.url = requested;
    it->second.loading = true;
    ++it->second.load_generation;
    if (it->second.callbacks.on_loading_changed)
        it->second.callbacks.on_loading_changed(it->second.callbacks.user, 1, 0.05);
#if defined(_WIN32)
    if (it->second.wk_page) {
        WKURLRef parsed = WKURLCreateWithUTF8CString(it->second.url.c_str());
        WKPageLoadURL(static_cast<WKPageRef>(it->second.wk_page), parsed);
        WKRelease(parsed);
    } else {
        it->second.loading = false;
        if (it->second.callbacks.on_loading_changed)
            it->second.callbacks.on_loading_changed(it->second.callbacks.user, 0, 1.0);
    }
#else
    it->second.loading = false;
    if (it->second.callbacks.on_loading_changed)
        it->second.callbacks.on_loading_changed(it->second.callbacks.user, 0, 1.0);
#endif
    if (it->second.callbacks.on_url_changed)
        it->second.callbacks.on_url_changed(it->second.callbacks.user, it->second.url.c_str());
    return 1;
}

void engine_reload_native_view(GorkEngine* engine, GorkHwnd view, int bypass_cache)
{
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return;
    if (engine->adblock.url_is_blocked(it->second.url.c_str()))
        return;
    it->second.last_reload_bypass_cache = bypass_cache != 0 ? 1 : 0;
    it->second.loading = true;
    ++it->second.load_generation;
    if (it->second.callbacks.on_loading_changed)
        it->second.callbacks.on_loading_changed(it->second.callbacks.user, 1, 0.05);
#if defined(_WIN32)
    if (it->second.wk_page) {
        if (bypass_cache)
            WKPageReloadFromOrigin(static_cast<WKPageRef>(it->second.wk_page));
        else
            WKPageReload(static_cast<WKPageRef>(it->second.wk_page));
    } else {
        it->second.loading = false;
        if (it->second.callbacks.on_loading_changed)
            it->second.callbacks.on_loading_changed(it->second.callbacks.user, 0, 1.0);
    }
#else
    it->second.loading = false;
    if (it->second.callbacks.on_loading_changed)
        it->second.callbacks.on_loading_changed(it->second.callbacks.user, 0, 1.0);
#endif
}

int engine_last_reload_bypass_cache(GorkEngine* engine, GorkHwnd view)
{
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return -1;
    return it->second.last_reload_bypass_cache;
}

void engine_go_back_native_view(GorkEngine* engine, GorkHwnd view)
{
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return;
#if defined(_WIN32)
    if (it->second.wk_page)
        WKPageGoBack(static_cast<WKPageRef>(it->second.wk_page));
#else
    if (it->second.history_index == 0)
        return;
    it->second.history_index -= 1;
    it->second.url = it->second.history[it->second.history_index];
    it->second.title = it->second.url;
#endif
}

void engine_go_forward_native_view(GorkEngine* engine, GorkHwnd view)
{
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return;
#if defined(_WIN32)
    if (it->second.wk_page)
        WKPageGoForward(static_cast<WKPageRef>(it->second.wk_page));
#else
    if (it->second.history.empty() || it->second.history_index + 1 >= it->second.history.size())
        return;
    it->second.history_index += 1;
    it->second.url = it->second.history[it->second.history_index];
    it->second.title = it->second.url;
#endif
}

void engine_stop_native_view(GorkEngine* engine, GorkHwnd view)
{
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return;
    it->second.loading = false;
    ++it->second.load_generation;
#if defined(_WIN32)
    if (it->second.wk_page)
        WKPageStopLoading(static_cast<WKPageRef>(it->second.wk_page));
#endif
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
    if (it->second.wk_page)
        WKPageClose(static_cast<WKPageRef>(it->second.wk_page));
    it->second.wk_page = nullptr;
    if (it->second.hwnd)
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
    const std::string url = it->second.url;
    const GorkHwnd parent = it->second.parent;
    GorkViewCallbacks callbacks = it->second.callbacks;
    engine_destroy_native_view(engine, view);
    return engine_create_native_view(engine, parent, url.c_str(), &callbacks);
}

int engine_view_is_loading(GorkEngine* engine, GorkHwnd view)
{
    auto it = engine->views.find(view);
    return it != engine->views.end() && it->second.loading ? 1 : 0;
}

void engine_prepare_destroy(GorkEngine*) {}

const char* engine_webkit_version_string(void)
{
    return "WebKit PORT=Win";
}
