#pragma once

#include "adblock.h"
#include "adblock_runtime.h"
#include "gork_engine.h"

#include <atomic>
#include <chrono>
#include <condition_variable>
#include <memory>
#include <mutex>
#include <string>
#include <thread>
#include <unordered_map>
#include <unordered_set>
#include <vector>

struct EngineView {
    GorkHwnd hwnd = nullptr;
    GorkHwnd web_hwnd = nullptr;
    GorkHwnd parent = nullptr;
    bool muted = false;
    bool audible = false;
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
    std::string container_id = "personal";
    bool private_mode = false;
#if !defined(GORK_USE_STUB_WEBKIT)
    void* wk_view = nullptr;
    void* wk_page = nullptr;
    void* wk_ucc = nullptr;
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
    void* private_store = nullptr;
    std::unordered_map<std::string, void*> container_stores;
    std::shared_ptr<MemoryCacheGate> cache_gate;
};
#endif

struct StubPendingLoad {
    GorkHwnd view = nullptr;
    uint64_t generation = 0;
    std::chrono::steady_clock::time_point due {};
};

struct GorkEngine {
    std::string user_data_dir;
    int qa_mode = 0;
    GorkEngineGlanceFn glance_cb = nullptr;
    void* glance_user = nullptr;
    GorkEngineDownloadFn download_cb = nullptr;
    void* download_user = nullptr;
    GorkEngineMediaFn media_cb = nullptr;
    void* media_user = nullptr;
    uint64_t next_download_id = 1;
    GorkFindCountFn find_count_cb = nullptr;
    void* find_count_user = nullptr;
    unsigned find_generation = 0;
    int private_mode = 0;
    int login_capture_enabled = 1;
    int https_first = 1;
    int block_third_party_cookies = 1;
    int block_popups = 1;
    GorkEngineSecurityFn security_cb = nullptr;
    void* security_user = nullptr;
    uint64_t next_security_id = 1;
    std::unordered_set<std::string> http_bypass_hosts;
    struct PendingPermissionRequest {
        GorkHwnd view = nullptr;
        int kind = 0;
        void* request = nullptr;
    };
    std::unordered_map<uint64_t, PendingPermissionRequest> pending_permissions;
    struct PendingClientCertRequest {
        GorkHwnd view = nullptr;
        void* listener = nullptr;
        std::string host;
        std::string ca_issuers;
        bool completed = false;
        bool accepted = false;
        std::string thumbprint;
    };
    std::unordered_map<uint64_t, PendingClientCertRequest> pending_client_certs;
    int client_cert_mtls_available = 0;
    GorkEngineJsResultFn js_result_cb = nullptr;
    void* js_result_user = nullptr;
    GorkEngineScriptMessageFn script_message_cb = nullptr;
    void* script_message_user = nullptr;
    gork::DomainBlocker adblock;
    gork::AdblockRuntime adblock_runtime;
    std::unordered_map<void*, EngineView> views;
    std::mutex stub_mu;
    std::condition_variable stub_cv;
    std::thread stub_worker;
    bool stub_worker_stop = false;
    std::vector<StubPendingLoad> stub_pending;
#if !defined(GORK_USE_STUB_WEBKIT)
    EngineWebKitShared webkit;
    void* content_store = nullptr;
    void* compiled_filter = nullptr;
    int content_compile_inflight = 0;
    int content_compile_pending = 0;
    uint64_t content_compile_generation = 0;
    std::string compiled_blocker_json;
    std::string compiling_blocker_json;
    std::shared_ptr<std::atomic<bool>> content_compile_alive;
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
void engine_notify_find_count(GorkEngine* engine, unsigned count, unsigned generation);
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
void engine_set_glance_callback(GorkEngine* engine, GorkEngineGlanceFn callback, void* user);
void engine_set_download_callback(GorkEngine* engine, GorkEngineDownloadFn callback, void* user);
void engine_set_media_callback(GorkEngine* engine, GorkEngineMediaFn callback, void* user);
void engine_set_qa_mode(GorkEngine* engine, int qa_mode);
int engine_cancel_download(GorkEngine* engine, uint64_t download_id);
int engine_set_view_muted(GorkEngine* engine, GorkHwnd view, int muted);
int engine_view_is_muted(GorkEngine* engine, GorkHwnd view);
int engine_view_is_audible(GorkEngine* engine, GorkHwnd view);
int engine_media_play_pause(GorkEngine* engine, GorkHwnd view);
int engine_refresh_media_state(GorkEngine* engine, GorkHwnd view);
GorkHwnd engine_create_native_view_ex(
    GorkEngine* engine,
    GorkHwnd parent,
    const char* url,
    const GorkViewCallbacks* callbacks,
    const char* container_id,
    int private_mode);
void engine_set_private_mode(GorkEngine* engine, int private_mode);
int engine_evaluate_javascript_async(
    GorkEngine* engine,
    GorkHwnd view,
    const char* script_utf8,
    GorkEngineJsResultFn callback,
    void* user);
void engine_set_script_message_callback(
    GorkEngine* engine,
    GorkEngineScriptMessageFn callback,
    void* user);
void engine_set_login_capture_enabled(GorkEngine* engine, int enabled);
int engine_autofill_totp(
    GorkEngine* engine,
    GorkHwnd view,
    const char* code_utf8,
    const char* expected_origin_utf8);
void engine_set_security_callback(GorkEngine* engine, GorkEngineSecurityFn callback, void* user);
void engine_set_security_flags(
    GorkEngine* engine,
    int https_first,
    int block_third_party_cookies,
    int block_popups);
int engine_security_respond(
    GorkEngine* engine,
    uint64_t request_id,
    int decision,
    const char* extra_utf8);
int engine_load_native_html(
    GorkEngine* engine,
    GorkHwnd view,
    const char* html_utf8,
    const char* base_url_utf8);
void engine_allow_http_host(GorkEngine* engine, const char* host_utf8);
void engine_clear_http_hosts(GorkEngine* engine);
int engine_client_certificate_mtls_available(GorkEngine* engine);
void engine_apply_adblock_to_view(GorkEngine* engine, GorkHwnd view);
void engine_apply_adblock_all_views(GorkEngine* engine);
