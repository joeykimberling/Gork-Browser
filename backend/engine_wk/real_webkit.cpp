// Upstream WebKit PORT=Win C API plugin.
// Kagi-fork-only APIs are intentionally unused so this compiles against
// upstream headers:
//   WKPageSetFullScreenClient, WKPageTakeSnapshotData, WKViewSetUseDarkAppearance,
//   WKInspectorSetWinClient, WKURLSchemeHandlerRef, WKNavigationActionGetModifiers,
//   WKURLResponseGetExpectedContentLength64.

#include "engine_internal.h"
#include "js_escape.h"
#include "memory_config.h"
#include "page_context.h"

#if defined(_WIN32)
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>
#  include <WebKit/WKBase.h>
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
#  if defined(__has_include)
#    if __has_include(<WebKit/WKSerializedScriptValue.h>)
#      include <WebKit/WKSerializedScriptValue.h>
#      define GORK_HAS_WK_SERIALIZED_SCRIPT_VALUE 1
#    endif
#    if __has_include(<JavaScriptCore/JavaScript.h>)
#      include <JavaScriptCore/JavaScript.h>
#      define GORK_HAS_JAVASCRIPTCORE 1
#    endif
#  endif
#endif

#include <chrono>
#include <condition_variable>
#include <memory>
#include <mutex>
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

struct JsExtractWait {
    std::mutex mu;
    std::condition_variable cv;
    bool done = false;
    std::string text;
};

void finish_js_wait(JsExtractWait* wait, std::string text)
{
    if (!wait)
        return;
    {
        std::lock_guard<std::mutex> lock(wait->mu);
        wait->text = std::move(text);
        wait->done = true;
    }
    wait->cv.notify_all();
}

bool wait_for_js(JsExtractWait* wait, uint32_t timeout_ms)
{
    const auto deadline = std::chrono::steady_clock::now() + std::chrono::milliseconds(timeout_ms);
    while (std::chrono::steady_clock::now() < deadline) {
        {
            std::unique_lock<std::mutex> lock(wait->mu);
            if (wait->done)
                return true;
        }
        MSG msg;
        bool saw_quit = false;
        while (PeekMessageW(&msg, nullptr, 0, 0, PM_REMOVE)) {
            if (msg.message == WM_QUIT) {
                PostQuitMessage(static_cast<int>(msg.wParam));
                saw_quit = true;
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if (saw_quit)
            break;
        std::unique_lock<std::mutex> lock(wait->mu);
        wait->cv.wait_for(lock, std::chrono::milliseconds(10), [&] { return wait->done; });
        if (wait->done)
            return true;
    }
    std::lock_guard<std::mutex> lock(wait->mu);
    return wait->done;
}

std::string bounded_extract_script(uint32_t max_chars)
{
    return std::string("(function(){try{var t=document.body?document.body.innerText:'';")
        + "if(!t&&document.documentElement)t=document.documentElement.innerText||'';"
        + "t=String(t||'');if(t.length>" + std::to_string(max_chars) + ")t=t.slice(0,"
        + std::to_string(max_chars) + ");return t;}catch(e){return '';}})()";
}

using JsExtractHolder = std::shared_ptr<JsExtractWait>;

JsExtractHolder take_js_holder(void* context)
{
    std::unique_ptr<JsExtractHolder> holder(static_cast<JsExtractHolder*>(context));
    if (!holder)
        return {};
    return *holder;
}

#if defined(GORK_HAS_WK_SERIALIZED_SCRIPT_VALUE) && defined(GORK_HAS_JAVASCRIPTCORE)
void on_run_javascript(WKSerializedScriptValueRef result, WKErrorRef, void* context)
{
    JsExtractHolder wait = take_js_holder(context);
    std::string text;
    if (result) {
        JSGlobalContextRef script_context = JSGlobalContextCreate(nullptr);
        if (script_context) {
            JSValueRef value = WKSerializedScriptValueDeserialize(result, script_context, nullptr);
            if (value) {
                JSStringRef js_string = JSValueToStringCopy(script_context, value, nullptr);
                if (js_string) {
                    const size_t max = JSStringGetMaximumUTF8CStringSize(js_string);
                    std::string buffer(max, '\0');
                    const size_t n = JSStringGetUTF8CString(js_string, buffer.data(), max);
                    if (n > 0)
                        buffer.resize(n - 1);
                    text = std::move(buffer);
                    JSStringRelease(js_string);
                }
            }
            JSGlobalContextRelease(script_context);
        }
    }
    finish_js_wait(wait.get(), std::move(text));
}
#endif

void on_evaluate_javascript(WKTypeRef result, WKErrorRef, void* context)
{
    JsExtractHolder wait = take_js_holder(context);
    std::string text;
    if (result && WKGetTypeID(result) == WKStringGetTypeID())
        text = from_wk(static_cast<WKStringRef>(const_cast<void*>(result)));
    finish_js_wait(wait.get(), std::move(text));
}

std::string run_extract_javascript(WKPageRef page, uint32_t max_chars)
{
    if (!page)
        return {};
    HMODULE webkit = GetModuleHandleW(L"WebKit.dll");
    if (!webkit)
        webkit = GetModuleHandleW(L"WebKit2.dll");
    if (!webkit)
        return {};

    auto state = std::make_shared<JsExtractWait>();
    const std::string script = bounded_extract_script(max_chars);
    WKStringRef wk_script = wk_string(script);

#if defined(GORK_HAS_WK_SERIALIZED_SCRIPT_VALUE) && defined(GORK_HAS_JAVASCRIPTCORE)
    using RunJsFn = void (*)(WKPageRef, WKStringRef, void*, void (*)(WKSerializedScriptValueRef, WKErrorRef, void*));
    auto run_js = reinterpret_cast<RunJsFn>(GetProcAddress(webkit, "WKPageRunJavaScriptInMainFrame"));
    if (run_js) {
        auto* ctx = new JsExtractHolder(state);
        run_js(page, wk_script, ctx, &on_run_javascript);
        const bool ok = wait_for_js(state.get(), 2000);
        WKRelease(wk_script);
        std::lock_guard<std::mutex> lock(state->mu);
        return ok ? state->text : std::string();
    }
#endif

    using EvalJsFn = void (*)(WKPageRef, WKStringRef, void*, void (*)(WKTypeRef, WKErrorRef, void*));
    auto eval_js = reinterpret_cast<EvalJsFn>(GetProcAddress(webkit, "WKPageEvaluateJavaScriptInMainFrame"));
    if (eval_js) {
        auto* ctx = new JsExtractHolder(state);
        eval_js(page, wk_script, ctx, &on_evaluate_javascript);
        const bool ok = wait_for_js(state.get(), 2000);
        WKRelease(wk_script);
        std::lock_guard<std::mutex> lock(state->mu);
        return ok ? state->text : std::string();
    }

    WKRelease(wk_script);
    return {};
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

int engine_extract_page_context(
    GorkEngine* engine,
    GorkHwnd view,
    uint32_t max_chars,
    char* out_buf,
    uint32_t out_buf_len)
{
    if (!out_buf || out_buf_len == 0)
        return -1;
    out_buf[0] = '\0';
    if (!engine || !view)
        return -1;

#if defined(_WIN32)
    thread_local bool in_js_extract = false;
    if (in_js_extract)
        return -1;
#endif

    std::string url;
    std::string title;
#if defined(_WIN32)
    WKPageRef page = nullptr;
#endif
    {
        auto it = engine->views.find(view);
        if (it == engine->views.end())
            return -1;
        url = it->second.url;
        title = it->second.title;
#if defined(_WIN32)
        page = static_cast<WKPageRef>(it->second.wk_page);
        if (page)
            WKRetain(page);
#endif
    }

    std::string text;
#if defined(_WIN32)
    struct ExtractGuard {
        bool& flag;
        explicit ExtractGuard(bool& flag)
            : flag(flag)
        {
            flag = true;
        }
        ~ExtractGuard() { flag = false; }
    } guard(in_js_extract);
    if (page)
        text = run_extract_javascript(page, gork_clamp_max_chars(max_chars));
    if (page)
        WKRelease(page);
#endif
    if (text.empty()) {
        text = "URL: " + url + "\nTitle: " + title;
    }
    return gork_copy_page_context(text, max_chars, out_buf, out_buf_len);
}

int engine_autofill_credentials(
    GorkEngine* engine,
    GorkHwnd view,
    const char* username_utf8,
    const char* password_utf8,
    const char* expected_origin_utf8)
{
    if (!engine || !view || !username_utf8 || !password_utf8
        || !gork_expected_origin_is_https(expected_origin_utf8))
        return 0;

#if defined(_WIN32)
    WKPageRef page = nullptr;
    {
        auto it = engine->views.find(view);
        if (it == engine->views.end())
            return 0;
        page = static_cast<WKPageRef>(it->second.wk_page);
        if (page)
            WKRetain(page);
    }
    if (!page)
        return 0;

    HMODULE webkit = GetModuleHandleW(L"WebKit.dll");
    if (!webkit)
        webkit = GetModuleHandleW(L"WebKit2.dll");
    if (!webkit) {
        WKRelease(page);
        return 0;
    }

    const std::string script =
        gork_autofill_script(username_utf8, password_utf8, expected_origin_utf8);
    WKStringRef wk_script = wk_string(script);

    using AutofillHolder = std::shared_ptr<int>;
    auto sink = std::make_shared<int>(1);
    auto* ctx = new AutofillHolder(sink);

    using EvalJsFn = void (*)(WKPageRef, WKStringRef, void*, void (*)(WKTypeRef, WKErrorRef, void*));
    auto eval_js = reinterpret_cast<EvalJsFn>(
        GetProcAddress(webkit, "WKPageEvaluateJavaScriptInMainFrame"));
    using RunJsFn = void (*)(WKPageRef, WKStringRef, void*, void (*)(WKSerializedScriptValueRef, WKErrorRef, void*));
    auto run_js = reinterpret_cast<RunJsFn>(GetProcAddress(webkit, "WKPageRunJavaScriptInMainFrame"));

    if (run_js) {
        run_js(
            page,
            wk_script,
            ctx,
            [](WKSerializedScriptValueRef, WKErrorRef, void* context) {
                std::unique_ptr<AutofillHolder> holder(static_cast<AutofillHolder*>(context));
                (void)holder;
            });
        WKRelease(wk_script);
        WKRelease(page);
        return 1;
    }
    if (eval_js) {
        eval_js(
            page,
            wk_script,
            ctx,
            [](WKTypeRef, WKErrorRef, void* context) {
                std::unique_ptr<AutofillHolder> holder(static_cast<AutofillHolder*>(context));
                (void)holder;
            });
        WKRelease(wk_script);
        WKRelease(page);
        return 1;
    }

    delete ctx;
    WKRelease(wk_script);
    WKRelease(page);
    return 0;
#else
    (void)engine;
    (void)view;
    (void)username_utf8;
    (void)password_utf8;
    (void)expected_origin_utf8;
    return 0;
#endif
}

const char* engine_webkit_version_string(void)
{
    return "WebKit PORT=Win";
}
