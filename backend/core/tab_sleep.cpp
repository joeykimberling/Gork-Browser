#include "tab_sleep.h"

namespace gork {

TabSleepController::TabSleepController(uint32_t idle_threshold_ms)
    : idle_threshold_ms_(idle_threshold_ms)
{
}

void TabSleepController::on_focus(uint64_t tab_id)
{
    auto& rec = tabs_[tab_id];
    rec.state = SleepState::Awake;
    rec.idle_ms = 0;
}

void TabSleepController::on_blur(uint64_t tab_id)
{
    auto& rec = tabs_[tab_id];
    if (rec.state == SleepState::Awake) {
        rec.state = SleepState::Idle;
        rec.idle_ms = 0;
    }
}

void TabSleepController::on_close(uint64_t tab_id)
{
    tabs_.erase(tab_id);
}

void TabSleepController::tick(uint32_t elapsed_ms)
{
    for (auto& [id, rec] : tabs_) {
        (void)id;
        if (rec.state != SleepState::Idle)
            continue;
        rec.idle_ms += elapsed_ms;
        if (rec.idle_ms >= idle_threshold_ms_)
            rec.state = SleepState::Sleeping;
    }
}

void TabSleepController::preserve(uint64_t tab_id, SleepingTabSnapshot snapshot)
{
    tabs_[tab_id].snapshot = std::move(snapshot);
}

const SleepingTabSnapshot* TabSleepController::snapshot(uint64_t tab_id) const
{
    auto it = tabs_.find(tab_id);
    if (it == tabs_.end())
        return nullptr;
    return &it->second.snapshot;
}

SleepState TabSleepController::state(uint64_t tab_id) const
{
    auto it = tabs_.find(tab_id);
    if (it == tabs_.end())
        return SleepState::Awake;
    return it->second.state;
}

bool TabSleepController::should_unload(uint64_t tab_id) const
{
    return state(tab_id) == SleepState::Sleeping;
}

std::vector<uint64_t> TabSleepController::sleeping_tabs() const
{
    std::vector<uint64_t> ids;
    for (const auto& [id, rec] : tabs_) {
        if (rec.state == SleepState::Sleeping)
            ids.push_back(id);
    }
    return ids;
}

}  // namespace gork
