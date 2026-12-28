// Upstream WebKit PORT=Win C API plugin.
// Kagi-fork-only APIs are intentionally unused so this compiles against
// upstream headers:
//   WKPageSetFullScreenClient, WKPageTakeSnapshotData, WKViewSetUseDarkAppearance,
//   WKInspectorSetWinClient, WKURLSchemeHandlerRef, WKNavigationActionGetModifiers,
//   WKURLResponseGetExpectedContentLength64.

#include "client_cert.h"
#include "engine_internal.h"
#include "js_escape.h"
#include "memory_config.h"
#include "page_context.h"
#include "pane_host.h"
#include "secure_zero.h"
#include "security_policy.h"

#if defined(_WIN32)
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>
#  include <WebKit/WKBase.h>
#  include <WebKit/WKContextConfigurationRef.h>
#  include <WebKit/WKContext.h>
#  include <WebKit/WKContextPrivate.h>
#  include <WebKit/WKFramePolicyListener.h>
#  include <WebKit/WKNavigationActionRef.h>
#  include <WebKit/WKNavigationResponseRef.h>
#  include <WebKit/WKPageLoadTypes.h>
#  include <WebKit/WKURLResponse.h>
#  include <WebKit/WKPageConfigurationRef.h>
#  include <WebKit/WKPageNavigationClient.h>
#  include <WebKit/WKPage.h>
#  if defined(__has_include)
#    if __has_include(<WebKit/WKPageUIClient.h>)
#      include <WebKit/WKPageUIClient.h>
#      define GORK_HAS_WK_UI_CLIENT 1
#    endif
#    if __has_include(<WebKit/WKAuthenticationChallenge.h>)
#      include <WebKit/WKAuthenticationChallenge.h>
#      include <WebKit/WKAuthenticationDecisionListener.h>
#      include <WebKit/WKProtectionSpace.h>
#      include <WebKit/WKProtectionSpaceTypes.h>
#      include <WebKit/WKCredential.h>
#      define GORK_HAS_WK_AUTH 1
#    endif
#    if __has_include(<WebKit/WKHTTPCookieStoreRef.h>)
#      include <WebKit/WKHTTPCookieStoreRef.h>
#      include <WebKit/WKCookieManager.h>
#      define GORK_HAS_WK_COOKIE_STORE 1
#    endif
#    if __has_include(<WebKit/WKGeolocationPermissionRequest.h>)
#      include <WebKit/WKGeolocationPermissionRequest.h>
#    endif
#    if __has_include(<WebKit/WKNotificationPermissionRequest.h>)
#      include <WebKit/WKNotificationPermissionRequest.h>
#    endif
#    if __has_include(<WebKit/WKUserMediaPermissionRequest.h>)
#      include <WebKit/WKUserMediaPermissionRequest.h>
#    endif
#  endif
void inject_login_capture(GorkEngine* engine, WKPageRef page);
#  include <WebKit/WKPageStateClient.h>
#  include <WebKit/WKPreferencesRef.h>
#  include <WebKit/WKPreferencesRefPrivate.h>
#  include <WebKit/WKString.h>
#  include <WebKit/WKURL.h>
#  include <WebKit/WKURLRequest.h>
#  include <WebKit/WKView.h>
#  include <WebKit/WKPageFindClient.h>
#  include <WebKit/WKWebsiteDataStoreConfigurationRef.h>
#  include <WebKit/WKWebsiteDataStoreRef.h>
#  include <WebKit/WebKit2_C.h>
#  include <WebKit/WKUserContentControllerRef.h>
#  define GORK_HAS_WK_USER_CONTENT 1
#  include <WebKit/WKUserScriptRef.h>
#  define GORK_HAS_WK_USER_SCRIPT 1
#  if defined(__has_include)
#    if __has_include(<WebKit/WKUserScriptInjectionTime.h>)
#      include <WebKit/WKUserScriptInjectionTime.h>
#    endif
#  endif
#  include <WebKit/WKUserContentExtensionStoreRef.h>
#  define GORK_HAS_WK_CONTENT_EXTENSIONS 1
#  if defined(__has_include)
#    if __has_include(<WebKit/WKScriptMessageRef.h>)
#      include <WebKit/WKScriptMessageRef.h>
#      define GORK_HAS_WK_SCRIPT_MESSAGE 1
#    endif
#    if __has_include(<WebKit/WKFrameInfoRef.h>)
#      include <WebKit/WKFrameInfoRef.h>
#    endif
#    ifndef WKFrameInfoRef_h
typedef const struct OpaqueWKFrameInfo* WKFrameInfoRef;
#    endif
#    if __has_include(<WebKit/WKArray.h>)
#      include <WebKit/WKArray.h>
#      define GORK_HAS_WK_ARRAY 1
#    endif
#    if __has_include(<WebKit/WKUserContentFilterRef.h>)
#      include <WebKit/WKUserContentFilterRef.h>
#      define GORK_HAS_WK_CONTENT_FILTER 1
#    endif
#  endif
#  if defined(__has_include)
#    if __has_include(<WebKit/WKContextDownloadClient.h>)
#      include <WebKit/WKContextDownloadClient.h>
#      define GORK_HAS_WK_DOWNLOAD_CLIENT 1
#    endif
#    if __has_include(<WebKit/WKDownloadRef.h>)
#      include <WebKit/WKDownloadRef.h>
#      define GORK_HAS_WK_DOWNLOAD 1
#    elif __has_include(<WebKit/WKDownload.h>)
#      include <WebKit/WKDownload.h>
#      define GORK_HAS_WK_DOWNLOAD 1
#    endif
#    if __has_include(<WebKit/WKNavigationActionRef.h>)
#      define GORK_HAS_WK_NAVIGATION_ACTION 1
#    endif
#  endif
#  include <shlobj.h>
#  include <knownfolders.h>
#  if defined(__has_include)
#    if __has_include(<WebKit/WKSerializedScriptValue.h>)
#      include <WebKit/WKSerializedScriptValue.h>
#      define GORK_HAS_WK_SERIALIZED_SCRIPT_VALUE 1
#    endif
#    if defined(GORK_HAS_JAVASCRIPTCORE_LIB) && __has_include(<JavaScriptCore/JavaScript.h>)
#      include <JavaScriptCore/JavaScript.h>
#      define GORK_HAS_JAVASCRIPTCORE 1
#    endif
#  endif
#endif

#include <atomic>
#include <chrono>
#include <cmath>
#include <condition_variable>
#include <filesystem>
#include <memory>
#include <mutex>
#include <string>
#include <unordered_map>
#include <vector>

#if defined(_WIN32)
void apply_store_privacy(GorkEngine* engine, WKWebsiteDataStoreRef store);
std::string engine_upgrade_http_url(GorkEngine* engine, const std::string& url);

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
    if (max == 0)
        return {};
    std::string out(max, '\0');
    const size_t n = WKStringGetUTF8CString(value, out.data(), max);
    if (n == 0)
        return {};
    out.resize(n - 1);
    return out;
}

std::string copy_wk_url(WKURLRef url)
{
    if (!url)
        return {};
    WKStringRef text = WKURLCopyString(url);
    std::string out = from_wk(text);
    if (text)
        WKRelease(text);
    return out;
}

std::string copy_page_url(WKPageRef page)
{
    if (!page)
        return {};
    WKURLRef url = WKPageCopyCommittedURL(page);
    if (!url)
        url = WKPageCopyActiveURL(page);
    if (!url)
        url = WKPageCopyPendingAPIRequestURL(page);
    if (!url)
        url = WKPageCopyProvisionalURL(page);
    std::string out = copy_wk_url(url);
    if (url)
        WKRelease(url);
    return out;
}

std::string copy_page_title(WKPageRef page)
{
    if (!page)
        return {};
    WKStringRef title = WKPageCopyTitle(page);
    std::string out = from_wk(title);
    if (title)
        WKRelease(title);
    return out;
}

EngineView* find_view_by_page(GorkEngine* engine, WKPageRef page)
{
    if (!engine || !page)
        return nullptr;
    for (auto& [hwnd, item] : engine->views) {
        (void)hwnd;
        if (item.wk_page == page && !item.destroying)
            return &item;
    }
    return nullptr;
}

void emit_url_changed(GorkEngine* engine, WKPageRef page, const std::string& url)
{
    if (!engine || url.empty())
        return;
    GorkViewCallbacks callbacks {};
    std::string committed = url;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        EngineView* item = find_view_by_page(engine, page);
        if (!item)
            return;
        item->url = committed;
        callbacks = item->callbacks;
    }
    if (callbacks.on_url_changed)
        callbacks.on_url_changed(callbacks.user, committed.c_str());
}

void emit_title_changed(GorkEngine* engine, WKPageRef page, const std::string& title)
{
    if (!engine || title.empty())
        return;
    GorkViewCallbacks callbacks {};
    std::string committed = title;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        EngineView* item = find_view_by_page(engine, page);
        if (!item)
            return;
        item->title = committed;
        callbacks = item->callbacks;
    }
    if (callbacks.on_title_changed)
        callbacks.on_title_changed(callbacks.user, committed.c_str());
}

void install_download_client(GorkEngine* engine);

void emit_loading_changed(GorkEngine* engine, WKPageRef page, int loading, double progress)
{
    if (!engine)
        return;
    GorkViewCallbacks callbacks {};
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        EngineView* item = find_view_by_page(engine, page);
        if (!item)
            return;
        item->loading = loading != 0;
        callbacks = item->callbacks;
    }
    if (callbacks.on_loading_changed)
        callbacks.on_loading_changed(callbacks.user, loading, progress);
}

void sync_navigation_state(GorkEngine* engine, WKPageRef page)
{
    emit_url_changed(engine, page, copy_page_url(page));
    emit_title_changed(engine, page, copy_page_title(page));
}

bool navigation_action_is_main_frame(WKNavigationActionRef action)
{
    if (!action)
        return true;
    HMODULE webkit = GetModuleHandleW(L"WebKit.dll");
    if (!webkit)
        webkit = GetModuleHandleW(L"WebKit2.dll");
    if (!webkit)
        return true;
    using CopyTargetFn = WKFrameInfoRef (*)(WKNavigationActionRef);
    using IsMainFn = bool (*)(WKFrameInfoRef);
    auto copy_target = reinterpret_cast<CopyTargetFn>(
        GetProcAddress(webkit, "WKNavigationActionCopyTargetFrameInfo"));
    auto is_main =
        reinterpret_cast<IsMainFn>(GetProcAddress(webkit, "WKFrameInfoGetIsMainFrame"));
    if (!copy_target || !is_main)
        return true;
    WKFrameInfoRef frame = copy_target(action);
    if (!frame)
        return true;
    const bool main = is_main(frame);
    WKRelease(frame);
    return main;
}

void release_pending_permission(GorkEngine::PendingPermissionRequest& pending, bool deny)
{
    if (!pending.request)
        return;
    if (deny) {
        if (pending.kind == 0)
            WKGeolocationPermissionRequestDeny(
                static_cast<WKGeolocationPermissionRequestRef>(pending.request));
        else if (pending.kind == 1)
            WKNotificationPermissionRequestDeny(
                static_cast<WKNotificationPermissionRequestRef>(pending.request));
        else
            WKUserMediaPermissionRequestDeny(
                static_cast<WKUserMediaPermissionRequestRef>(pending.request),
                kWKPermissionDenied);
    }
    WKRelease(static_cast<WKTypeRef>(pending.request));
    pending.request = nullptr;
}

void drop_pending_permissions_for_view(GorkEngine* engine, GorkHwnd view)
{
    if (!engine)
        return;
    std::vector<uint64_t> ids;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        for (auto& [id, pending] : engine->pending_permissions) {
            if (pending.view == view)
                ids.push_back(id);
        }
    }
    for (uint64_t id : ids) {
        GorkEngine::PendingPermissionRequest pending;
        {
            std::lock_guard<std::mutex> lock(engine->stub_mu);
            auto it = engine->pending_permissions.find(id);
            if (it == engine->pending_permissions.end())
                continue;
            pending = it->second;
            engine->pending_permissions.erase(it);
        }
        release_pending_permission(pending, true);
    }
}

uint64_t hold_permission_request(GorkEngine* engine, GorkHwnd view, int kind, const void* request)
{
    if (!engine || !request)
        return 0;
    WKRetain(static_cast<WKTypeRef>(const_cast<void*>(request)));
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    const uint64_t id = engine->next_security_id++;
    engine->pending_permissions[id] =
        GorkEngine::PendingPermissionRequest{view, kind, const_cast<void*>(request)};
    return id;
}

std::string user_media_kind_label(WKUserMediaPermissionRequestRef request)
{
    HMODULE webkit = GetModuleHandleW(L"WebKit.dll");
    if (!webkit)
        webkit = GetModuleHandleW(L"WebKit2.dll");
    using BoolFn = bool (*)(WKUserMediaPermissionRequestRef);
    BoolFn camera = nullptr;
    BoolFn microphone = nullptr;
    if (webkit) {
        camera = reinterpret_cast<BoolFn>(
            GetProcAddress(webkit, "WKUserMediaPermissionRequestRequiresCameraCapture"));
        microphone = reinterpret_cast<BoolFn>(
            GetProcAddress(webkit, "WKUserMediaPermissionRequestRequiresMicrophoneCapture"));
    }
    const bool wants_camera = camera ? camera(request) : true;
    const bool wants_mic = microphone ? microphone(request) : true;
    if (wants_camera && wants_mic)
        return "user-media";
    if (wants_mic)
        return "microphone";
    return "camera";
}

void emit_permission_event(
    GorkEngine* engine,
    WKPageRef page_ref,
    const std::string& kind,
    uint64_t request_id)
{
    if (!engine || !engine->security_cb)
        return;
    GorkHwnd view = nullptr;
    std::string url;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        EngineView* item = find_view_by_page(engine, page_ref);
        if (item && !item->destroying) {
            view = item->hwnd;
            url = item->url;
        }
    }
    const std::string payload = kind + "\n" + url + "\n" + std::to_string(request_id);
    engine->security_cb(engine->security_user, view, 2, payload.c_str());
}

void decide_navigation_policy(WKPageRef page,
                              WKNavigationActionRef action,
                              WKFramePolicyListenerRef listener,
                              WKTypeRef,
                              const void* info)
{
    auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
    bool blocked = false;
    std::string url;
    if (eng && action) {
        WKURLRequestRef request = WKNavigationActionCopyRequest(action);
        if (request) {
            WKURLRef request_url = WKURLRequestCopyURL(request);
            url = copy_wk_url(request_url);
            if (!url.empty()) {
                GorkHwnd hwnd = nullptr;
                {
                    std::lock_guard<std::mutex> lock(eng->stub_mu);
                    EngineView* item = find_view_by_page(eng, page);
                    if (item)
                        hwnd = item->hwnd;
                }
                const bool shield_on = eng->adblock_runtime.view_enabled(hwnd);
                const std::string rewritten = shield_on
                    ? eng->adblock_runtime.rewrite_url_for_view(hwnd, url.c_str())
                    : url;
                if (shield_on && rewritten != url && navigation_action_is_main_frame(action) && page
                    && listener) {
                    WKFramePolicyListenerIgnore(listener);
                    WKURLRef parsed = WKURLCreateWithUTF8CString(rewritten.c_str());
                    WKPageLoadURL(page, parsed);
                    if (parsed)
                        WKRelease(parsed);
                    if (request_url)
                        WKRelease(request_url);
                    WKRelease(request);
                    return;
                }
                url = rewritten;
                blocked = shield_on && eng->adblock.url_is_blocked(url.c_str());
                if (blocked)
                    eng->adblock_runtime.note_blocked(hwnd, url.c_str());
            }
            if (request_url)
                WKRelease(request_url);
            WKRelease(request);
        }
    }
    if (!listener)
        return;
    std::string current;
    if (eng && page)
        current = copy_page_url(page);
    url = gork::trim_ascii(url);
    current = gork::trim_ascii(current);
    if (gork::blocks_web_to_internal(current, url)) {
        WKFramePolicyListenerIgnore(listener);
        return;
    }
    if (url.rfind("gork-ui://", 0) == 0) {
        WKFramePolicyListenerIgnore(listener);
        if (eng && page)
            emit_url_changed(eng, page, url);
        return;
    }
    if (blocked) {
        WKFramePolicyListenerIgnore(listener);
        return;
    }
    if (eng && navigation_action_is_main_frame(action)) {
        const std::string upgraded = engine_upgrade_http_url(eng, url);
        if (upgraded != url && page) {
            WKFramePolicyListenerIgnore(listener);
            WKURLRef parsed = WKURLCreateWithUTF8CString(upgraded.c_str());
            WKPageLoadURL(page, parsed);
            if (parsed)
                WKRelease(parsed);
            return;
        }
    }

    bool glance = false;
    if (eng && action) {
        WKFrameNavigationType type = WKNavigationActionGetNavigationType(action);
        if (type == kWKFrameNavigationTypeLinkClicked) {
            bool shift = (GetKeyState(VK_SHIFT) & 0x8000) != 0;
            using GetModifiersFn = unsigned (*)(WKNavigationActionRef);
            HMODULE webkit = GetModuleHandleW(L"WebKit.dll");
            if (!webkit)
                webkit = GetModuleHandleW(L"WebKit2.dll");
            if (webkit) {
                auto get_modifiers = reinterpret_cast<GetModifiersFn>(
                    GetProcAddress(webkit, "WKNavigationActionGetModifiers"));
                if (get_modifiers) {
                    constexpr unsigned kShift = 1u << 1;
                    shift = shift || ((get_modifiers(action) & kShift) != 0);
                }
            }
            glance = shift;
        }
    }
    if (glance) {
        WKFramePolicyListenerIgnore(listener);
        GorkHwnd view = nullptr;
        GorkEngineGlanceFn cb = nullptr;
        void* user = nullptr;
        {
            std::lock_guard<std::mutex> lock(eng->stub_mu);
            EngineView* item = find_view_by_page(eng, page);
            if (item)
                view = item->hwnd;
            cb = eng->glance_cb;
            user = eng->glance_user;
        }
        if (cb && !url.empty())
            cb(user, view, url.c_str());
        return;
    }
    WKFramePolicyListenerUse(listener);
}

void decide_navigation_response(WKPageRef,
                                WKNavigationResponseRef response,
                                WKFramePolicyListenerRef listener,
                                WKTypeRef,
                                const void*)
{
    if (!listener)
        return;
    bool download = false;
    if (response) {
        if (!WKNavigationResponseCanShowMIMEType(response))
            download = true;
        if (WKURLResponseRef url_response = WKNavigationResponseCopyResponse(response)) {
            if (WKURLResponseIsAttachment(url_response))
                download = true;
            WKRelease(url_response);
        }
    }
    if (download)
        WKFramePolicyListenerDownload(listener);
    else
        WKFramePolicyListenerUse(listener);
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

void install_page_clients(GorkEngine* engine, WKPageRef page)
{
    WKPageNavigationClientV0 navigation {};
    navigation.base.version = 0;
    navigation.base.clientInfo = engine;
    navigation.decidePolicyForNavigationAction = &decide_navigation_policy;
    navigation.decidePolicyForNavigationResponse = &decide_navigation_response;
    navigation.didStartProvisionalNavigation =
        [](WKPageRef page_ref, WKNavigationRef, WKTypeRef, const void* info) {
            auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
            emit_loading_changed(eng, page_ref, 1, 0.05);
        };
    navigation.didReceiveServerRedirectForProvisionalNavigation =
        [](WKPageRef page_ref, WKNavigationRef, WKTypeRef, const void* info) {
            auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
            sync_navigation_state(eng, page_ref);
        };
    navigation.didCommitNavigation =
        [](WKPageRef page_ref, WKNavigationRef, WKTypeRef, const void* info) {
            auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
            sync_navigation_state(eng, page_ref);
        };
    navigation.didFinishNavigation =
        [](WKPageRef page_ref, WKNavigationRef, WKTypeRef, const void* info) {
            auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
            sync_navigation_state(eng, page_ref);
            emit_loading_changed(eng, page_ref, 0, 1.0);
            inject_login_capture(eng, page_ref);
        };
    navigation.didFailNavigation =
        [](WKPageRef page_ref, WKNavigationRef, WKErrorRef, WKTypeRef, const void* info) {
            auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
            emit_loading_changed(eng, page_ref, 0, 1.0);
        };
    navigation.didFailProvisionalNavigation =
        [](WKPageRef page_ref, WKNavigationRef, WKErrorRef, WKTypeRef, const void* info) {
            auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
            emit_loading_changed(eng, page_ref, 0, 1.0);
            if (!eng)
                return;
            GorkHwnd view = nullptr;
            std::string url;
            {
                std::lock_guard<std::mutex> lock(eng->stub_mu);
                EngineView* item = find_view_by_page(eng, page_ref);
                if (!item || item->destroying)
                    return;
                view = item->hwnd;
                url = item->url;
            }
            if (eng->security_cb && url.rfind("https://", 0) == 0)
                eng->security_cb(eng->security_user, view, 4, url.c_str());
        };
#if defined(GORK_HAS_WK_AUTH)
    navigation.canAuthenticateAgainstProtectionSpace =
        [](WKPageRef, WKProtectionSpaceRef space, const void*) -> bool {
            if (!space)
                return false;
            const auto scheme = WKProtectionSpaceGetAuthenticationScheme(space);
            return scheme == kWKProtectionSpaceAuthenticationSchemeClientCertificateRequested
                || scheme == kWKProtectionSpaceAuthenticationSchemeServerTrustEvaluationRequested;
        };
    navigation.didReceiveAuthenticationChallenge =
        [](WKPageRef page_ref, WKAuthenticationChallengeRef challenge, const void* info) {
            auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
            if (!challenge)
                return;
            WKAuthenticationDecisionListenerRef listener =
                WKAuthenticationChallengeGetDecisionListener(challenge);
            WKProtectionSpaceRef space = WKAuthenticationChallengeGetProtectionSpace(challenge);
            const auto scheme = space ? WKProtectionSpaceGetAuthenticationScheme(space)
                                      : kWKProtectionSpaceAuthenticationSchemeUnknown;
            if (scheme == kWKProtectionSpaceAuthenticationSchemeServerTrustEvaluationRequested) {
                // Never bypass invalid certificates.
                if (listener)
                    WKAuthenticationDecisionListenerCancel(listener);
                if (eng && eng->security_cb) {
                    std::string host;
                    if (space) {
                        WKStringRef host_ref = WKProtectionSpaceCopyHost(space);
                        host = from_wk(host_ref);
                        if (host_ref)
                            WKRelease(host_ref);
                    }
                    GorkHwnd view = nullptr;
                    {
                        std::lock_guard<std::mutex> lock(eng->stub_mu);
                        EngineView* item = find_view_by_page(eng, page_ref);
                        if (item && !item->destroying)
                            view = item->hwnd;
                    }
                    eng->security_cb(eng->security_user, view, 3, host.c_str());
                }
                return;
            }
            if (scheme == kWKProtectionSpaceAuthenticationSchemeClientCertificateRequested) {
                std::string host;
                std::string issuers;
                if (space) {
                    WKStringRef host_ref = WKProtectionSpaceCopyHost(space);
                    host = from_wk(host_ref);
                    if (host_ref)
                        WKRelease(host_ref);
                    WKStringRef realm_ref = WKProtectionSpaceCopyRealm(space);
                    issuers = from_wk(realm_ref);
                    if (realm_ref)
                        WKRelease(realm_ref);
                }
                GorkHwnd view = nullptr;
                uint64_t request_id = 0;
                const bool mtls = eng && engine_client_certificate_mtls_available(eng);
                if (!eng || !eng->security_cb || !mtls) {
                    if (listener)
                        WKAuthenticationDecisionListenerCancel(listener);
                    if (eng && eng->security_cb) {
                        {
                            std::lock_guard<std::mutex> lock(eng->stub_mu);
                            EngineView* item = find_view_by_page(eng, page_ref);
                            if (item && !item->destroying)
                                view = item->hwnd;
                        }
                        const std::string payload = host + "\n0\n" + issuers + "\n0";
                        eng->security_cb(eng->security_user, view, 1, payload.c_str());
                    }
                    return;
                }
                {
                    std::lock_guard<std::mutex> lock(eng->stub_mu);
                    EngineView* item = find_view_by_page(eng, page_ref);
                    if (item && !item->destroying)
                        view = item->hwnd;
                    request_id = eng->next_security_id++;
                    GorkEngine::PendingClientCertRequest pending;
                    pending.view = view;
                    pending.host = host;
                    pending.ca_issuers = issuers;
                    if (listener) {
                        WKRetain(listener);
                        pending.listener = const_cast<void*>(static_cast<const void*>(listener));
                    }
                    eng->pending_client_certs[request_id] = std::move(pending);
                }
                const std::string payload = host + "\n" + std::to_string(request_id) + "\n" + issuers + "\n1";
                eng->security_cb(eng->security_user, view, 1, payload.c_str());
                return;
            }
            // Leave Basic / Digest / NTLM / Negotiate to WebKit's default handling.
        };
#endif
    navigation.didSameDocumentNavigation =
        [](WKPageRef page_ref, WKNavigationRef, WKSameDocumentNavigationType, WKTypeRef, const void* info) {
            auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
            sync_navigation_state(eng, page_ref);
        };
    WKPageSetPageNavigationClient(page, &navigation.base);

    WKPageStateClientV0 state {};
    state.base.version = 0;
    state.base.clientInfo = engine;
    state.didChangeTitle = [](const void* info) {
        auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
        if (!eng)
            return;
        WKPageRef found = nullptr;
        {
            std::lock_guard<std::mutex> lock(eng->stub_mu);
            for (auto& [hwnd, item] : eng->views) {
                (void)hwnd;
                if (item.wk_page && !item.destroying) {
                    found = static_cast<WKPageRef>(item.wk_page);
                    break;
                }
            }
        }
        // Title-change notifications are page-scoped through the state client
        // installed on each page; look up by iterating live pages and matching
        // the engine. Prefer copying the title from every live page that still
        // belongs to this engine so redirects update the tab strip.
        if (!found)
            return;
        std::vector<WKPageRef> pages;
        {
            std::lock_guard<std::mutex> lock(eng->stub_mu);
            for (auto& [hwnd, item] : eng->views) {
                (void)hwnd;
                if (item.wk_page && !item.destroying)
                    pages.push_back(static_cast<WKPageRef>(item.wk_page));
            }
        }
        for (WKPageRef live : pages)
            emit_title_changed(eng, live, copy_page_title(live));
    };
    state.didChangeActiveURL = [](const void* info) {
        auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
        if (!eng)
            return;
        std::vector<WKPageRef> pages;
        {
            std::lock_guard<std::mutex> lock(eng->stub_mu);
            for (auto& [hwnd, item] : eng->views) {
                (void)hwnd;
                if (item.wk_page && !item.destroying)
                    pages.push_back(static_cast<WKPageRef>(item.wk_page));
            }
        }
        for (WKPageRef live : pages)
            emit_url_changed(eng, live, copy_page_url(live));
    };
    WKPageSetPageStateClient(page, &state.base);

#if defined(GORK_HAS_WK_UI_CLIENT)
    WKPageUIClientV6 ui {};
    ui.base.version = 6;
    ui.base.clientInfo = engine;
    ui.decidePolicyForGeolocationPermissionRequest =
        [](WKPageRef page_ref, WKFrameRef, WKSecurityOriginRef, WKGeolocationPermissionRequestRef request, const void* info) {
            auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
            if (!eng) {
                if (request)
                    WKGeolocationPermissionRequestDeny(request);
                return;
            }
            GorkHwnd view = nullptr;
            {
                std::lock_guard<std::mutex> lock(eng->stub_mu);
                EngineView* item = find_view_by_page(eng, page_ref);
                if (item && !item->destroying)
                    view = item->hwnd;
            }
            const uint64_t id = hold_permission_request(eng, view, 0, request);
            if (id == 0) {
                if (request)
                    WKGeolocationPermissionRequestDeny(request);
            } else {
                emit_permission_event(eng, page_ref, "geolocation", id);
            }
        };
    ui.decidePolicyForNotificationPermissionRequest =
        [](WKPageRef page_ref, WKSecurityOriginRef, WKNotificationPermissionRequestRef request, const void* info) {
            auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
            if (!eng) {
                if (request)
                    WKNotificationPermissionRequestDeny(request);
                return;
            }
            GorkHwnd view = nullptr;
            {
                std::lock_guard<std::mutex> lock(eng->stub_mu);
                EngineView* item = find_view_by_page(eng, page_ref);
                if (item && !item->destroying)
                    view = item->hwnd;
            }
            const uint64_t id = hold_permission_request(eng, view, 1, request);
            if (id == 0) {
                if (request)
                    WKNotificationPermissionRequestDeny(request);
            } else {
                emit_permission_event(eng, page_ref, "notification", id);
            }
        };
    ui.decidePolicyForUserMediaPermissionRequest =
        [](WKPageRef page_ref, WKFrameRef, WKSecurityOriginRef, WKSecurityOriginRef, WKUserMediaPermissionRequestRef request, const void* info) {
            auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
            if (!eng) {
                if (request)
                    WKUserMediaPermissionRequestDeny(request, kWKPermissionDenied);
                return;
            }
            GorkHwnd view = nullptr;
            {
                std::lock_guard<std::mutex> lock(eng->stub_mu);
                EngineView* item = find_view_by_page(eng, page_ref);
                if (item && !item->destroying)
                    view = item->hwnd;
            }
            const uint64_t id = hold_permission_request(eng, view, 2, request);
            if (id == 0) {
                if (request)
                    WKUserMediaPermissionRequestDeny(request, kWKPermissionDenied);
            } else {
                emit_permission_event(eng, page_ref, user_media_kind_label(request), id);
            }
        };
    ui.createNewPage = [](WKPageRef page_ref, WKPageConfigurationRef, WKNavigationActionRef action, WKWindowFeaturesRef, const void* info) -> WKPageRef {
        auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
        bool gesture = false;
        std::string url;
        if (action) {
            gesture = WKNavigationActionHasUnconsumedUserGesture(action);
            if (WKURLRequestRef request = WKNavigationActionCopyRequest(action)) {
                if (WKURLRef request_url = WKURLRequestCopyURL(request)) {
                    url = copy_wk_url(request_url);
                    WKRelease(request_url);
                }
                WKRelease(request);
            }
        }
        std::string current;
        if (page_ref)
            current = copy_page_url(page_ref);
        if (gork::blocks_web_to_internal(current, url))
            return nullptr;
        const bool allow = eng && gork::popup_allowed(eng->block_popups != 0, gesture);
        if (allow && eng && eng->security_cb && !url.empty()) {
            GorkHwnd view = nullptr;
            {
                std::lock_guard<std::mutex> lock(eng->stub_mu);
                EngineView* item = find_view_by_page(eng, page_ref);
                if (item && !item->destroying)
                    view = item->hwnd;
            }
            eng->security_cb(eng->security_user, view, 5, url.c_str());
        }
        return nullptr;
    };
    WKPageSetPageUIClient(page, &ui.base);
#endif
}

void clear_page_clients(WKPageRef page)
{
    if (!page)
        return;
    // WKPageSetPageNavigationClient always constructs a client from the pointer,
    // so pass an empty struct instead of nullptr.
    WKPageNavigationClientV0 navigation {};
    navigation.base.version = 0;
    WKPageSetPageNavigationClient(page, &navigation.base);
    WKPageSetPageStateClient(page, nullptr);
    WKPageSetPageFindClient(page, nullptr);
#if defined(GORK_HAS_WK_UI_CLIENT)
    WKPageSetPageUIClient(page, nullptr);
#endif
}

WKContextRef shared_context(GorkEngine* engine)
{
    return engine ? static_cast<WKContextRef>(engine->webkit.context) : nullptr;
}

WKWebsiteDataStoreRef shared_store(GorkEngine* engine)
{
    return engine ? static_cast<WKWebsiteDataStoreRef>(engine->webkit.data_store) : nullptr;
}

WKPreferencesRef shared_preferences(GorkEngine* engine)
{
    return engine ? static_cast<WKPreferencesRef>(engine->webkit.preferences) : nullptr;
}

void apply_memory_policy(WKContextRef context, WKPreferencesRef prefs, const gork::WebKitMemoryConfig& memory)
{
    if (context) {
        if (memory.use_document_viewer_cache_model)
            WKContextSetCacheModel(context, kWKCacheModelDocumentViewer);
        // Keep the default multi-process helper model. qa-smoke S4 requires
        // WebKitWebProcess / WebKitNetworkProcess, so single-process mode stays off.
        WKContextSetPrewarmsProcessesAutomatically(context, memory.prewarm_processes);
    }
    if (prefs)
        WKPreferencesSetPageCacheEnabled(prefs, memory.page_cache_enabled);
}

bool ensure_shared_webkit(GorkEngine* engine)
{
    if (!engine)
        return false;
    if (engine->webkit.context && engine->webkit.data_store && engine->webkit.preferences)
        return true;

    const auto memory = gork::WebKitMemoryConfig::defaults();

    WKWebsiteDataStoreConfigurationRef store_conf = WKWebsiteDataStoreConfigurationCreate();
    WKWebsiteDataStoreRef store = WKWebsiteDataStoreCreateWithConfiguration(store_conf);
    if (store_conf)
        WKRelease(store_conf);

    WKContextConfigurationRef context_conf = WKContextConfigurationCreate();
    WKContextConfigurationSetPrewarmsProcessesAutomatically(context_conf, memory.prewarm_processes);
    WKContextConfigurationSetUsesWebProcessCache(context_conf, false);
    WKContextRef context = WKContextCreateWithConfiguration(context_conf);
    if (context_conf)
        WKRelease(context_conf);

    WKPreferencesRef prefs = WKPreferencesCreate();
    apply_memory_policy(context, prefs, memory);

    engine->webkit.context = const_cast<void*>(static_cast<const void*>(context));
    engine->webkit.data_store = const_cast<void*>(static_cast<const void*>(store));
    engine->webkit.preferences = const_cast<void*>(static_cast<const void*>(prefs));
    apply_store_privacy(engine, store);
    if (!engine->webkit.cache_gate)
        engine->webkit.cache_gate = std::make_shared<MemoryCacheGate>();
    install_download_client(engine);
    return context && store && prefs;
}

constexpr uint32_t kMemoryCacheDrainTimeoutMs = 500;

struct MemoryCacheRemovalCookie {
    std::shared_ptr<MemoryCacheGate> gate;
};

void pump_pending_messages(bool& saw_quit, WPARAM& quit_wparam)
{
    MSG msg;
    while (PeekMessageW(&msg, nullptr, 0, 0, PM_REMOVE)) {
        if (msg.message == WM_QUIT) {
            saw_quit = true;
            quit_wparam = msg.wParam;
            break;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}

void drain_memory_cache_removals(GorkEngine* engine)
{
    if (!engine || !engine->webkit.cache_gate)
        return;
    bool saw_quit = false;
    WPARAM quit_wparam = 0;
    const auto deadline =
        std::chrono::steady_clock::now() + std::chrono::milliseconds(kMemoryCacheDrainTimeoutMs);
    while (engine->webkit.cache_gate->pending.load(std::memory_order_acquire) > 0
           && std::chrono::steady_clock::now() < deadline) {
        pump_pending_messages(saw_quit, quit_wparam);
        if (engine->webkit.cache_gate->pending.load(std::memory_order_acquire) <= 0)
            break;
        Sleep(1);
    }
    if (saw_quit)
        PostQuitMessage(static_cast<int>(quit_wparam));
}

void mark_webkit_destroying(GorkEngine* engine)
{
    if (!engine)
        return;
    if (!engine->webkit.cache_gate)
        engine->webkit.cache_gate = std::make_shared<MemoryCacheGate>();
    engine->webkit.cache_gate->destroying.store(true, std::memory_order_release);
}

void release_shared_webkit(GorkEngine* engine)
{
    if (!engine)
        return;
    mark_webkit_destroying(engine);
    drain_memory_cache_removals(engine);
    if (engine->webkit.preferences) {
        WKRelease(static_cast<WKPreferencesRef>(engine->webkit.preferences));
        engine->webkit.preferences = nullptr;
    }
    // Views are already destroyed. Drop per-container and ephemeral stores
    // before the default store and context so WebKit does not tear down a
    // live data store out from under a closing page.
    if (engine->webkit.private_store) {
        WKRelease(static_cast<WKWebsiteDataStoreRef>(engine->webkit.private_store));
        engine->webkit.private_store = nullptr;
    }
    for (auto& [id, store] : engine->webkit.container_stores) {
        (void)id;
        if (store)
            WKRelease(static_cast<WKWebsiteDataStoreRef>(store));
    }
    engine->webkit.container_stores.clear();
    // Custom-configured stores talk to NetworkProcess during release. Pump
    // that IPC before dropping the default store and context.
    {
        bool saw_quit = false;
        WPARAM quit_wparam = 0;
        pump_pending_messages(saw_quit, quit_wparam);
        if (saw_quit)
            PostQuitMessage(static_cast<int>(quit_wparam));
    }
    if (engine->webkit.data_store) {
        WKRelease(static_cast<WKWebsiteDataStoreRef>(engine->webkit.data_store));
        engine->webkit.data_store = nullptr;
    }
    if (engine->webkit.context) {
        WKRelease(static_cast<WKContextRef>(engine->webkit.context));
        engine->webkit.context = nullptr;
    }
    bool saw_quit = false;
    WPARAM quit_wparam = 0;
    pump_pending_messages(saw_quit, quit_wparam);
    if (saw_quit)
        PostQuitMessage(static_cast<int>(quit_wparam));
}

bool any_view_loading(GorkEngine* engine)
{
    if (!engine)
        return false;
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    for (auto& [hwnd, item] : engine->views) {
        (void)hwnd;
        if (item.loading && !item.sleeping && !item.destroying)
            return true;
    }
    return false;
}

bool any_view_awake(GorkEngine* engine)
{
    if (!engine)
        return false;
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    for (auto& [hwnd, item] : engine->views) {
        (void)hwnd;
        if (!item.sleeping && !item.destroying)
            return true;
    }
    return false;
}

void on_memory_caches_removed(void* context)
{
    std::unique_ptr<MemoryCacheRemovalCookie> cookie(
        static_cast<MemoryCacheRemovalCookie*>(context));
    if (!cookie || !cookie->gate)
        return;
    cookie->gate->pending.fetch_sub(1, std::memory_order_acq_rel);
}

void start_memory_cache_removal(GorkEngine* engine, WKWebsiteDataStoreRef store)
{
    if (!engine || !store)
        return;
    if (!engine->webkit.cache_gate)
        engine->webkit.cache_gate = std::make_shared<MemoryCacheGate>();
    auto gate = engine->webkit.cache_gate;
    if (gate->destroying.load(std::memory_order_acquire))
        return;
    int expected = 0;
    if (!gate->pending.compare_exchange_strong(
            expected, 1, std::memory_order_acq_rel, std::memory_order_acquire))
        return;
    if (gate->destroying.load(std::memory_order_acquire)) {
        gate->pending.store(0, std::memory_order_release);
        return;
    }

    // Pinned WKWebsiteDataStoreRef.h requires a callback; WebKit always invokes
    // it. The cookie holds a shared gate so completion never touches a dangling
    // GorkEngine*, and teardown drains this IPC before the plugin DLL unloads.
    auto* cookie = new MemoryCacheRemovalCookie{gate};
    WKWebsiteDataStoreRemoveMemoryCaches(store, cookie, &on_memory_caches_removed);
}

void trim_webkit_memory(GorkEngine* engine, bool clear_resource_caches)
{
    if (!engine)
        return;
    if (engine->webkit.cache_gate
        && engine->webkit.cache_gate->destroying.load(std::memory_order_acquire))
        return;
    const auto memory = gork::WebKitMemoryConfig::defaults();
    if (!memory.idle_trim_enabled)
        return;
    if (any_view_loading(engine))
        return;

    WKContextRef context = shared_context(engine);
    if (!context)
        return;

    WKContextGarbageCollectJavaScriptObjects(context);

    std::vector<WKPageRef> pages;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        for (auto& [hwnd, item] : engine->views) {
            (void)hwnd;
            if (item.wk_page && !item.destroying)
                pages.push_back(static_cast<WKPageRef>(item.wk_page));
        }
    }
    for (WKPageRef page : pages)
        WKPageClearBackForwardCache(page);

    if (!clear_resource_caches)
        return;

    start_memory_cache_removal(engine, shared_store(engine));
}

}  // namespace

void drop_pending_client_cert(GorkEngine::PendingClientCertRequest& pending)
{
#if defined(GORK_HAS_WK_AUTH)
    if (!pending.listener)
        return;
    auto listener = static_cast<WKAuthenticationDecisionListenerRef>(pending.listener);
    WKAuthenticationDecisionListenerCancel(listener);
    WKRelease(listener);
    pending.listener = nullptr;
#else
    (void)pending;
#endif
}

void drop_view_client_cert_requests(GorkEngine* engine, GorkHwnd view)
{
    if (!engine)
        return;
    std::vector<GorkEngine::PendingClientCertRequest> dropped;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        for (auto it = engine->pending_client_certs.begin(); it != engine->pending_client_certs.end();) {
            if (view && it->second.view != view) {
                ++it;
                continue;
            }
            dropped.push_back(it->second);
            it = engine->pending_client_certs.erase(it);
        }
    }
    for (auto& pending : dropped)
        drop_pending_client_cert(pending);
}

void drop_view_permission_requests(GorkEngine* engine, GorkHwnd view)
{
    if (!engine)
        return;
    std::vector<uint64_t> ids;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        for (auto& [id, pending] : engine->pending_permissions) {
            if (pending.view == view)
                ids.push_back(id);
        }
    }
    for (uint64_t id : ids) {
        GorkEngine::PendingPermissionRequest pending;
        {
            std::lock_guard<std::mutex> lock(engine->stub_mu);
            auto it = engine->pending_permissions.find(id);
            if (it == engine->pending_permissions.end())
                continue;
            pending = it->second;
            engine->pending_permissions.erase(it);
        }
        if (!pending.request)
            continue;
        if (pending.kind == 0)
            WKGeolocationPermissionRequestDeny(
                static_cast<WKGeolocationPermissionRequestRef>(pending.request));
        else if (pending.kind == 1)
            WKNotificationPermissionRequestDeny(
                static_cast<WKNotificationPermissionRequestRef>(pending.request));
        else
            WKUserMediaPermissionRequestDeny(
                static_cast<WKUserMediaPermissionRequestRef>(pending.request),
                kWKPermissionDenied);
        WKRelease(static_cast<WKTypeRef>(pending.request));
    }
}
#endif

#if defined(_WIN32)
std::string sanitize_container_id_cpp(const char* raw)
{
    if (!raw || !raw[0])
        return "personal";
    std::string id(raw);
    if (id.size() > 32)
        return "personal";
    for (char& ch : id) {
        if (ch >= 'A' && ch <= 'Z')
            ch = static_cast<char>(ch - 'A' + 'a');
    }
    if (id.find("..") != std::string::npos || id.find('/') != std::string::npos
        || id.find('\\') != std::string::npos || id.find(':') != std::string::npos)
        return "personal";
    for (char ch : id) {
        const bool ok = (ch >= 'a' && ch <= 'z') || (ch >= '0' && ch <= '9') || ch == '_' || ch == '-';
        if (!ok)
            return "personal";
    }
    if (id == "private")
        return "personal";
    return id;
}

WKWebsiteDataStoreRef container_store(GorkEngine* engine, const std::string& container_id)
{
    if (!engine)
        return nullptr;
    auto it = engine->webkit.container_stores.find(container_id);
    if (it != engine->webkit.container_stores.end() && it->second)
        return static_cast<WKWebsiteDataStoreRef>(it->second);

    namespace fs = std::filesystem;
    const fs::path root = fs::path(engine->user_data_dir) / "containers" / container_id;
    std::error_code ec;
    fs::create_directories(root / "network-cache", ec);
    fs::create_directories(root / "local-storage", ec);
    fs::create_directories(root / "indexeddb", ec);
    fs::create_directories(root / "cache-storage", ec);
    fs::create_directories(root / "general", ec);

    WKWebsiteDataStoreConfigurationRef conf = WKWebsiteDataStoreConfigurationCreate();
    auto set_dir = [&](void (*setter)(WKWebsiteDataStoreConfigurationRef, WKStringRef), const fs::path& path) {
        WKStringRef value = WKStringCreateWithUTF8CString(path.string().c_str());
        setter(conf, value);
        if (value)
            WKRelease(value);
    };
    set_dir(WKWebsiteDataStoreConfigurationSetNetworkCacheDirectory, root / "network-cache");
    set_dir(WKWebsiteDataStoreConfigurationSetLocalStorageDirectory, root / "local-storage");
    set_dir(WKWebsiteDataStoreConfigurationSetIndexedDBDatabaseDirectory, root / "indexeddb");
    set_dir(WKWebsiteDataStoreConfigurationSetCacheStorageDirectory, root / "cache-storage");
    set_dir(WKWebsiteDataStoreConfigurationSetGeneralStorageDirectory, root / "general");
    WKStringRef cookie = WKStringCreateWithUTF8CString((root / "cookies.db").string().c_str());
    WKWebsiteDataStoreConfigurationSetCookieStorageFile(conf, cookie);
    if (cookie)
        WKRelease(cookie);

    WKWebsiteDataStoreRef store = WKWebsiteDataStoreCreateWithConfiguration(conf);
    if (conf)
        WKRelease(conf);
    apply_store_privacy(engine, store);
    engine->webkit.container_stores[container_id] = const_cast<void*>(static_cast<const void*>(store));
    return store;
}

void apply_store_privacy(GorkEngine* engine, WKWebsiteDataStoreRef store)
{
    if (!store)
        return;
    WKWebsiteDataStoreSetResourceLoadStatisticsEnabled(store, true);
#if defined(GORK_HAS_WK_COOKIE_STORE)
    const bool block = !engine || engine->block_third_party_cookies != 0;
    if (WKHTTPCookieStoreRef cookies = WKWebsiteDataStoreGetHTTPCookieStore(store)) {
        WKHTTPCookieStoreSetHTTPCookieAcceptPolicy(
            cookies,
            block ? kWKHTTPCookieAcceptPolicyOnlyFromMainDocumentDomain
                  : kWKHTTPCookieAcceptPolicyAlways,
            nullptr,
            [](void*) {});
    }
#else
    (void)engine;
#endif
}

WKWebsiteDataStoreRef store_for_profile(GorkEngine* engine, const char* container_id, int private_mode)
{
    if (!engine)
        return nullptr;
    if (private_mode || engine->private_mode) {
        if (!engine->webkit.private_store) {
            WKWebsiteDataStoreRef store = WKWebsiteDataStoreCreateNonPersistentDataStore();
            apply_store_privacy(engine, store);
            engine->webkit.private_store = const_cast<void*>(static_cast<const void*>(store));
        }
        return static_cast<WKWebsiteDataStoreRef>(engine->webkit.private_store);
    }
    const std::string id = sanitize_container_id_cpp(container_id);
    // The default personal profile is the persistent store created in
    // ensure_shared_webkit. Allocating a second WKWebsiteDataStore for it
    // leaves qa-smoke's default tab on a custom-configured store whose
    // NetworkProcess shutdown has crashed WM_CLOSE with 0xC0000005.
    if (id == "personal")
        return shared_store(engine);
    if (WKWebsiteDataStoreRef store = container_store(engine, id))
        return store;
    return shared_store(engine);
}

void inject_login_capture(GorkEngine* engine, WKPageRef page)
{
    if (!engine || !page || !engine->login_capture_enabled || engine->private_mode)
        return;
    if (engine->webkit.cache_gate
        && engine->webkit.cache_gate->destroying.load(std::memory_order_acquire))
        return;
    EngineView* item = nullptr;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        item = find_view_by_page(engine, page);
        if (!item || item->private_mode || item->destroying)
            return;
    }
    const char* script =
        "(function(){if(window.__gorkLoginHook)return;window.__gorkLoginHook=true;"
        "document.addEventListener('submit',function(ev){try{var f=ev.target;if(!f||!f.querySelector)return;"
        "var pw=f.querySelector('input[type=password]');if(!pw||!pw.value)return;"
        "var u=f.querySelector('input[type=email],input[autocomplete=username],input[name*=user i],input[type=text]');"
        "var username=u&&u.value?u.value:'';if(!username)return;"
        "var payload=JSON.stringify({origin:location.origin,username:username,password:pw.value});"
        "if(window.webkit&&window.webkit.messageHandlers&&window.webkit.messageHandlers.gorkLogin)"
        "window.webkit.messageHandlers.gorkLogin.postMessage(payload);}catch(e){}},true);})();";
    HMODULE webkit = GetModuleHandleW(L"WebKit.dll");
    if (!webkit)
        webkit = GetModuleHandleW(L"WebKit2.dll");
    if (!webkit)
        return;
    using EvalJsFn = void (*)(WKPageRef, WKStringRef, void*, void (*)(WKTypeRef, WKErrorRef, void*));
    auto eval_js = reinterpret_cast<EvalJsFn>(GetProcAddress(webkit, "WKPageEvaluateJavaScriptInMainFrame"));
    if (!eval_js)
        return;
    WKStringRef wk_script = WKStringCreateWithUTF8CString(script);
    auto* cookie = new int(1);
    eval_js(page, wk_script, cookie, [](WKTypeRef, WKErrorRef, void* context) {
        delete static_cast<int*>(context);
    });
    if (wk_script)
        WKRelease(wk_script);
}

#if defined(GORK_HAS_WK_SCRIPT_MESSAGE)
std::string native_login_origin(WKScriptMessageRef message)
{
    HMODULE webkit = GetModuleHandleW(L"WebKit.dll");
    if (!webkit)
        webkit = GetModuleHandleW(L"WebKit2.dll");
    if (!webkit || !message)
        return {};
    using GetFrameFn = WKFrameInfoRef (*)(WKScriptMessageRef);
    using IsMainFn = bool (*)(WKFrameInfoRef);
    using CopyOriginFn = void* (*)(WKFrameInfoRef);
    using CopyStringFn = WKStringRef (*)(void*);
    using GetPortFn = unsigned short (*)(void*);
    auto get_frame = reinterpret_cast<GetFrameFn>(GetProcAddress(webkit, "WKScriptMessageGetFrameInfo"));
    auto is_main = reinterpret_cast<IsMainFn>(GetProcAddress(webkit, "WKFrameInfoGetIsMainFrame"));
    auto copy_origin =
        reinterpret_cast<CopyOriginFn>(GetProcAddress(webkit, "WKFrameInfoCopySecurityOrigin"));
    auto copy_protocol =
        reinterpret_cast<CopyStringFn>(GetProcAddress(webkit, "WKSecurityOriginCopyProtocol"));
    auto copy_host = reinterpret_cast<CopyStringFn>(GetProcAddress(webkit, "WKSecurityOriginCopyHost"));
    auto get_port = reinterpret_cast<GetPortFn>(GetProcAddress(webkit, "WKSecurityOriginGetPort"));
    if (!get_frame || !is_main || !copy_origin || !copy_protocol || !copy_host)
        return {};
    WKFrameInfoRef frame = get_frame(message);
    if (!frame || !is_main(frame))
        return {};
    void* origin_ref = copy_origin(frame);
    if (!origin_ref)
        return {};
    WKStringRef protocol = copy_protocol(origin_ref);
    WKStringRef host = copy_host(origin_ref);
    std::string scheme = from_wk(protocol);
    std::string hostname = from_wk(host);
    unsigned short port = get_port ? get_port(origin_ref) : 0;
    if (protocol)
        WKRelease(protocol);
    if (host)
        WKRelease(host);
    WKRelease(static_cast<WKTypeRef>(origin_ref));
    for (char& ch : scheme) {
        if (ch >= 'A' && ch <= 'Z')
            ch = static_cast<char>(ch - 'A' + 'a');
    }
    if (scheme != "https" || hostname.empty())
        return {};
    std::string origin = "https://" + hostname;
    if (port != 0 && port != 443)
        origin += ":" + std::to_string(port);
    return origin;
}

void on_script_message(WKScriptMessageRef message, WKCompletionListenerRef, const void* context)
{
    auto* engine = static_cast<GorkEngine*>(const_cast<void*>(context));
    if (!engine || !engine->script_message_cb || !message)
        return;
    WKTypeRef body = WKScriptMessageGetBody(message);
    std::string text;
    if (body && WKGetTypeID(body) == WKStringGetTypeID()) {
        WKStringRef value = static_cast<WKStringRef>(const_cast<void*>(body));
        const size_t max = WKStringGetMaximumUTF8CStringSize(value);
        if (max > 0) {
            text.assign(max, '\0');
            const size_t n = WKStringGetUTF8CString(value, text.data(), max);
            if (n > 0)
                text.resize(n - 1);
            else
                text.clear();
        }
    }
    std::string origin = native_login_origin(message);
    if (origin.empty())
        return;
    GorkHwnd sender = nullptr;
    HMODULE webkit = GetModuleHandleW(L"WebKit.dll");
    if (!webkit)
        webkit = GetModuleHandleW(L"WebKit2.dll");
    if (webkit) {
        using GetFrameFn = WKFrameInfoRef (*)(WKScriptMessageRef);
        using GetPageFn = WKPageRef (*)(WKFrameInfoRef);
        auto get_frame = reinterpret_cast<GetFrameFn>(GetProcAddress(webkit, "WKScriptMessageGetFrameInfo"));
        auto get_page = reinterpret_cast<GetPageFn>(GetProcAddress(webkit, "WKFrameInfoGetPage"));
        if (get_frame && get_page) {
            if (WKFrameInfoRef frame = get_frame(message)) {
                if (WKPageRef page = get_page(frame)) {
                    std::lock_guard<std::mutex> lock(engine->stub_mu);
                    if (EngineView* item = find_view_by_page(engine, page))
                        sender = item->hwnd;
                }
            }
        }
    }
    // The existing callback ABI stays intact: `view` is the sender and `name`
    // carries the C++ origin. Page-world JSON origin is not trusted by itself.
    engine->script_message_cb(
        engine->script_message_user, sender, origin.c_str(), text.c_str());
}
#endif
#endif

std::string engine_upgrade_http_url(GorkEngine* engine, const std::string& url)
{
    const std::string host = gork::http_url_host(url);
    if (engine && !host.empty() && engine->http_bypass_hosts.count(host))
        return gork::trim_ascii(url);
    return gork::upgrade_http_url(url, !engine || engine->https_first != 0, false);
}

GorkHwnd engine_create_native_view(
    GorkEngine* engine,
    GorkHwnd parent,
    const char* url,
    const GorkViewCallbacks* callbacks)
{
    return engine_create_native_view_ex(
        engine, parent, url, callbacks, "personal", engine ? engine->private_mode : 0);
}

GorkHwnd engine_create_native_view_ex(
    GorkEngine* engine,
    GorkHwnd parent,
    const char* url,
    const GorkViewCallbacks* callbacks,
    const char* container_id,
    int private_mode)
{
    EngineView view;
    view.parent = parent;
    view.container_id = container_id && container_id[0] ? container_id : "personal";
    view.private_mode = private_mode != 0 || (engine && engine->private_mode);
    std::string requested_owned = url ? url : "about:blank";
    requested_owned = engine_upgrade_http_url(engine, requested_owned);
    if (engine && engine->adblock_runtime.shield_mode() != 0)
        requested_owned = engine->adblock_runtime.rewrite_url(requested_owned.c_str());
    const char* requested = requested_owned.c_str();
    if (engine && engine->adblock_runtime.shield_mode() != 0
        && engine->adblock.url_is_blocked(requested))
        requested = "about:blank";
    view.url = requested;
    view.title = view.url;
    view.history.push_back(view.url);
    view.history_index = 0;
    if (callbacks)
        view.callbacks = *callbacks;

#if defined(_WIN32)
    WKPageRef page = nullptr;
    if (!ensure_shared_webkit(engine))
        return nullptr;

    WKPageConfigurationRef page_conf = WKPageConfigurationCreate();
    WKPageConfigurationSetContext(page_conf, shared_context(engine));
    WKPageConfigurationSetWebsiteDataStore(
        page_conf, store_for_profile(engine, container_id, view.private_mode ? 1 : 0));
    WKPageConfigurationSetPreferences(page_conf, shared_preferences(engine));
#if defined(GORK_HAS_WK_USER_CONTENT)
    // WKPageConfigurationGetUserContentController is a borrowed Get. Retain it
    // for this view and attach the login handler to the configuration's own
    // controller. Replacing that controller with WKUserContentControllerCreate
    // made WM_CLOSE tear down a custom controller the page did not start with.
    WKUserContentControllerRef ucc = WKPageConfigurationGetUserContentController(page_conf);
    if (ucc) {
        WKRetain(ucc);
#if defined(GORK_HAS_WK_SCRIPT_MESSAGE)
        WKStringRef handler_name = WKStringCreateWithUTF8CString("gorkLogin");
        WKUserContentControllerAddScriptMessageHandler(ucc, handler_name, &on_script_message, engine);
        if (handler_name)
            WKRelease(handler_name);
#endif
        view.wk_ucc = const_cast<void*>(static_cast<const void*>(ucc));
    }
#endif

    // Isolate every WKView in its own GorkPaneHost. Two WKView HWNDs that share
    // the browser's main HWND collide in DirectComposition / ANGLE EGL on
    // PORT=Win, which leaves the left Split View pane blank even after load.
    HWND host = gork_create_pane_host(parent);
    RECT rect { 0, 0, 640, 480 };
    if (host) {
        RECT host_client {};
        if (GetClientRect(host, &host_client) && host_client.right > 0 && host_client.bottom > 0)
            rect = host_client;
    } else if (parent) {
        RECT parent_client {};
        if (GetClientRect(parent, &parent_client) && parent_client.right > 0 && parent_client.bottom > 0)
            rect = parent_client;
    }
    WKViewRef wk_view = WKViewCreate(rect, page_conf, host ? host : parent);
    if (!wk_view) {
        WKRelease(page_conf);
        if (view.wk_ucc)
            WKRelease(static_cast<WKUserContentControllerRef>(view.wk_ucc));
        return nullptr;
    }
    page = WKViewGetPage(wk_view);
    view.wk_view = const_cast<void*>(static_cast<const void*>(wk_view));
    view.wk_page = const_cast<void*>(static_cast<const void*>(page));
    view.web_hwnd = WKViewGetWindow(wk_view);
    view.hwnd = host ? host : view.web_hwnd;
    view.loading = true;
    install_page_clients(engine, page);
    WKRelease(page_conf);
    // MiniBrowser marks every WKView in-window immediately. The default
    // m_isInWindow flag is false, and a later resize discards the backing
    // store; without this the sibling split pane stays an unpainted gray HWND.
    WKViewSetIsInWindow(wk_view, true);
    if (view.web_hwnd) {
        gork_apply_clip_styles(view.web_hwnd);
        LONG_PTR clip = GetWindowLongPtrW(view.web_hwnd, GWL_STYLE);
        SetWindowLongPtrW(
            view.web_hwnd,
            GWL_STYLE,
            clip | WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS);
        if (host)
            gork_fill_host(host, view.web_hwnd);
        ShowWindow(view.web_hwnd, SW_SHOW);
        InvalidateRect(view.web_hwnd, nullptr, TRUE);
        UpdateWindow(view.web_hwnd);
    }
    if (view.hwnd) {
        ShowWindow(view.hwnd, SW_SHOW);
        InvalidateRect(view.hwnd, nullptr, TRUE);
        UpdateWindow(view.hwnd);
    }
#else
    static uintptr_t next = 1;
    view.hwnd = reinterpret_cast<GorkHwnd>(next++);
#endif

    GorkHwnd hwnd = view.hwnd;
    std::string loaded = view.url;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        engine->views[hwnd] = std::move(view);
    }
    engine_apply_adblock_to_view(engine, hwnd);
#if defined(_WIN32)
    if (page) {
        WKURLRef parsed = WKURLCreateWithUTF8CString(loaded.c_str());
        WKPageLoadURL(page, parsed);
        if (parsed)
            WKRelease(parsed);
    }
#endif
    return hwnd;
}

void engine_destroy_native_view(GorkEngine* engine, GorkHwnd view)
{
    void* page = nullptr;
    void* wk_view = nullptr;
    void* wk_ucc = nullptr;
    GorkHwnd hwnd = nullptr;
    GorkHwnd web_hwnd = nullptr;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end())
            return;
        it->second.destroying = true;
        it->second.callbacks = {};
#if defined(_WIN32)
        page = it->second.wk_page;
        wk_view = it->second.wk_view;
        wk_ucc = it->second.wk_ucc;
        hwnd = it->second.hwnd;
        web_hwnd = it->second.web_hwnd;
        it->second.wk_page = nullptr;
        it->second.wk_view = nullptr;
        it->second.wk_ucc = nullptr;
#endif
        engine->views.erase(it);
    }
    engine->adblock_runtime.clear_view(view);
    drop_view_permission_requests(engine, view);
    drop_view_client_cert_requests(engine, view);
#if defined(_WIN32)
#if defined(GORK_HAS_WK_USER_CONTENT)
    if (wk_ucc)
        WKUserContentControllerRemoveAllUserMessageHandlers(
            static_cast<WKUserContentControllerRef>(wk_ucc));
#endif
    if (page) {
        auto* page_ref = static_cast<WKPageRef>(page);
        clear_page_clients(page_ref);
        WKPageClose(page_ref);
    }
    // WebView owns the child HWND. Destroy it only while it is still alive,
    // then release the WKView so WebKit can finish teardown.
    if (web_hwnd && IsWindow(web_hwnd))
        DestroyWindow(web_hwnd);
    if (hwnd && hwnd != web_hwnd && IsWindow(hwnd))
        DestroyWindow(hwnd);
    if (wk_view)
        WKRelease(static_cast<WKViewRef>(wk_view));
    // Drop our retain only after the page and WKView are gone. This is the
    // retain taken from the configuration's borrowed controller, not a
    // separately created controller.
    if (wk_ucc)
        WKRelease(static_cast<WKUserContentControllerRef>(wk_ucc));
#else
    (void)page;
    (void)wk_view;
    (void)hwnd;
#endif
}

void engine_resize_native_view(GorkEngine* engine, GorkHwnd view, GorkViewRect rect)
{
    GorkHwnd hwnd = nullptr;
    GorkHwnd web_hwnd = nullptr;
    void* wk_view = nullptr;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.sleeping)
            return;
        hwnd = it->second.hwnd;
        web_hwnd = it->second.web_hwnd;
#if defined(_WIN32)
        wk_view = it->second.wk_view;
#endif
    }
#if defined(_WIN32)
    if (hwnd) {
        // Clear a stale rounded region before the split-pane resize. Leaving the
        // previous full-width region in place produces an unpainted #D3D3D3 HWND.
        if (wk_view) {
            // Keep the view in-window across Split View resizes. Toggling
            // WKViewSetIsInWindow(false) drops the compositor surface; the
            // previously visible left pane then never presents again.
            WKViewSetIsInWindow(static_cast<WKViewRef>(wk_view), true);
        }
        gork_resize_pane_host(hwnd, web_hwnd ? web_hwnd : hwnd, rect);
        SetWindowPos(
            hwnd,
            nullptr,
            rect.x,
            rect.y,
            rect.width,
            rect.height,
            SWP_NOZORDER | SWP_SHOWWINDOW | SWP_FRAMECHANGED);
        // Keep the sibling split pane presenting after a full-width -> half-width resize.
        SetWindowRgn(hwnd, nullptr, TRUE);
    }
#else
    (void)rect;
    (void)hwnd;
    (void)wk_view;
#endif
}

int engine_load_native_url(GorkEngine* engine, GorkHwnd view, const char* url)
{
    std::string requested_owned = url ? url : "about:blank";
    requested_owned = engine_upgrade_http_url(engine, requested_owned);
    if (engine->adblock_runtime.view_enabled(view))
        requested_owned = engine->adblock_runtime.rewrite_url_for_view(view, requested_owned.c_str());
    const char* requested = requested_owned.c_str();
    if (engine->adblock_runtime.view_enabled(view) && engine->adblock.url_is_blocked(requested)) {
        engine->adblock_runtime.note_blocked(view, requested);
        return 0;
    }
    engine->adblock_runtime.reset_view_stats(view);

    GorkViewCallbacks callbacks {};
    std::string loaded;
#if defined(_WIN32)
    WKPageRef page = nullptr;
#endif
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
            return 0;
        it->second.url = requested;
        it->second.loading = true;
        ++it->second.load_generation;
        loaded = it->second.url;
        callbacks = it->second.callbacks;
#if defined(_WIN32)
        page = static_cast<WKPageRef>(it->second.wk_page);
#endif
    }
    if (callbacks.on_loading_changed)
        callbacks.on_loading_changed(callbacks.user, 1, 0.05);
#if defined(_WIN32)
    if (page) {
        WKURLRef parsed = WKURLCreateWithUTF8CString(loaded.c_str());
        WKPageLoadURL(page, parsed);
        if (parsed)
            WKRelease(parsed);
    } else {
        if (callbacks.on_loading_changed)
            callbacks.on_loading_changed(callbacks.user, 0, 1.0);
    }
#else
    if (callbacks.on_loading_changed)
        callbacks.on_loading_changed(callbacks.user, 0, 1.0);
#endif
    if (callbacks.on_url_changed && !loaded.empty())
        callbacks.on_url_changed(callbacks.user, loaded.c_str());
    return 1;
}

void engine_reload_native_view(GorkEngine* engine, GorkHwnd view, int bypass_cache)
{
    GorkViewCallbacks callbacks {};
    std::string current;
#if defined(_WIN32)
    WKPageRef page = nullptr;
#endif
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
            return;
        if (engine->adblock_runtime.view_enabled(view)
            && engine->adblock.url_is_blocked(it->second.url.c_str()))
            return;
        it->second.last_reload_bypass_cache = bypass_cache != 0 ? 1 : 0;
        it->second.loading = true;
        ++it->second.load_generation;
        current = it->second.url;
        callbacks = it->second.callbacks;
#if defined(_WIN32)
        page = static_cast<WKPageRef>(it->second.wk_page);
#endif
    }
    if (callbacks.on_loading_changed)
        callbacks.on_loading_changed(callbacks.user, 1, 0.05);
#if defined(_WIN32)
    if (page) {
        if (bypass_cache)
            WKPageReloadFromOrigin(page);
        else
            WKPageReload(page);
    } else if (callbacks.on_loading_changed) {
        callbacks.on_loading_changed(callbacks.user, 0, 1.0);
    }
#else
    (void)current;
    if (callbacks.on_loading_changed)
        callbacks.on_loading_changed(callbacks.user, 0, 1.0);
#endif
}

int engine_last_reload_bypass_cache(GorkEngine* engine, GorkHwnd view)
{
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return -1;
    return it->second.last_reload_bypass_cache;
}

void engine_go_back_native_view(GorkEngine* engine, GorkHwnd view)
{
#if defined(_WIN32)
    WKPageRef page = nullptr;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
            return;
        page = static_cast<WKPageRef>(it->second.wk_page);
    }
    if (page)
        WKPageGoBack(page);
#else
    GorkViewCallbacks callbacks {};
    std::string url;
    std::string title;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.history_index == 0)
            return;
        it->second.history_index -= 1;
        it->second.url = it->second.history[it->second.history_index];
        it->second.title = it->second.url;
        url = it->second.url;
        title = it->second.title;
        callbacks = it->second.callbacks;
    }
    if (callbacks.on_url_changed && !url.empty())
        callbacks.on_url_changed(callbacks.user, url.c_str());
    if (callbacks.on_title_changed && !title.empty())
        callbacks.on_title_changed(callbacks.user, title.c_str());
#endif
}

void engine_go_forward_native_view(GorkEngine* engine, GorkHwnd view)
{
#if defined(_WIN32)
    WKPageRef page = nullptr;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
            return;
        page = static_cast<WKPageRef>(it->second.wk_page);
    }
    if (page)
        WKPageGoForward(page);
#else
    GorkViewCallbacks callbacks {};
    std::string url;
    std::string title;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.history.empty())
            return;
        if (it->second.history_index + 1 >= it->second.history.size())
            return;
        it->second.history_index += 1;
        it->second.url = it->second.history[it->second.history_index];
        it->second.title = it->second.url;
        url = it->second.url;
        title = it->second.title;
        callbacks = it->second.callbacks;
    }
    if (callbacks.on_url_changed && !url.empty())
        callbacks.on_url_changed(callbacks.user, url.c_str());
    if (callbacks.on_title_changed && !title.empty())
        callbacks.on_title_changed(callbacks.user, title.c_str());
#endif
}

void engine_stop_native_view(GorkEngine* engine, GorkHwnd view)
{
    GorkViewCallbacks callbacks {};
#if defined(_WIN32)
    WKPageRef page = nullptr;
#endif
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
            return;
        it->second.loading = false;
        ++it->second.load_generation;
        callbacks = it->second.callbacks;
#if defined(_WIN32)
        page = static_cast<WKPageRef>(it->second.wk_page);
#endif
    }
#if defined(_WIN32)
    if (page)
        WKPageStopLoading(page);
#endif
    if (callbacks.on_loading_changed)
        callbacks.on_loading_changed(callbacks.user, 0, 1.0);
}

void engine_sleep_native_view(GorkEngine* engine, GorkHwnd view)
{
#if defined(_WIN32)
    WKPageRef page = nullptr;
    WKViewRef wk_view = nullptr;
    GorkHwnd hwnd = nullptr;
#endif
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.sleeping)
            return;
        it->second.sleeping = true;
#if defined(_WIN32)
        page = static_cast<WKPageRef>(it->second.wk_page);
        wk_view = static_cast<WKViewRef>(it->second.wk_view);
        hwnd = it->second.hwnd;
        it->second.wk_page = nullptr;
#endif
    }
#if defined(_WIN32)
    if (wk_view)
        WKViewSetIsInWindow(wk_view, false);
    if (page) {
        clear_page_clients(page);
        WKPageClose(page);
    }
    if (hwnd)
        ShowWindow(hwnd, SW_HIDE);
#endif
}

GorkHwnd engine_wake_native_view(GorkEngine* engine, GorkHwnd view)
{
    std::string url;
    GorkHwnd parent = nullptr;
    GorkViewCallbacks callbacks {};
    double zoom = 1.0;
    std::string container_id = "personal";
    int private_mode = 0;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end())
            return view;
        if (!it->second.sleeping)
            return view;
        url = it->second.url;
        parent = it->second.parent;
        callbacks = it->second.callbacks;
        zoom = it->second.zoom;
        container_id = it->second.container_id;
        private_mode = it->second.private_mode ? 1 : 0;
    }
    engine_destroy_native_view(engine, view);
    GorkHwnd woken = engine_create_native_view_ex(
        engine, parent, url.c_str(), &callbacks, container_id.c_str(), private_mode);
    if (woken)
        engine_set_page_zoom(engine, woken, zoom);
    return woken;
}

int engine_view_is_loading(GorkEngine* engine, GorkHwnd view)
{
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    auto it = engine->views.find(view);
    return it != engine->views.end() && it->second.loading ? 1 : 0;
}

void engine_prepare_destroy(GorkEngine* engine)
{
#if defined(_WIN32)
    if (engine) {
        engine->script_message_cb = nullptr;
        engine->script_message_user = nullptr;
        engine->login_capture_enabled = 0;
        engine->js_result_cb = nullptr;
        engine->js_result_user = nullptr;
        engine->security_cb = nullptr;
        engine->security_user = nullptr;
        drop_view_client_cert_requests(engine, nullptr);
        if (engine->content_compile_alive)
            engine->content_compile_alive->store(false);
        engine->content_compile_inflight = 0;
        engine->content_compile_pending = 0;
    }
    mark_webkit_destroying(engine);
    drain_memory_cache_removals(engine);
#else
    (void)engine;
#endif
}

void engine_release_shared(GorkEngine* engine)
{
#if defined(_WIN32)
    if (engine && engine->compiled_filter) {
        WKRelease(static_cast<WKTypeRef>(engine->compiled_filter));
        engine->compiled_filter = nullptr;
    }
    if (engine && engine->content_store) {
        WKRelease(static_cast<WKTypeRef>(engine->content_store));
        engine->content_store = nullptr;
    }
    release_shared_webkit(engine);
#else
    (void)engine;
#endif
}

void engine_trim_memory(GorkEngine* engine)
{
#if defined(_WIN32)
    trim_webkit_memory(engine, !any_view_awake(engine));
#else
    (void)engine;
#endif
}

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
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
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
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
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

    std::string password = password_utf8;
    std::string script = gork_autofill_script(username_utf8, password, expected_origin_utf8);
    WKStringRef wk_script = wk_string(script);
    gork_secure_zero_string(password);
    gork_secure_zero_string(script);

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

void engine_present_native_view(GorkEngine* engine, GorkHwnd view)
{
    if (!engine || !view)
        return;
    GorkHwnd hwnd = nullptr;
    GorkHwnd web_hwnd = nullptr;
    void* wk_view = nullptr;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.sleeping || it->second.destroying)
            return;
        hwnd = it->second.hwnd;
        web_hwnd = it->second.web_hwnd;
#if defined(_WIN32)
        wk_view = it->second.wk_view;
#endif
    }
#if defined(_WIN32)
    if (wk_view)
        WKViewSetIsInWindow(static_cast<WKViewRef>(wk_view), true);
    gork_present_pane_host(hwnd, web_hwnd);
    if (hwnd && IsWindow(hwnd) && !web_hwnd) {
        SetWindowRgn(hwnd, nullptr, TRUE);
        ShowWindow(hwnd, SW_SHOW);
        RECT client {};
        GetClientRect(hwnd, &client);
        SendMessageW(hwnd, WM_SIZE, 0, MAKELPARAM(client.right, client.bottom));
        InvalidateRect(hwnd, nullptr, TRUE);
        UpdateWindow(hwnd);
        RedrawWindow(hwnd, nullptr, nullptr, RDW_INVALIDATE | RDW_UPDATENOW | RDW_ALLCHILDREN);
    }
#else
    (void)hwnd;
    (void)wk_view;
#endif
}

static double clamp_page_zoom(double zoom)
{
    if (!std::isfinite(zoom))
        zoom = 1.0;
    if (zoom < 0.5)
        zoom = 0.5;
    if (zoom > 3.0)
        zoom = 3.0;
    return zoom;
}

int engine_set_page_zoom(GorkEngine* engine, GorkHwnd view, double zoom)
{
    if (!engine || !view)
        return 0;
    zoom = clamp_page_zoom(zoom);
#if defined(_WIN32)
    WKPageRef page = nullptr;
#endif
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
            return 0;
        it->second.zoom = zoom;
#if defined(_WIN32)
        page = static_cast<WKPageRef>(it->second.wk_page);
#endif
    }
#if defined(_WIN32)
    if (page)
        WKPageSetPageZoomFactor(page, zoom);
#endif
    return 1;
}

double engine_get_page_zoom(GorkEngine* engine, GorkHwnd view)
{
    if (!engine || !view)
        return 1.0;
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return 1.0;
    return it->second.zoom;
}

#if defined(_WIN32)
namespace {
enum {
    kGorkFindCaseInsensitive = 1 << 0,
    kGorkFindBackwards = 1 << 3,
    kGorkFindWrapAround = 1 << 4,
    kGorkFindShowIndicator = 1 << 6,
    kGorkFindShowHighlight = 1 << 7,
};

void install_find_client(GorkEngine* engine, WKPageRef page)
{
    WKPageFindClientV0 client {};
    client.base.version = 0;
    client.base.clientInfo = engine;
    client.didFindString = [](WKPageRef page_ref, WKStringRef, unsigned match_count, const void* info) {
        auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
        if (!eng)
            return;
        {
            std::lock_guard<std::mutex> lock(eng->stub_mu);
            if (EngineView* item = find_view_by_page(eng, page_ref)) {
                item->find_matches = match_count;
                item->find_active = match_count == 0 ? 0 : 1;
            }
        }
        unsigned generation = 0;
        {
            std::lock_guard<std::mutex> lock(eng->stub_mu);
            generation = eng->find_generation;
        }
        engine_notify_find_count(eng, match_count, generation);
    };
    client.didFailToFindString = [](WKPageRef page_ref, WKStringRef, const void* info) {
        auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
        if (!eng)
            return;
        unsigned generation = 0;
        {
            std::lock_guard<std::mutex> lock(eng->stub_mu);
            if (EngineView* item = find_view_by_page(eng, page_ref)) {
                item->find_matches = 0;
                item->find_active = 0;
            }
            generation = eng->find_generation;
        }
        engine_notify_find_count(eng, 0, generation);
    };
    client.didCountStringMatches = [](WKPageRef page_ref, WKStringRef, unsigned match_count, const void* info) {
        auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
        if (!eng)
            return;
        {
            std::lock_guard<std::mutex> lock(eng->stub_mu);
            if (EngineView* item = find_view_by_page(eng, page_ref))
                item->find_matches = match_count;
        }
        unsigned generation = 0;
        {
            std::lock_guard<std::mutex> lock(eng->stub_mu);
            generation = eng->find_generation;
        }
        engine_notify_find_count(eng, match_count, generation);
    };
    WKPageSetPageFindClient(page, &client.base);
}

std::wstring utf8_to_wide(const std::string& utf8)
{
    if (utf8.empty())
        return {};
    const int n = MultiByteToWideChar(CP_UTF8, 0, utf8.c_str(), -1, nullptr, 0);
    std::wstring out(n > 0 ? n - 1 : 0, L'\0');
    if (n > 1)
        MultiByteToWideChar(CP_UTF8, 0, utf8.c_str(), -1, out.data(), n);
    return out;
}

std::string wide_to_utf8(const std::wstring& wide)
{
    if (wide.empty())
        return {};
    const int n = WideCharToMultiByte(CP_UTF8, 0, wide.c_str(), -1, nullptr, 0, nullptr, nullptr);
    std::string out(n > 0 ? n - 1 : 0, '\0');
    if (n > 1)
        WideCharToMultiByte(CP_UTF8, 0, wide.c_str(), -1, out.data(), n, nullptr, nullptr);
    return out;
}

std::string sanitize_filename(const std::string& name)
{
    std::string trimmed = name;
    while (!trimmed.empty() && (trimmed.back() == '.' || trimmed.back() == ' '))
        trimmed.pop_back();
    if (trimmed.empty() || trimmed == "." || trimmed == "..")
        return "download";
    std::string out;
    for (unsigned char ch : trimmed) {
        switch (ch) {
        case '<':
        case '>':
        case ':':
        case '"':
        case '/':
        case '\\':
        case '|':
        case '?':
        case '*':
            out.push_back('_');
            break;
        default:
            out.push_back(ch < 32 ? '_' : static_cast<char>(ch));
            break;
        }
    }
    if (out.empty())
        return "download";
    std::string stem = out;
    const auto dot = out.find('.');
    if (dot != std::string::npos)
        stem = out.substr(0, dot);
    for (char& ch : stem) {
        if (ch >= 'a' && ch <= 'z')
            ch = static_cast<char>(ch - 'a' + 'A');
    }
    const bool reserved = stem == "CON" || stem == "PRN" || stem == "AUX" || stem == "NUL"
        || stem == "COM1" || stem == "COM2" || stem == "COM3" || stem == "COM4" || stem == "COM5"
        || stem == "COM6" || stem == "COM7" || stem == "COM8" || stem == "COM9" || stem == "LPT1"
        || stem == "LPT2" || stem == "LPT3" || stem == "LPT4" || stem == "LPT5" || stem == "LPT6"
        || stem == "LPT7" || stem == "LPT8" || stem == "LPT9";
    return reserved ? "download" : out;
}

std::wstring downloads_directory(GorkEngine* engine)
{
    if (engine && engine->qa_mode && !engine->user_data_dir.empty()) {
        std::wstring dir = utf8_to_wide(engine->user_data_dir) + L"\\Downloads";
        CreateDirectoryW(utf8_to_wide(engine->user_data_dir).c_str(), nullptr);
        CreateDirectoryW(dir.c_str(), nullptr);
        return dir;
    }
    PWSTR known = nullptr;
    if (SUCCEEDED(SHGetKnownFolderPath(FOLDERID_Downloads, 0, nullptr, &known)) && known) {
        std::wstring dir = known;
        CoTaskMemFree(known);
        return dir;
    }
    wchar_t profile[MAX_PATH] {};
    GetEnvironmentVariableW(L"USERPROFILE", profile, MAX_PATH);
    return std::wstring(profile) + L"\\Downloads";
}

std::wstring unique_download_path(const std::wstring& dir, const std::string& filename)
{
    const std::string safe = sanitize_filename(filename);
    std::wstring candidate = dir + L"\\" + utf8_to_wide(safe);
    if (GetFileAttributesW(candidate.c_str()) == INVALID_FILE_ATTRIBUTES)
        return candidate;
    std::string stem = safe;
    std::string ext;
    const auto dot = safe.find_last_of('.');
    if (dot != std::string::npos && dot != 0) {
        stem = safe.substr(0, dot);
        ext = safe.substr(dot);
    }
    for (int n = 1; n < 10000; ++n) {
        std::wstring next = dir + L"\\" + utf8_to_wide(stem + " (" + std::to_string(n) + ")" + ext);
        if (GetFileAttributesW(next.c_str()) == INVALID_FILE_ATTRIBUTES)
            return next;
    }
    return candidate + L".download";
}

void emit_download(
    GorkEngine* engine,
    uint64_t id,
    int state,
    const std::string& url,
    const std::string& filename,
    const std::string& path,
    uint64_t received,
    uint64_t total)
{
    if (!engine || !engine->download_cb)
        return;
    engine->download_cb(
        engine->download_user,
        id,
        state,
        url.c_str(),
        filename.c_str(),
        path.c_str(),
        received,
        total);
}

#if defined(GORK_HAS_WK_DOWNLOAD_CLIENT) && defined(GORK_HAS_WK_DOWNLOAD)
struct DownloadTrack {
    uint64_t id = 0;
    std::string url;
    std::string filename;
    std::string path;
    uint64_t received = 0;
};

std::mutex g_download_mu;
std::unordered_map<WKDownloadRef, DownloadTrack> g_downloads;

void download_did_start(WKContextRef, WKDownloadRef download, const void* info)
{
    auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
    if (!eng || !download)
        return;
    DownloadTrack track;
    track.id = eng->next_download_id++;
    if (WKURLRequestRef request = WKDownloadCopyRequest(download)) {
        if (WKURLRef url = WKURLRequestCopyURL(request)) {
            track.url = copy_wk_url(url);
            WKRelease(url);
        }
        WKRelease(request);
    }
    {
        std::lock_guard<std::mutex> lock(g_download_mu);
        g_downloads[download] = track;
    }
    emit_download(eng, track.id, 0, track.url, track.filename, track.path, 0, 0);
}

WKStringRef download_decide_destination(
    WKContextRef,
    WKDownloadRef download,
    WKStringRef suggested,
    bool* allow_overwrite,
    const void* info)
{
    auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
    if (allow_overwrite)
        *allow_overwrite = false;
    std::string name = from_wk(suggested);
    const std::wstring path = unique_download_path(downloads_directory(eng), name);
    const std::string utf8 = wide_to_utf8(path);
    {
        std::lock_guard<std::mutex> lock(g_download_mu);
        auto it = g_downloads.find(download);
        if (it != g_downloads.end()) {
            it->second.filename = sanitize_filename(name);
            it->second.path = utf8;
            emit_download(
                eng,
                it->second.id,
                0,
                it->second.url,
                it->second.filename,
                it->second.path,
                it->second.received,
                0);
        }
    }
    return WKStringCreateWithUTF8CString(utf8.c_str());
}

void download_did_create_destination(WKContextRef, WKDownloadRef download, WKStringRef path, const void* info)
{
    auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
    std::lock_guard<std::mutex> lock(g_download_mu);
    auto it = g_downloads.find(download);
    if (it == g_downloads.end())
        return;
    it->second.path = from_wk(path);
    emit_download(
        eng,
        it->second.id,
        0,
        it->second.url,
        it->second.filename,
        it->second.path,
        it->second.received,
        0);
}

void download_did_receive_data(WKContextRef, WKDownloadRef download, uint64_t length, const void* info)
{
    auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
    std::lock_guard<std::mutex> lock(g_download_mu);
    auto it = g_downloads.find(download);
    if (it == g_downloads.end())
        return;
    it->second.received += length;
    emit_download(
        eng,
        it->second.id,
        0,
        it->second.url,
        it->second.filename,
        it->second.path,
        it->second.received,
        0);
}

void download_did_finish(WKContextRef, WKDownloadRef download, const void* info)
{
    auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
    DownloadTrack track;
    {
        std::lock_guard<std::mutex> lock(g_download_mu);
        auto it = g_downloads.find(download);
        if (it == g_downloads.end())
            return;
        track = it->second;
        g_downloads.erase(it);
    }
    gork::write_zone_identifier(
        track.path, track.url, track.url, eng && (eng->private_mode != 0));
    emit_download(eng, track.id, 1, track.url, track.filename, track.path, track.received, track.received);
}

void download_did_fail(WKContextRef, WKDownloadRef download, WKErrorRef, const void* info)
{
    auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
    DownloadTrack track;
    {
        std::lock_guard<std::mutex> lock(g_download_mu);
        auto it = g_downloads.find(download);
        if (it == g_downloads.end())
            return;
        track = it->second;
        g_downloads.erase(it);
    }
    emit_download(eng, track.id, 2, track.url, track.filename, track.path, track.received, 0);
}

void download_did_cancel(WKContextRef, WKDownloadRef download, const void* info)
{
    auto* eng = static_cast<GorkEngine*>(const_cast<void*>(info));
    DownloadTrack track;
    {
        std::lock_guard<std::mutex> lock(g_download_mu);
        auto it = g_downloads.find(download);
        if (it == g_downloads.end())
            return;
        track = it->second;
        g_downloads.erase(it);
    }
    emit_download(eng, track.id, 3, track.url, track.filename, track.path, track.received, 0);
}
#endif

int cancel_tracked_download(uint64_t download_id)
{
#if defined(GORK_HAS_WK_DOWNLOAD)
    std::lock_guard<std::mutex> lock(g_download_mu);
    WKDownloadRef found = nullptr;
    for (auto& [download, track] : g_downloads) {
        if (track.id == download_id) {
            found = download;
            break;
        }
    }
    if (found) {
        g_downloads.erase(found);
        WKDownloadCancel(found, nullptr, nullptr);
        return 1;
    }
#else
    (void)download_id;
#endif
    return 0;
}

struct MediaEvalCtx {
    GorkEngine* engine = nullptr;
    GorkHwnd view = nullptr;
};

void on_media_javascript(WKTypeRef result, WKErrorRef, void* context)
{
    std::unique_ptr<MediaEvalCtx> ctx(static_cast<MediaEvalCtx*>(context));
    if (!ctx || !ctx->engine)
        return;
    bool audible = false;
    if (result && WKGetTypeID(result) == WKStringGetTypeID())
        audible = from_wk(static_cast<WKStringRef>(const_cast<void*>(result))) == "1";
    bool muted = false;
    GorkEngineMediaFn cb = nullptr;
    void* user = nullptr;
    {
        std::lock_guard<std::mutex> lock(ctx->engine->stub_mu);
        auto it = ctx->engine->views.find(ctx->view);
        if (it == ctx->engine->views.end() || it->second.destroying)
            return;
        it->second.audible = audible;
        muted = it->second.muted;
        cb = ctx->engine->media_cb;
        user = ctx->engine->media_user;
    }
    if (cb)
        cb(user, ctx->view, audible ? 1 : 0, muted ? 1 : 0);
}

void install_download_client(GorkEngine* engine)
{
#if defined(GORK_HAS_WK_DOWNLOAD_CLIENT) && defined(GORK_HAS_WK_DOWNLOAD)
    WKContextRef context = shared_context(engine);
    if (!context)
        return;
    WKContextDownloadClientV0 client {};
    client.base.version = 0;
    client.base.clientInfo = engine;
    client.didStart = &download_did_start;
    client.decideDestinationWithSuggestedFilename = &download_decide_destination;
    client.didCreateDestination = &download_did_create_destination;
    client.didReceiveData = &download_did_receive_data;
    client.didFinish = &download_did_finish;
    client.didFail = &download_did_fail;
    client.didCancel = &download_did_cancel;
    WKContextSetDownloadClient(context, &client.base);
#else
    (void)engine;
#endif
}

}  // namespace
#endif


int engine_find_in_page(GorkEngine* engine, GorkHwnd view, const char* query, int forward, int match_case)
{
    if (!engine || !view || !query)
        return 0;
#if defined(_WIN32)
    WKPageRef page = nullptr;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
            return 0;
        page = static_cast<WKPageRef>(it->second.wk_page);
    }
    if (!page)
        return 0;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
            return 0;
        ++engine->find_generation;
        if (engine->find_generation == 0)
            engine->find_generation = 1;
    }
    install_find_client(engine, page);
    WKStringRef text = WKStringCreateWithUTF8CString(query);
    WKFindOptions options = kGorkFindWrapAround | kGorkFindShowIndicator | kGorkFindShowHighlight;
    if (!match_case)
        options |= kGorkFindCaseInsensitive;
    if (!forward)
        options |= kGorkFindBackwards;
    WKPageFindString(page, text, static_cast<WKFindOptions>(options), 1000);
    WKPageCountStringMatches(page, text, static_cast<WKFindOptions>(options), 1000);
    if (text)
        WKRelease(text);
    return 1;
#else
    (void)forward;
    (void)match_case;
    return 0;
#endif
}

unsigned engine_find_match_count(GorkEngine* engine, GorkHwnd view)
{
    if (!engine || !view)
        return 0;
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return 0;
    return it->second.find_matches;
}

void engine_hide_find_ui(GorkEngine* engine, GorkHwnd view)
{
    if (!engine || !view)
        return;
#if defined(_WIN32)
    WKPageRef page = nullptr;
#endif
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end())
            return;
        it->second.find_matches = 0;
        it->second.find_active = 0;
        ++engine->find_generation;
        if (engine->find_generation == 0)
            engine->find_generation = 1;
#if defined(_WIN32)
        page = static_cast<WKPageRef>(it->second.wk_page);
#endif
    }
#if defined(_WIN32)
    if (page)
        WKPageHideFindUI(page);
#endif
}

void engine_set_glance_callback(GorkEngine* engine, GorkEngineGlanceFn callback, void* user)
{
    if (!engine)
        return;
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    engine->glance_cb = callback;
    engine->glance_user = user;
}

void engine_set_download_callback(GorkEngine* engine, GorkEngineDownloadFn callback, void* user)
{
    if (!engine)
        return;
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    engine->download_cb = callback;
    engine->download_user = user;
}

void engine_set_media_callback(GorkEngine* engine, GorkEngineMediaFn callback, void* user)
{
    if (!engine)
        return;
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    engine->media_cb = callback;
    engine->media_user = user;
}

void engine_set_qa_mode(GorkEngine* engine, int qa_mode)
{
    if (engine)
        engine->qa_mode = qa_mode;
}

int engine_cancel_download(GorkEngine* engine, uint64_t download_id)
{
    (void)engine;
#if defined(_WIN32)
    return cancel_tracked_download(download_id);
#else
    (void)download_id;
    return 0;
#endif
}

namespace {
void run_page_javascript(WKPageRef page, const std::string& script)
{
#if defined(_WIN32)
    if (!page)
        return;
    HMODULE webkit = GetModuleHandleW(L"WebKit.dll");
    if (!webkit)
        webkit = GetModuleHandleW(L"WebKit2.dll");
    if (!webkit)
        return;
    WKStringRef wk_script = WKStringCreateWithUTF8CString(script.c_str());
    using EvalJsFn = void (*)(WKPageRef, WKStringRef, void*, void (*)(WKTypeRef, WKErrorRef, void*));
    auto eval_js = reinterpret_cast<EvalJsFn>(GetProcAddress(webkit, "WKPageEvaluateJavaScriptInMainFrame"));
    if (eval_js)
        eval_js(page, wk_script, nullptr, nullptr);
    WKRelease(wk_script);
#else
    (void)page;
    (void)script;
#endif
}
}  // namespace

int engine_set_view_muted(GorkEngine* engine, GorkHwnd view, int muted)
{
    if (!engine || !view)
        return 0;
#if defined(_WIN32)
    WKPageRef page = nullptr;
#endif
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end())
            return 0;
        it->second.muted = muted != 0;
#if defined(_WIN32)
        page = static_cast<WKPageRef>(it->second.wk_page);
#endif
    }
#if defined(_WIN32)
    if (page) {
        HMODULE webkit = GetModuleHandleW(L"WebKit.dll");
        if (!webkit)
            webkit = GetModuleHandleW(L"WebKit2.dll");
        using SetMutedFn = void (*)(WKPageRef, bool);
        auto set_muted = webkit ? reinterpret_cast<SetMutedFn>(GetProcAddress(webkit, "WKPageSetMuted")) : nullptr;
        if (set_muted)
            set_muted(page, muted != 0);
        else
            run_page_javascript(
                page,
                muted ? "document.querySelectorAll('video,audio').forEach(m=>m.muted=true)"
                      : "document.querySelectorAll('video,audio').forEach(m=>m.muted=false)");
    }
#endif
    return 1;
}

int engine_view_is_muted(GorkEngine* engine, GorkHwnd view)
{
    if (!engine || !view)
        return 0;
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    auto it = engine->views.find(view);
    return it != engine->views.end() && it->second.muted ? 1 : 0;
}

int engine_view_is_audible(GorkEngine* engine, GorkHwnd view)
{
    if (!engine || !view)
        return 0;
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    auto it = engine->views.find(view);
    return it != engine->views.end() && it->second.audible ? 1 : 0;
}

int engine_media_play_pause(GorkEngine* engine, GorkHwnd view)
{
    if (!engine || !view)
        return 0;
#if defined(_WIN32)
    WKPageRef page = nullptr;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end())
            return 0;
        page = static_cast<WKPageRef>(it->second.wk_page);
    }
    run_page_javascript(
        page,
        "(function(){var m=document.querySelector('video,audio');if(!m)return;"
        "if(m.paused)m.play();else m.pause();})()");
    return 1;
#else
    return 0;
#endif
}

int engine_refresh_media_state(GorkEngine* engine, GorkHwnd view)
{
    if (!engine || !view)
        return 0;
#if defined(_WIN32)
    WKPageRef page = nullptr;
    bool muted = false;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
            return 0;
        page = static_cast<WKPageRef>(it->second.wk_page);
        muted = it->second.muted;
    }
    if (page) {
        HMODULE webkit = GetModuleHandleW(L"WebKit.dll");
        if (!webkit)
            webkit = GetModuleHandleW(L"WebKit2.dll");
        using EvalJsFn = void (*)(WKPageRef, WKStringRef, void*, void (*)(WKTypeRef, WKErrorRef, void*));
        auto eval_js = webkit
            ? reinterpret_cast<EvalJsFn>(GetProcAddress(webkit, "WKPageEvaluateJavaScriptInMainFrame"))
            : nullptr;
        if (eval_js) {
            WKStringRef script = WKStringCreateWithUTF8CString(
                "(function(){try{var m=document.querySelectorAll('video,audio');"
                "for(var i=0;i<m.length;i++){if(!m[i].paused)return '1';}return '0';}"
                "catch(e){return '0';}})()");
            auto* ctx = new MediaEvalCtx{engine, view};
            eval_js(page, script, ctx, &on_media_javascript);
            WKRelease(script);
        }
    }
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return 0;
    (void)muted;
    return it->second.audible ? 1 : 0;
#else
    return 0;
#endif
}

void engine_set_private_mode(GorkEngine* engine, int private_mode)
{
    if (engine)
        engine->private_mode = private_mode ? 1 : 0;
}

int engine_evaluate_javascript_async(
    GorkEngine* engine,
    GorkHwnd view,
    const char* script_utf8,
    GorkEngineJsResultFn callback,
    void* user)
{
    if (!engine || !view || !script_utf8 || !callback)
        return 0;
#if defined(_WIN32)
    WKPageRef page = nullptr;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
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
    struct AsyncJsCtx {
        GorkEngine* engine;
        GorkHwnd view;
        GorkEngineJsResultFn callback;
        void* user;
        WKPageRef page;
    };
    auto* ctx = new AsyncJsCtx{engine, view, callback, user, page};
    WKStringRef script = WKStringCreateWithUTF8CString(script_utf8);
    using EvalJsFn = void (*)(WKPageRef, WKStringRef, void*, void (*)(WKTypeRef, WKErrorRef, void*));
    auto eval_js = reinterpret_cast<EvalJsFn>(GetProcAddress(webkit, "WKPageEvaluateJavaScriptInMainFrame"));
    if (!eval_js) {
        delete ctx;
        WKRelease(script);
        WKRelease(page);
        return 0;
    }
    eval_js(page, script, ctx, [](WKTypeRef result, WKErrorRef, void* context) {
        std::unique_ptr<AsyncJsCtx> holder(static_cast<AsyncJsCtx*>(context));
        std::string text;
        if (result && WKGetTypeID(result) == WKStringGetTypeID()) {
            WKStringRef value = static_cast<WKStringRef>(const_cast<void*>(result));
            const size_t max = WKStringGetMaximumUTF8CStringSize(value);
            if (max > 0) {
                text.assign(max, '\0');
                const size_t n = WKStringGetUTF8CString(value, text.data(), max);
                if (n > 0)
                    text.resize(n - 1);
                else
                    text.clear();
            }
        }
        if (holder->callback)
            holder->callback(holder->user, holder->view, text.c_str());
        if (holder->page)
            WKRelease(holder->page);
    });
    WKRelease(script);
    return 1;
#else
    (void)engine;
    (void)view;
    (void)script_utf8;
    callback(user, view, "");
    return 1;
#endif
}

void engine_set_script_message_callback(
    GorkEngine* engine,
    GorkEngineScriptMessageFn callback,
    void* user)
{
    if (!engine)
        return;
    engine->script_message_cb = callback;
    engine->script_message_user = user;
}

void engine_set_login_capture_enabled(GorkEngine* engine, int enabled)
{
    if (engine)
        engine->login_capture_enabled = enabled ? 1 : 0;
}

int engine_autofill_totp(
    GorkEngine* engine,
    GorkHwnd view,
    const char* code_utf8,
    const char* expected_origin_utf8)
{
    if (!engine || !view || !code_utf8 || !expected_origin_utf8)
        return 0;
#if defined(_WIN32)
    std::string digits;
    for (const char* p = code_utf8; *p; ++p) {
        if (*p >= '0' && *p <= '9')
            digits.push_back(*p);
    }
    if (digits.empty())
        return 0;
    std::string origin = expected_origin_utf8;
    std::string script = std::string("(function(){try{if(location.origin!==")
        + gork_json_escape(origin)
        + ")return;var code=" + gork_json_escape(digits)
        + ";var sels=['input[autocomplete=\"one-time-code\"]','input[name*=\"otp\" i]','input[id*=\"otp\" i]','input[inputmode=\"numeric\"]'];"
        + "for(var i=0;i<sels.length;i++){var el=document.querySelector(sels[i]);if(el){el.focus();el.value=code;el.dispatchEvent(new Event('input',{bubbles:true}));return;}}"
        + "var a=document.activeElement;if(a){a.value=code;a.dispatchEvent(new Event('input',{bubbles:true}));}}catch(e){}})();";
    return engine_evaluate_javascript_async(engine, view, script.c_str(), [](void*, GorkHwnd, const char*) {}, nullptr);
#else
    return 0;
#endif
}

void engine_set_security_callback(GorkEngine* engine, GorkEngineSecurityFn callback, void* user)
{
    if (!engine)
        return;
    engine->security_cb = callback;
    engine->security_user = user;
    if (!callback)
        drop_view_client_cert_requests(engine, nullptr);
}

void engine_set_security_flags(
    GorkEngine* engine,
    int https_first,
    int block_third_party_cookies,
    int block_popups)
{
    if (!engine)
        return;
    engine->https_first = https_first;
    engine->block_third_party_cookies = block_third_party_cookies;
    engine->block_popups = block_popups;
#if defined(_WIN32)
    if (engine->webkit.data_store)
        apply_store_privacy(engine, static_cast<WKWebsiteDataStoreRef>(engine->webkit.data_store));
    if (engine->webkit.private_store)
        apply_store_privacy(engine, static_cast<WKWebsiteDataStoreRef>(engine->webkit.private_store));
    for (auto& [id, store] : engine->webkit.container_stores) {
        (void)id;
        if (store)
            apply_store_privacy(engine, static_cast<WKWebsiteDataStoreRef>(store));
    }
#endif
}

int engine_client_certificate_mtls_available(GorkEngine* engine)
{
    if (!engine)
        return 0;
#if defined(_WIN32)
    HMODULE webkit = GetModuleHandleW(L"WebKit.dll");
    if (!webkit)
        webkit = GetModuleHandleW(L"WebKit2.dll");
    if (!webkit)
        return 0;
    using AvailableFn = int (*)();
    auto* available = reinterpret_cast<AvailableFn>(GetProcAddress(webkit, "WKWindowsClientCertificateIsAvailable"));
    auto* create = GetProcAddress(webkit, "WKCredentialCreateWithWindowsStoreThumbprint");
    auto* use = GetProcAddress(webkit, "WKAuthenticationDecisionListenerUseWindowsClientCertificate");
    engine->client_cert_mtls_available = (available && available() && create && use) ? 1 : 0;
    return engine->client_cert_mtls_available;
#else
    (void)engine;
    return 0;
#endif
}

int engine_security_respond(GorkEngine* engine, uint64_t request_id, int decision, const char* extra_utf8)
{
    if (!engine || request_id == 0)
        return 0;
    GorkEngine::PendingClientCertRequest client;
    bool have_client = false;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->pending_client_certs.find(request_id);
        if (it != engine->pending_client_certs.end()) {
            client = it->second;
            engine->pending_client_certs.erase(it);
            have_client = true;
        }
    }
    if (have_client) {
#if defined(_WIN32) && defined(GORK_HAS_WK_AUTH)
        auto listener = static_cast<WKAuthenticationDecisionListenerRef>(client.listener);
        const std::string thumb = gork::normalize_sha1_thumbprint(extra_utf8);
        const bool accept = decision != 0 && !thumb.empty() && engine_client_certificate_mtls_available(engine);
        if (listener) {
            if (accept) {
                HMODULE webkit = GetModuleHandleW(L"WebKit.dll");
                if (!webkit)
                    webkit = GetModuleHandleW(L"WebKit2.dll");
                using UseFn = void (*)(WKAuthenticationDecisionListenerRef, WKStringRef);
                auto* use = webkit
                    ? reinterpret_cast<UseFn>(GetProcAddress(
                          webkit, "WKAuthenticationDecisionListenerUseWindowsClientCertificate"))
                    : nullptr;
                if (use) {
                    WKStringRef thumb_ref = WKStringCreateWithUTF8CString(thumb.c_str());
                    use(listener, thumb_ref);
                    if (thumb_ref)
                        WKRelease(thumb_ref);
                } else {
                    WKAuthenticationDecisionListenerCancel(listener);
                }
            } else {
                WKAuthenticationDecisionListenerCancel(listener);
            }
            WKRelease(listener);
        }
        return accept ? 1 : 0;
#else
        (void)decision;
        (void)extra_utf8;
        return 0;
#endif
    }
    GorkEngine::PendingPermissionRequest pending;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->pending_permissions.find(request_id);
        if (it == engine->pending_permissions.end())
            return 0;
        pending = it->second;
        engine->pending_permissions.erase(it);
    }
    if (!pending.request)
        return 0;
    const bool allow = decision != 0;
    if (pending.kind == 0) {
        auto request = static_cast<WKGeolocationPermissionRequestRef>(pending.request);
        if (allow)
            WKGeolocationPermissionRequestAllow(request);
        else
            WKGeolocationPermissionRequestDeny(request);
    } else if (pending.kind == 1) {
        auto request = static_cast<WKNotificationPermissionRequestRef>(pending.request);
        if (allow)
            WKNotificationPermissionRequestAllow(request);
        else
            WKNotificationPermissionRequestDeny(request);
    } else {
        auto request = static_cast<WKUserMediaPermissionRequestRef>(pending.request);
        if (allow) {
            WKStringRef empty = WKStringCreateWithUTF8CString("");
            WKUserMediaPermissionRequestAllow(request, empty, empty);
            if (empty)
                WKRelease(empty);
        } else {
            WKUserMediaPermissionRequestDeny(request, kWKPermissionDenied);
        }
    }
    WKRelease(static_cast<WKTypeRef>(pending.request));
    return 1;
}

int engine_load_native_html(
    GorkEngine* engine,
    GorkHwnd view,
    const char* html_utf8,
    const char* base_url_utf8)
{
    if (!engine || !view || !html_utf8)
        return 0;
    GorkViewCallbacks callbacks {};
    std::string loaded = base_url_utf8 && base_url_utf8[0] ? base_url_utf8 : "gork-ui://interstitial/";
#if defined(_WIN32)
    WKPageRef page = nullptr;
#endif
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
            return 0;
        it->second.url = loaded;
        it->second.loading = true;
        callbacks = it->second.callbacks;
#if defined(_WIN32)
        page = static_cast<WKPageRef>(it->second.wk_page);
#endif
    }
#if defined(_WIN32)
    if (page) {
        WKStringRef html = WKStringCreateWithUTF8CString(html_utf8);
        WKURLRef base = WKURLCreateWithUTF8CString(loaded.c_str());
        WKPageLoadHTMLString(page, html, base);
        if (html)
            WKRelease(html);
        if (base)
            WKRelease(base);
    }
#endif
    if (callbacks.on_url_changed)
        callbacks.on_url_changed(callbacks.user, loaded.c_str());
    return 1;
}

void engine_allow_http_host(GorkEngine* engine, const char* host_utf8)
{
    if (!engine || !host_utf8 || !host_utf8[0])
        return;
    std::string host = gork::http_url_host(std::string("http://") + host_utf8);
    if (host.empty())
        host = host_utf8;
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    engine->http_bypass_hosts.insert(host);
}

void engine_clear_http_hosts(GorkEngine* engine)
{
    if (!engine)
        return;
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    engine->http_bypass_hosts.clear();
}

#if defined(_WIN32)
static HMODULE webkit_module()
{
    HMODULE webkit = GetModuleHandleW(L"WebKit.dll");
    if (!webkit)
        webkit = GetModuleHandleW(L"WebKit2.dll");
    return webkit;
}

#if !defined(GORK_HAS_WK_CONTENT_FILTER)
typedef const struct OpaqueWKUserContentFilter* WKUserContentFilterRef;
#endif
#if !defined(GORK_HAS_WK_CONTENT_EXTENSIONS)
typedef const struct OpaqueWKUserContentExtensionStore* WKUserContentExtensionStoreRef;
typedef uint32_t WKUserContentExtensionStoreResult;
typedef void (*WKUserContentExtensionStoreFunction)(
    WKUserContentFilterRef,
    WKUserContentExtensionStoreResult,
    void*);
#endif
#if !defined(GORK_HAS_WK_USER_SCRIPT)
typedef const struct OpaqueWKUserScript* WKUserScriptRef;
typedef enum {
    kWKInjectAtDocumentStart = 0,
    kWKInjectAtDocumentEnd = 1
} _WKUserScriptInjectionTime;
#endif
#if !defined(GORK_HAS_WK_CONTENT_EXTENSIONS)
enum { kWKUserContentExtensionStoreSuccess = 0 };
#endif
#if !defined(GORK_HAS_WK_ARRAY)
typedef const struct OpaqueWKArray* WKArrayRef;
#endif
#endif

#if defined(_WIN32) && defined(GORK_HAS_WK_USER_CONTENT)
static void compile_content_blocker(GorkEngine* engine);

struct ContentCompileCtx {
    GorkEngine* engine = nullptr;
    std::shared_ptr<std::atomic<bool>> alive;
    std::string json;
    uint64_t generation = 0;
};

static std::mutex g_shared_filter_mu;
static void* g_shared_filter = nullptr;
static std::string g_shared_filter_json;

static void publish_shared_filter(WKUserContentFilterRef filter, const std::string& json)
{
    if (!filter || json.empty() || json == "[]")
        return;
    std::lock_guard<std::mutex> lock(g_shared_filter_mu);
    if (g_shared_filter)
        WKRelease(static_cast<WKTypeRef>(g_shared_filter));
    WKRetain(filter);
    g_shared_filter = const_cast<void*>(static_cast<const void*>(filter));
    g_shared_filter_json = json;
}

static WKUserContentFilterRef retain_shared_filter(const std::string& json)
{
    std::lock_guard<std::mutex> lock(g_shared_filter_mu);
    if (!g_shared_filter || g_shared_filter_json != json)
        return nullptr;
    WKRetain(static_cast<WKTypeRef>(g_shared_filter));
    return static_cast<WKUserContentFilterRef>(g_shared_filter);
}

static void adopt_compiled_filter(GorkEngine* engine, WKUserContentFilterRef filter, const std::string& json)
{
    if (!engine)
        return;
    if (engine->compiled_filter)
        WKRelease(static_cast<WKTypeRef>(engine->compiled_filter));
    engine->compiled_filter = nullptr;
    if (filter) {
        WKRetain(filter);
        engine->compiled_filter = const_cast<void*>(static_cast<const void*>(filter));
    }
    engine->compiled_blocker_json = json;
}

static void on_content_extension_compiled(
    WKUserContentFilterRef filter,
    WKUserContentExtensionStoreResult result,
    void* context)
{
    auto* ctx = static_cast<ContentCompileCtx*>(context);
    if (!ctx)
        return;
    GorkEngine* engine = ctx->engine;
    const bool alive = ctx->alive && ctx->alive->load();
    const std::string compiled_json = ctx->json;
    const uint64_t generation = ctx->generation;
    delete ctx;
    if (!alive || !engine)
        return;
    engine->content_compile_inflight = 0;
    const std::string current = engine->adblock_runtime.content_blocker_json();
    const bool stale = current != compiled_json || engine->content_compile_generation != generation
        || engine->content_compile_pending;
    engine->content_compile_pending = 0;
    if (result != kWKUserContentExtensionStoreSuccess || !filter) {
        if (stale)
            compile_content_blocker(engine);
        return;
    }
    adopt_compiled_filter(engine, filter, compiled_json);
    if (!engine->private_mode)
        publish_shared_filter(filter, compiled_json);
    engine_apply_adblock_all_views(engine);
    if (stale || engine->adblock_runtime.content_blocker_json() != compiled_json)
        compile_content_blocker(engine);
}

static void compile_content_blocker(GorkEngine* engine)
{
    if (!engine)
        return;
    if (!engine->content_compile_alive)
        engine->content_compile_alive = std::make_shared<std::atomic<bool>>(true);
    if (!engine->content_compile_alive->load())
        return;
    const std::string json = engine->adblock_runtime.content_blocker_json();
    HMODULE webkit = webkit_module();
    if (!webkit)
        return;
    if (engine->compiled_filter && engine->compiled_blocker_json == json)
        return;
    if (engine->private_mode) {
        if (WKUserContentFilterRef shared = retain_shared_filter(json)) {
            adopt_compiled_filter(engine, shared, json);
            WKRelease(shared);
            return;
        }
    }
#if defined(GORK_HAS_WK_CONTENT_EXTENSIONS)
    using StoreCreateFn = WKUserContentExtensionStoreRef (*)(WKStringRef);
    using StoreCompileFn = void (*)(
        WKUserContentExtensionStoreRef,
        WKStringRef,
        WKStringRef,
        void*,
        WKUserContentExtensionStoreFunction);
    auto store_create =
        reinterpret_cast<StoreCreateFn>(GetProcAddress(webkit, "WKUserContentExtensionStoreCreate"));
    auto store_compile = reinterpret_cast<StoreCompileFn>(
        GetProcAddress(webkit, "WKUserContentExtensionStoreCompile"));
    if (store_create && store_compile) {
        if (!engine->private_mode && !engine->content_store) {
            std::string path = engine->user_data_dir;
            if (path.empty())
                path = ".";
            path += "\\adblock\\webkit-store";
            WKStringRef wk_path = WKStringCreateWithUTF8CString(path.c_str());
            WKUserContentExtensionStoreRef store = store_create(wk_path);
            if (wk_path)
                WKRelease(wk_path);
            engine->content_store = const_cast<void*>(static_cast<const void*>(store));
        }
        if (engine->content_store && !engine->private_mode && json != "[]") {
            if (engine->content_compile_inflight) {
                engine->content_compile_pending = 1;
                return;
            }
            WKStringRef ident = WKStringCreateWithUTF8CString("gork-shield");
            WKStringRef rules = WKStringCreateWithUTF8CString(json.c_str());
            auto* ctx = new ContentCompileCtx {
                engine,
                engine->content_compile_alive,
                json,
                ++engine->content_compile_generation};
            engine->compiling_blocker_json = json;
            engine->content_compile_inflight = 1;
            store_compile(
                static_cast<WKUserContentExtensionStoreRef>(engine->content_store),
                ident,
                rules,
                ctx,
                &on_content_extension_compiled);
            if (ident)
                WKRelease(ident);
            if (rules)
                WKRelease(rules);
            return;
        }
    }
#endif
    using FilterCreateFn = WKUserContentFilterRef (*)(WKStringRef, WKStringRef);
    auto filter_create =
        reinterpret_cast<FilterCreateFn>(GetProcAddress(webkit, "WKUserContentFilterCreate"));
    if (!filter_create || json == "[]")
        return;
    WKStringRef name = WKStringCreateWithUTF8CString("gork-shield");
    WKStringRef rules = WKStringCreateWithUTF8CString(json.c_str());
    WKUserContentFilterRef filter = filter_create(name, rules);
    adopt_compiled_filter(engine, filter, json);
    if (!engine->private_mode && filter)
        publish_shared_filter(filter, json);
    if (filter)
        WKRelease(filter);
    if (name)
        WKRelease(name);
    if (rules)
        WKRelease(rules);
}

static void apply_user_content_filter(GorkEngine* engine, EngineView* view)
{
    if (!engine || !view || !view->wk_ucc)
        return;
    auto ucc = static_cast<WKUserContentControllerRef>(view->wk_ucc);
    WKUserContentControllerRemoveAllUserContentFilters(ucc);
    const int mode = engine->adblock_runtime.view_mode(view->hwnd);
    if (mode == 0 || !engine->compiled_filter)
        return;
    WKUserContentControllerAddUserContentFilter(
        ucc, static_cast<WKUserContentFilterRef>(engine->compiled_filter));
}

static void apply_cosmetic_script(EngineView* view, const std::string& script)
{
    if (!view || !view->wk_ucc)
        return;
    auto ucc = static_cast<WKUserContentControllerRef>(view->wk_ucc);
    using RemoveFn = void (*)(WKUserContentControllerRef);
    using AddFn = void (*)(WKUserContentControllerRef, WKUserScriptRef);
    HMODULE webkit = webkit_module();
    if (!webkit)
        return;
    auto remove_all =
        reinterpret_cast<RemoveFn>(GetProcAddress(webkit, "WKUserContentControllerRemoveAllUserScripts"));
    if (remove_all)
        remove_all(ucc);
    if (script.empty())
        return;
    auto add_script =
        reinterpret_cast<AddFn>(GetProcAddress(webkit, "WKUserContentControllerAddUserScript"));
    if (!add_script)
        return;
    WKStringRef source = WKStringCreateWithUTF8CString(script.c_str());
    WKUserScriptRef user_script = nullptr;
#if defined(GORK_HAS_WK_USER_SCRIPT)
    // Pinned WebKit2 C API: (source, injectionTime, forMainFrameOnly).
    user_script = WKUserScriptCreateWithSource(source, kWKInjectAtDocumentStart, false);
#else
    using CreateFn = WKUserScriptRef (*)(WKStringRef, _WKUserScriptInjectionTime, bool);
    auto create_script =
        reinterpret_cast<CreateFn>(GetProcAddress(webkit, "WKUserScriptCreateWithSource"));
    if (create_script)
        user_script = create_script(source, kWKInjectAtDocumentStart, false);
#endif
    if (user_script) {
        add_script(ucc, user_script);
        WKRelease(user_script);
    }
    if (source)
        WKRelease(source);
}
#endif

void engine_apply_adblock_to_view(GorkEngine* engine, GorkHwnd view)
{
    if (!engine || !view)
        return;
#if defined(_WIN32) && defined(GORK_HAS_WK_USER_CONTENT)
    EngineView snapshot;
    std::string script;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
            return;
        snapshot = it->second;
        script = engine->adblock_runtime.view_cosmetic_script(view);
    }
    apply_user_content_filter(engine, &snapshot);
    apply_cosmetic_script(&snapshot, script);
#else
    (void)engine;
    (void)view;
#endif
}

void engine_apply_adblock_all_views(GorkEngine* engine)
{
    if (!engine)
        return;
#if defined(_WIN32) && defined(GORK_HAS_WK_USER_CONTENT)
    compile_content_blocker(engine);
#endif
    std::vector<GorkHwnd> views;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        for (const auto& entry : engine->views)
            views.push_back(entry.second.hwnd);
    }
    for (GorkHwnd view : views)
        engine_apply_adblock_to_view(engine, view);
}
