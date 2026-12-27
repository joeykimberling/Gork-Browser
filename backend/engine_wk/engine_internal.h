#pragma once

#include "adblock.h"
#include "gork_engine.h"

#include <atomic>
#include <chrono>
#include <condition_variable>
#include <memory>
#include <mutex>
#include <string>
#include <thread>
#include <unordered_map>
#include <vector>

struct EngineView {
    GorkHwnd hwnd = nullptr;
    GorkHwnd parent = nullptr;
    std::string url;
    std::string title;
    std::vector<uint8_t> favicon_png;
    double scroll_x = 0;
    double scroll_y = 0;
    bool sleeping = false;
    bool loading = false;
    uint64_t load_generation = 0;
    std::vector<std::string> history;
    size_t history_index = 0;
    GorkViewCallbacks callbacks {};
    int last_reload_bypass_cache = -1;
    int callback_inflight = 0;
    bool destroying = false;
    double zoom = 1.0;
    unsigned find_matches = 0;
    unsigned find_active = 0;
#if !defined(GORK_USE_STUB_WEBKIT)
    void* wk_view = nullptr;
    void* wk_page = nullptr;
#endif
};

#if !defined(GORK_USE_STUB_WEBKIT)
struct MemoryCacheGate {
    std::atomic<bool> destroying{false};
    std::atomic<int> pending{0};
};

struct EngineWebKitShared {
    void* context = nullptr;
    void* data_store = nullptr;
    void* preferences = nullptr;
    std::shared_ptr<MemoryCacheGate> cache_gate;
};
#endif

struct StubPendingLoad {
    GorkHwnd view = nullptr;
    uint64_t generation = 0;
    std::chrono::steady_clock::time_point due {};
};

typedef void (*GorkFindCountFn)(void* user, unsigned count);

struct GorkEngine {
    std::string user_data_dir;
    GorkFindCountFn find_count_cb = nullptr;
    void* find_count_user = nullptr;
    gork::DomainBlocker adblock;
    std::unordered_map<void*, EngineView> views;
    std::mutex stub_mu;
    std::condition_variable stub_cv;
    std::thread stub_worker;
    bool stub_worker_stop = false;
    std::vector<StubPendingLoad> stub_pending;
#if !defined(GORK_USE_STUB_WEBKIT)
    EngineWebKitShared webkit;
#endif
};

GorkHwnd engine_create_native_view(GorkEngine* engine, GorkHwnd parent, const char* url, const GorkViewCallbacks* callbacks);
void engine_destroy_native_view(GorkEngine* engine, GorkHwnd view);
void engine_resize_native_view(GorkEngine* engine, GorkHwnd view, GorkViewRect rect);
int engine_load_native_url(GorkEngine* engine, GorkHwnd view, const char* url);
void engine_reload_native_view(GorkEngine* engine, GorkHwnd view, int bypass_cache);
int engine_last_reload_bypass_cache(GorkEngine* engine, GorkHwnd view);
int engine_extract_page_context(GorkEngine* engine, GorkHwnd view, uint32_t max_chars, char* out_buf, uint32_t out_buf_len);
void engine_present_native_view(GorkEngine* engine, GorkHwnd view);
int engine_set_page_zoom(GorkEngine* engine, GorkHwnd view, double zoom);
double engine_get_page_zoom(GorkEngine* engine, GorkHwnd view);
int engine_find_in_page(GorkEngine* engine, GorkHwnd view, const char* query, int forward, int match_case);
unsigned engine_find_match_count(GorkEngine* engine, GorkHwnd view);
void engine_hide_find_ui(GorkEngine* engine, GorkHwnd view);
void engine_set_find_count_callback(GorkEngine* engine, GorkFindCountFn callback, void* user);
void engine_notify_find_count(GorkEngine* engine, unsigned count);
int engine_autofill_credentials(GorkEngine* engine, GorkHwnd view, const char* username_utf8, const char* password_utf8, const char* expected_origin_utf8);
void engine_go_back_native_view(GorkEngine* engine, GorkHwnd view);
void engine_go_forward_native_view(GorkEngine* engine, GorkHwnd view);
void engine_stop_native_view(GorkEngine* engine, GorkHwnd view);
void engine_sleep_native_view(GorkEngine* engine, GorkHwnd view);
GorkHwnd engine_wake_native_view(GorkEngine* engine, GorkHwnd view);
int engine_view_is_loading(GorkEngine* engine, GorkHwnd view);
void engine_prepare_destroy(GorkEngine* engine);
void engine_release_shared(GorkEngine* engine);
void engine_trim_memory(GorkEngine* engine);
const char* engine_webkit_version_string(void);
