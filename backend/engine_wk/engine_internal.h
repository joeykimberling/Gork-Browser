#pragma once

#include "gork_engine.h"

#include <string>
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
#if !defined(GORK_USE_STUB_WEBKIT)
    void* wk_view = nullptr;
    void* wk_page = nullptr;
#endif
};

struct GorkEngine {
    std::string user_data_dir;
    std::unordered_map<void*, EngineView> views;
};

GorkHwnd engine_create_native_view(GorkEngine* engine, GorkHwnd parent, const char* url, const GorkViewCallbacks* callbacks);
void engine_destroy_native_view(GorkEngine* engine, GorkHwnd view);
void engine_resize_native_view(GorkEngine* engine, GorkHwnd view, GorkViewRect rect);
int engine_load_native_url(GorkEngine* engine, GorkHwnd view, const char* url);
void engine_go_back_native_view(GorkEngine* engine, GorkHwnd view);
void engine_go_forward_native_view(GorkEngine* engine, GorkHwnd view);
void engine_stop_native_view(GorkEngine* engine, GorkHwnd view);
void engine_sleep_native_view(GorkEngine* engine, GorkHwnd view);
GorkHwnd engine_wake_native_view(GorkEngine* engine, GorkHwnd view);
int engine_view_is_loading(GorkEngine* engine, GorkHwnd view);
const char* engine_webkit_version_string(void);
