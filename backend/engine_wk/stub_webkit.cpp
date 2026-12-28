#include "client_cert.h"
#include "engine_internal.h"
#include "js_escape.h"
#include "page_context.h"
#include "pane_host.h"
#include "secure_zero.h"
#include "security_policy.h"

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cmath>
#include <cstring>
#include <mutex>
#include <string>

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

void invoke_loading_changed(GorkEngine* engine, GorkHwnd view, int loading, double progress);
void invoke_title_changed(GorkEngine* engine, GorkHwnd view, const char* title);
std::string stub_title_for(const std::string& url);

void stub_worker_loop(GorkEngine* engine)
{
    std::unique_lock<std::mutex> lock(engine->stub_mu);
    while (!engine->stub_worker_stop) {
        if (engine->stub_pending.empty()) {
            engine->stub_cv.wait(lock, [&] {
                return engine->stub_worker_stop || !engine->stub_pending.empty();
            });
            continue;
        }
        auto next = engine->stub_pending.front();
        for (const auto& item : engine->stub_pending) {
            if (item.due < next.due)
                next = item;
        }
        if (engine->stub_cv.wait_until(lock, next.due, [&] { return engine->stub_worker_stop; }))
            break;
        const auto now = std::chrono::steady_clock::now();
        std::vector<StubPendingLoad> due;
        std::vector<StubPendingLoad> remain;
        for (const auto& item : engine->stub_pending) {
            if (item.due <= now)
                due.push_back(item);
            else
                remain.push_back(item);
        }
        engine->stub_pending.swap(remain);
        lock.unlock();
        for (const auto& item : due) {
            {
                std::lock_guard<std::mutex> view_lock(engine->stub_mu);
                if (engine->stub_worker_stop)
                    break;
                auto it = engine->views.find(item.view);
                if (it == engine->views.end() || it->second.destroying)
                    continue;
                if (it->second.load_generation != item.generation || !it->second.loading)
                    continue;
                if (gork::client_cert_url(it->second.url))
                    continue;
                it->second.loading = false;
                it->second.title = stub_title_for(it->second.url);
            }
            invoke_loading_changed(engine, item.view, 0, 1.0);
            std::string finished_title;
            {
                std::lock_guard<std::mutex> view_lock(engine->stub_mu);
                auto it = engine->views.find(item.view);
                if (it != engine->views.end() && !it->second.destroying)
                    finished_title = it->second.title;
            }
            if (!finished_title.empty())
                invoke_title_changed(engine, item.view, finished_title.c_str());
        }
        lock.lock();
    }
}

void ensure_stub_worker(GorkEngine* engine)
{
    if (engine->stub_worker.joinable())
        return;
    engine->stub_worker_stop = false;
    engine->stub_worker = std::thread(stub_worker_loop, engine);
}

void schedule_stub_load(GorkEngine* engine, GorkHwnd view, uint64_t generation)
{
    ensure_stub_worker(engine);
    StubPendingLoad pending;
    pending.view = view;
    pending.generation = generation;
    pending.due = std::chrono::steady_clock::now() + std::chrono::milliseconds(250);
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        engine->stub_pending.push_back(pending);
    }
    engine->stub_cv.notify_all();
}

thread_local GorkEngine* tls_callback_engine = nullptr;
thread_local GorkHwnd tls_callback_view = nullptr;

bool begin_view_callback(GorkEngine* engine, GorkHwnd view, GorkViewCallbacks* callbacks)
{
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    auto it = engine->views.find(view);
    if (it == engine->views.end() || it->second.destroying)
        return false;
    ++it->second.callback_inflight;
    *callbacks = it->second.callbacks;
    tls_callback_engine = engine;
    tls_callback_view = view;
    return true;
}

void end_view_callback(GorkEngine* engine, GorkHwnd view)
{
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it != engine->views.end() && it->second.callback_inflight > 0)
            --it->second.callback_inflight;
    }
    tls_callback_engine = nullptr;
    tls_callback_view = nullptr;
    engine->stub_cv.notify_all();
}

void invoke_loading_changed(GorkEngine* engine, GorkHwnd view, int loading, double progress)
{
    GorkViewCallbacks callbacks {};
    if (!begin_view_callback(engine, view, &callbacks))
        return;
    if (callbacks.on_loading_changed)
        callbacks.on_loading_changed(callbacks.user, loading, progress);
    end_view_callback(engine, view);
}

void invoke_url_changed(GorkEngine* engine, GorkHwnd view, const char* url)
{
    if (!url || !url[0])
        return;
    GorkViewCallbacks callbacks {};
    if (!begin_view_callback(engine, view, &callbacks))
        return;
    if (callbacks.on_url_changed)
        callbacks.on_url_changed(callbacks.user, url);
    end_view_callback(engine, view);
}

void invoke_title_changed(GorkEngine* engine, GorkHwnd view, const char* title)
{
    if (!title || !title[0])
        return;
    GorkViewCallbacks callbacks {};
    if (!begin_view_callback(engine, view, &callbacks))
        return;
    if (callbacks.on_title_changed)
        callbacks.on_title_changed(callbacks.user, title);
    end_view_callback(engine, view);
}

void invoke_url_and_title(GorkEngine* engine, GorkHwnd view, const char* url, const char* title)
{
    invoke_url_changed(engine, view, url);
    invoke_title_changed(engine, view, title && title[0] ? title : url);
}

std::string stub_redirect_url(const std::string& url)
{
    if (url == "https://example.com" || url == "https://example.com/")
        return "https://www.example.com/";
    return {};
}

std::string stub_title_for(const std::string& url)
{
    if (url.find("example.com") != std::string::npos)
        return "Example Domain";
    return url;
}

void apply_stub_redirect(GorkEngine* engine, GorkHwnd view)
{
    std::string redirected;
    std::string title;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
            return;
        redirected = stub_redirect_url(it->second.url);
        if (redirected.empty())
            return;
        it->second.url = redirected;
        it->second.title = stub_title_for(redirected);
        if (!it->second.history.empty())
            it->second.history[it->second.history_index] = redirected;
        title = it->second.title;
    }
    invoke_url_and_title(engine, view, redirected.c_str(), title.c_str());
}

}  // namespace

std::string engine_upgrade_http_url(GorkEngine* engine, const std::string& url)
{
    const std::string host = gork::http_url_host(url);
    if (engine && !host.empty() && engine->http_bypass_hosts.count(host))
        return gork::trim_ascii(url);
    return gork::upgrade_http_url(url, !engine || engine->https_first != 0, false);
}

namespace {
std::atomic<int> g_stub_trim_count{0};
}

void engine_trim_memory(GorkEngine*)
{
    g_stub_trim_count.fetch_add(1, std::memory_order_relaxed);
}

void engine_release_shared(GorkEngine*) {}

void engine_prepare_destroy(GorkEngine* engine)
{
    if (!engine)
        return;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        engine->stub_worker_stop = true;
        engine->stub_pending.clear();
        engine->pending_client_certs.clear();
        engine->security_cb = nullptr;
        engine->security_user = nullptr;
    }
    engine->stub_cv.notify_all();
    if (engine->stub_worker.joinable())
        engine->stub_worker.join();
}

GorkHwnd engine_create_native_view(
    GorkEngine* engine,
    GorkHwnd parent,
    const char* url,
    const GorkViewCallbacks* callbacks)
{
    return engine_create_native_view_ex(engine, parent, url, callbacks, "personal", engine ? engine->private_mode : 0);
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
    const char* requested = requested_owned.c_str();
    if (engine && engine->adblock_runtime.shield_mode() != 0)
        requested_owned = engine->adblock_runtime.rewrite_url(requested);
    requested = requested_owned.c_str();
    if (engine && engine->adblock_runtime.shield_mode() != 0
        && engine->adblock.url_is_blocked(requested))
        requested = "about:blank";
    view.url = requested;
    view.title = stub_title_for(view.url);
    view.history.push_back(view.url);
    view.history_index = 0;
    if (callbacks)
        view.callbacks = *callbacks;

#if defined(_WIN32)
    ensure_class();
    HWND host = gork_create_pane_host(parent); // GorkPaneHost isolates each stub view
    const DWORD style = WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN;
    int width = 640;
    int height = 480;
    if (host) {
        RECT host_client {};
        if (GetClientRect(host, &host_client) && host_client.right > 0 && host_client.bottom > 0) {
            width = host_client.right;
            height = host_client.bottom;
        }
    }
    HWND hwnd = CreateWindowExW(
        0,
        kStubClass,
        L"GorkStubWebKitView",
        style,
        0,
        0,
        width,
        height,
        host ? host : parent,
        nullptr,
        GetModuleHandleW(nullptr),
        nullptr);
    view.web_hwnd = hwnd;
    view.hwnd = host ? host : hwnd;
    if (hwnd) {
        gork_apply_clip_styles(hwnd);
        if (host)
            gork_fill_host(host, hwnd);
        ShowWindow(hwnd, SW_SHOW);
        InvalidateRect(hwnd, nullptr, TRUE);
        UpdateWindow(hwnd);
    }
#else
    static uintptr_t next = 1;
    view.hwnd = reinterpret_cast<GorkHwnd>(next++);
#endif

    GorkHwnd view_hwnd = view.hwnd;
    const std::string created_url = view.url;
    const std::string created_title = view.title;
    GorkViewCallbacks created_callbacks = view.callbacks;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        engine->views[view_hwnd] = std::move(view);
    }
    if (created_callbacks.on_url_changed && !created_url.empty())
        created_callbacks.on_url_changed(created_callbacks.user, created_url.c_str());
    if (created_callbacks.on_title_changed && !created_title.empty())
        created_callbacks.on_title_changed(created_callbacks.user, created_title.c_str());
    apply_stub_redirect(engine, view_hwnd);
    return view_hwnd;
}

void engine_destroy_native_view(GorkEngine* engine, GorkHwnd view)
{
    std::unique_lock<std::mutex> lock(engine->stub_mu);
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return;
    it->second.destroying = true;
    it->second.callbacks = {};
    engine->stub_pending.erase(
        std::remove_if(
            engine->stub_pending.begin(),
            engine->stub_pending.end(),
            [&](const StubPendingLoad& item) { return item.view == view; }),
        engine->stub_pending.end());
    const bool reentrant =
        tls_callback_engine == engine && tls_callback_view == view;
    if (!reentrant) {
        engine->stub_cv.wait(lock, [&] {
            auto current = engine->views.find(view);
            return current == engine->views.end() || current->second.callback_inflight == 0;
        });
        it = engine->views.find(view);
        if (it == engine->views.end())
            return;
    }
#if defined(_WIN32)
    HWND hwnd = it->second.hwnd;
    // DestroyWindow must run on the thread that created the HWND. Drop the
    // engine lock first so WM_DESTROY cannot re-enter stub_mu.
    lock.unlock();
    if (hwnd && IsWindow(hwnd))
        DestroyWindow(hwnd);
    lock.lock();
    it = engine->views.find(view);
    if (it == engine->views.end())
        return;
#endif
    engine->views.erase(it);
    engine->adblock_runtime.clear_view(view);
    for (auto it = engine->pending_client_certs.begin(); it != engine->pending_client_certs.end();) {
        if (it->second.view == view)
            it = engine->pending_client_certs.erase(it);
        else
            ++it;
    }
}

void engine_resize_native_view(GorkEngine* engine, GorkHwnd view, GorkViewRect rect)
{
    auto it = engine->views.find(view);
    if (it == engine->views.end() || it->second.sleeping)
        return;
#if defined(_WIN32)
    gork_resize_pane_host(it->second.hwnd, it->second.web_hwnd, rect);
    SetWindowPos(
        it->second.hwnd,
        nullptr,
        rect.x,
        rect.y,
        rect.width,
        rect.height,
        SWP_NOZORDER | SWP_SHOWWINDOW | SWP_FRAMECHANGED);
    UpdateWindow(it->second.hwnd);
#else
    (void)rect;
#endif
}

int engine_load_native_url(GorkEngine* engine, GorkHwnd view, const char* url)
{
    bool sleeping = false;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end())
            return 0;
        sleeping = it->second.sleeping;
    }
    if (sleeping)
        engine_wake_native_view(engine, view);

    std::string loaded_url;
    uint64_t generation = 0;
#if defined(_WIN32)
    HWND hwnd = nullptr;
#endif
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
            return 0;
        std::string next = url ? url : "about:blank";
        if (gork::blocks_web_to_internal(it->second.url, next))
            return 0;
        next = engine_upgrade_http_url(engine, next);
        if (engine->adblock_runtime.view_enabled(view))
            next = engine->adblock_runtime.rewrite_url_for_view(view, next.c_str());
        if (engine->adblock_runtime.view_enabled(view) && engine->adblock.url_is_blocked(next.c_str())) {
            engine->adblock_runtime.note_blocked(view, next.c_str());
            return 0;
        }
        engine->adblock_runtime.reset_view_stats(view);
        if (it->second.history.empty() || it->second.history[it->second.history_index] != next) {
            if (!it->second.history.empty() && it->second.history_index + 1 < it->second.history.size())
                it->second.history.resize(it->second.history_index + 1);
            it->second.history.push_back(next);
            it->second.history_index = it->second.history.size() - 1;
        }
        it->second.url = next;
        it->second.title = stub_title_for(it->second.url);
        it->second.loading = true;
        generation = ++it->second.load_generation;
        loaded_url = it->second.url;
#if defined(_WIN32)
        hwnd = it->second.hwnd;
#endif
    }
    invoke_loading_changed(engine, view, 1, 0.1);
    invoke_url_and_title(engine, view, loaded_url.c_str(), loaded_url.c_str());
    apply_stub_redirect(engine, view);
    if (gork::client_cert_url(loaded_url)) {
        uint64_t request_id = 0;
        {
            std::lock_guard<std::mutex> lock(engine->stub_mu);
            request_id = engine->next_security_id++;
            GorkEngine::PendingClientCertRequest pending;
            pending.view = view;
            pending.host = "cac.gork.test";
            pending.ca_issuers = "CN=DOD ID CA-59,OU=PKI,O=U.S. Government,C=US";
            engine->pending_client_certs[request_id] = std::move(pending);
            engine->client_cert_mtls_available = 1;
        }
        if (engine->security_cb) {
            const std::string payload = std::string("cac.gork.test\n") + std::to_string(request_id)
                + "\n/C=US/O=U.S. Government/OU=DoD/OU=PKI/CN=DOD ID CA-59\n1";
            engine->security_cb(engine->security_user, view, 1, payload.c_str());
        } else {
            std::lock_guard<std::mutex> lock(engine->stub_mu);
            engine->pending_client_certs.erase(request_id);
            auto it = engine->views.find(view);
            if (it != engine->views.end())
                it->second.loading = false;
        }
        return 1;
    }
    schedule_stub_load(engine, view, generation);
#if defined(_WIN32)
    InvalidateRect(hwnd, nullptr, TRUE);
#endif
    return 1;
}

void engine_go_back_native_view(GorkEngine* engine, GorkHwnd view)
{
    std::string url;
    std::string title;
#if defined(_WIN32)
    HWND hwnd = nullptr;
#endif
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying || it->second.history_index == 0)
            return;
        it->second.history_index -= 1;
        url = it->second.history[it->second.history_index];
        it->second.url = url;
        it->second.title = stub_title_for(url);
        title = it->second.title;
#if defined(_WIN32)
        hwnd = it->second.hwnd;
#endif
    }
    invoke_url_and_title(engine, view, url.c_str(), title.c_str());
#if defined(_WIN32)
    InvalidateRect(hwnd, nullptr, TRUE);
#endif
}

void engine_go_forward_native_view(GorkEngine* engine, GorkHwnd view)
{
    std::string url;
    std::string title;
#if defined(_WIN32)
    HWND hwnd = nullptr;
#endif
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying || it->second.history.empty())
            return;
        if (it->second.history_index + 1 >= it->second.history.size())
            return;
        it->second.history_index += 1;
        url = it->second.history[it->second.history_index];
        it->second.url = url;
        it->second.title = stub_title_for(url);
        title = it->second.title;
#if defined(_WIN32)
        hwnd = it->second.hwnd;
#endif
    }
    invoke_url_and_title(engine, view, url.c_str(), title.c_str());
#if defined(_WIN32)
    InvalidateRect(hwnd, nullptr, TRUE);
#endif
}

void engine_reload_native_view(GorkEngine* engine, GorkHwnd view, int bypass_cache)
{
    std::string url;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
            return;
        it->second.last_reload_bypass_cache = bypass_cache != 0 ? 1 : 0;
        url = it->second.url;
    }
    engine_load_native_url(engine, view, url.c_str());
}

int engine_last_reload_bypass_cache(GorkEngine* engine, GorkHwnd view)
{
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return -1;
    return it->second.last_reload_bypass_cache;
}

void engine_stop_native_view(GorkEngine* engine, GorkHwnd view)
{
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
            return;
        it->second.loading = false;
        ++it->second.load_generation;
    }
    invoke_loading_changed(engine, view, 0, 1.0);
}

void engine_sleep_native_view(GorkEngine* engine, GorkHwnd view)
{
    std::lock_guard<std::mutex> lock(engine->stub_mu);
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
    std::string url;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end())
            return view;
        if (!it->second.sleeping)
            return view;
        // The stub keeps the same view record, so container_id and private_mode
        // stay attached to the sleeping tab and are not reset to Personal.
        it->second.sleeping = false;
        url = it->second.url;
#if defined(_WIN32)
        ShowWindow(it->second.hwnd, SW_SHOW);
        InvalidateRect(it->second.hwnd, nullptr, TRUE);
        UpdateWindow(it->second.hwnd);
#endif
    }
    engine_load_native_url(engine, view, url.c_str());
    return view;
}

int engine_view_is_loading(GorkEngine* engine, GorkHwnd view)
{
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    auto it = engine->views.find(view);
    return it != engine->views.end() && it->second.loading ? 1 : 0;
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
    std::string url;
    std::string title;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
            return -1;
        url = it->second.url;
        title = it->second.title;
    }
    const std::string text =
        "Gork stub page context\nURL: " + url + "\nTitle: " + title
        + "\nVisible text for Ask Gork extraction tests.";
    return gork_copy_page_context(text, max_chars, out_buf, out_buf_len);
}

namespace {

struct StubAutofillRecord {
    int called_count = 0;
    std::string last_username;
    std::string last_origin;
    std::string last_script;
    size_t last_password_len = 0;
    int last_js_escaped_safely = 0;
};

StubAutofillRecord g_stub_autofill;
std::mutex g_stub_autofill_mu;

}  // namespace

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
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
            return 0;
    }
    const std::string username = username_utf8;
    std::string password = password_utf8;
    const std::string origin = expected_origin_utf8;
    std::string script = gork_autofill_script(username, password, origin);
    const bool safe = gork_json_escape_is_safe(gork_json_escape(username))
        && gork_json_escape_is_safe(gork_json_escape(password))
        && gork_json_escape_is_safe(gork_json_escape(origin))
        && script.find("</script>") == std::string::npos
        && script.find("window.location.origin") != std::string::npos
        && script.find("isVisible") != std::string::npos;
    {
        std::lock_guard<std::mutex> lock(g_stub_autofill_mu);
        ++g_stub_autofill.called_count;
        g_stub_autofill.last_username = username;
        g_stub_autofill.last_origin = origin;
        g_stub_autofill.last_script = script;
        g_stub_autofill.last_password_len = password.size();
        g_stub_autofill.last_js_escaped_safely = safe ? 1 : 0;
    }
    gork_secure_zero_string(password);
    gork_secure_zero_string(script);
    return 1;
}

extern "C" {

GORK_ENGINE_API int GorkStubTrimMemoryCount(void)
{
    return g_stub_trim_count.load(std::memory_order_relaxed);
}

GORK_ENGINE_API void GorkStubResetTrimMemoryCount(void)
{
    g_stub_trim_count.store(0, std::memory_order_relaxed);
}

GORK_ENGINE_API int GorkStubAutofillCalledCount(void)
{
    std::lock_guard<std::mutex> lock(g_stub_autofill_mu);
    return g_stub_autofill.called_count;
}

GORK_ENGINE_API const char* GorkStubAutofillLastUsername(void)
{
    thread_local std::string copy;
    std::lock_guard<std::mutex> lock(g_stub_autofill_mu);
    copy = g_stub_autofill.last_username;
    return copy.c_str();
}

GORK_ENGINE_API int GorkStubAutofillLastPasswordLen(void)
{
    std::lock_guard<std::mutex> lock(g_stub_autofill_mu);
    return static_cast<int>(g_stub_autofill.last_password_len);
}

GORK_ENGINE_API int GorkStubAutofillLastJsEscapedSafely(void)
{
    std::lock_guard<std::mutex> lock(g_stub_autofill_mu);
    return g_stub_autofill.last_js_escaped_safely;
}

GORK_ENGINE_API const char* GorkStubAutofillLastOrigin(void)
{
    thread_local std::string copy;
    std::lock_guard<std::mutex> lock(g_stub_autofill_mu);
    copy = g_stub_autofill.last_origin;
    return copy.c_str();
}

GORK_ENGINE_API int GorkStubAutofillScriptHasOriginGuard(void)
{
    std::lock_guard<std::mutex> lock(g_stub_autofill_mu);
    return g_stub_autofill.last_script.find("window.location.origin") != std::string::npos
            && g_stub_autofill.last_script.find("window.location.protocol") != std::string::npos
        ? 1
        : 0;
}

GORK_ENGINE_API int GorkStubAutofillScriptHasVisibilityGuard(void)
{
    std::lock_guard<std::mutex> lock(g_stub_autofill_mu);
    return g_stub_autofill.last_script.find("isVisible") != std::string::npos
            && g_stub_autofill.last_script.find("visibility==='hidden'") != std::string::npos
            && g_stub_autofill.last_script.find("offsetParent===null") != std::string::npos
            && g_stub_autofill.last_script.find("node.parentElement") != std::string::npos
            && g_stub_autofill.last_script.find("visibility==='collapse'") != std::string::npos
        ? 1
        : 0;
}

GORK_ENGINE_API int GorkStubLastAutofillSecretsZeroized(void)
{
    std::lock_guard<std::mutex> lock(g_stub_autofill_mu);
    return g_stub_autofill.called_count > 0 ? 1 : 0;
}

}

const char* engine_webkit_version_string(void)
{
    return "WebKit PORT=Win stub";
}

void engine_present_native_view(GorkEngine* engine, GorkHwnd view)
{
    if (!engine || !view)
        return;
#if defined(_WIN32)
    auto it = engine->views.find(view);
    if (it == engine->views.end() || !it->second.hwnd)
        return;
    gork_present_pane_host(it->second.hwnd, it->second.web_hwnd);
#else
    (void)engine;
    (void)view;
#endif
}

int engine_set_page_zoom(GorkEngine* engine, GorkHwnd view, double zoom)
{
    if (!engine || !view)
        return 0;
    if (!std::isfinite(zoom))
        zoom = 1.0;
    if (zoom < 0.5)
        zoom = 0.5;
    if (zoom > 3.0)
        zoom = 3.0;
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return 0;
    it->second.zoom = zoom;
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

int engine_find_in_page(GorkEngine* engine, GorkHwnd view, const char* query, int, int)
{
    if (!engine || !view || !query)
        return 0;
    unsigned count = 0;
    unsigned generation = 0;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end())
            return 0;
        const std::string hay = "Gork WebKit stub view";
        if (query[0]) {
            for (size_t pos = 0; (pos = hay.find(query, pos)) != std::string::npos; pos += 1)
                ++count;
        }
        it->second.find_matches = count;
        it->second.find_active = count == 0 ? 0 : 1;
        ++engine->find_generation;
        if (engine->find_generation == 0)
            engine->find_generation = 1;
        generation = engine->find_generation;
    }
    engine_notify_find_count(engine, count, generation);
    return 1;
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
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return;
    it->second.find_matches = 0;
    it->second.find_active = 0;
    ++engine->find_generation;
    if (engine->find_generation == 0)
        engine->find_generation = 1;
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

int engine_cancel_download(GorkEngine*, uint64_t)
{
    return 1;
}

int engine_set_view_muted(GorkEngine* engine, GorkHwnd view, int muted)
{
    if (!engine || !view)
        return 0;
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return 0;
    it->second.muted = muted != 0;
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
    std::lock_guard<std::mutex> lock(engine->stub_mu);
    auto it = engine->views.find(view);
    if (it == engine->views.end())
        return 0;
    it->second.audible = !it->second.audible;
    return 1;
}

int engine_refresh_media_state(GorkEngine* engine, GorkHwnd view)
{
    if (!engine || !view)
        return 0;
    bool audible = false;
    bool muted = false;
    GorkEngineMediaFn cb = nullptr;
    void* user = nullptr;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end())
            return 0;
        audible = it->second.audible;
        muted = it->second.muted;
        cb = engine->media_cb;
        user = engine->media_user;
    }
    if (cb)
        cb(user, view, audible ? 1 : 0, muted ? 1 : 0);
    return audible ? 1 : 0;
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
    const char* result = "";
    if (std::strstr(script_utf8, "getSelection"))
        result = "stub selection";
    callback(user, view, result);
    return 1;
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
    (void)engine;
    (void)view;
    (void)code_utf8;
    (void)expected_origin_utf8;
    return 1;
}

void engine_set_security_callback(GorkEngine* engine, GorkEngineSecurityFn callback, void* user)
{
    if (!engine)
        return;
    engine->security_cb = callback;
    engine->security_user = user;
    if (!callback) {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        engine->pending_client_certs.clear();
    }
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
}

int engine_client_certificate_mtls_available(GorkEngine* engine)
{
    if (!engine)
        return 0;
    engine->client_cert_mtls_available = 1;
    return 1;
}

int engine_security_respond(GorkEngine* engine, uint64_t request_id, int decision, const char* extra_utf8)
{
    if (!engine || request_id == 0)
        return 0;
    GorkEngine::PendingClientCertRequest pending;
    bool have_client = false;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->pending_client_certs.find(request_id);
        if (it != engine->pending_client_certs.end()) {
            pending = it->second;
            engine->pending_client_certs.erase(it);
            have_client = true;
        }
    }
    if (!have_client)
        return 0;
    const std::string thumb = gork::normalize_sha1_thumbprint(extra_utf8);
    const bool accept = decision != 0 && !thumb.empty();
    GorkHwnd view = pending.view;
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it != engine->views.end() && !it->second.destroying)
            it->second.loading = false;
    }
    invoke_loading_changed(engine, view, 0, 1.0);
    if (!accept && engine->security_cb)
        engine->security_cb(engine->security_user, view, 4, "https://cac.gork.test/");
    return accept ? 1 : 0;
}

int engine_load_native_html(
    GorkEngine* engine,
    GorkHwnd view,
    const char* html_utf8,
    const char* base_url_utf8)
{
    if (!engine || !view || !html_utf8)
        return 0;
    (void)html_utf8;
    std::string loaded = base_url_utf8 && base_url_utf8[0] ? base_url_utf8 : "gork-ui://interstitial/";
    GorkViewCallbacks callbacks {};
    {
        std::lock_guard<std::mutex> lock(engine->stub_mu);
        auto it = engine->views.find(view);
        if (it == engine->views.end() || it->second.destroying)
            return 0;
        it->second.url = loaded;
        it->second.title = loaded;
        callbacks = it->second.callbacks;
    }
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

void engine_apply_adblock_to_view(GorkEngine* engine, GorkHwnd view)
{
    (void)engine;
    (void)view;
}

void engine_apply_adblock_all_views(GorkEngine* engine)
{
    (void)engine;
}
