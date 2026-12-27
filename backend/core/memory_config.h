#pragma once

#include <cstdint>

namespace gork {

struct WebKitMemoryConfig {
    uint32_t memory_cache_capacity_bytes = 32u * 1024u * 1024u;
    uint32_t page_cache_capacity = 0;
    bool page_cache_enabled = false;
    bool release_process_on_tab_close = true;
    bool discard_when_backgrounded = true;
    bool use_document_viewer_cache_model = true;
    bool prewarm_processes = false;
    bool idle_trim_enabled = true;

    static WebKitMemoryConfig defaults();
};

}  // namespace gork
