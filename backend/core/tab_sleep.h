#pragma once

#include <cstdint>
#include <string>
#include <unordered_map>
#include <vector>

namespace gork {

enum class SleepState { Awake, Idle, Sleeping };

struct SleepingTabSnapshot {
    std::string url;
    std::string title;
    std::vector<uint8_t> favicon_png;
    double scroll_x = 0;
    double scroll_y = 0;
};

struct TabSleepRecord {
    SleepState state = SleepState::Awake;
    uint32_t idle_ms = 0;
    SleepingTabSnapshot snapshot;
};

class TabSleepController {
public:
    explicit TabSleepController(uint32_t idle_threshold_ms = 300000);

    void set_idle_threshold_ms(uint32_t idle_threshold_ms) { idle_threshold_ms_ = idle_threshold_ms; }

    void on_focus(uint64_t tab_id);
    void on_blur(uint64_t tab_id);
    void on_close(uint64_t tab_id);
    void tick(uint32_t elapsed_ms);

    void preserve(uint64_t tab_id, SleepingTabSnapshot snapshot);
    const SleepingTabSnapshot* snapshot(uint64_t tab_id) const;
    SleepState state(uint64_t tab_id) const;
    bool should_unload(uint64_t tab_id) const;
    std::vector<uint64_t> sleeping_tabs() const;

private:
    uint32_t idle_threshold_ms_;
    std::unordered_map<uint64_t, TabSleepRecord> tabs_;
};

}  // namespace gork
