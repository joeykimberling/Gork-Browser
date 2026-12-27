#include "adblock.h"
#include "crash_dump.h"
#include "memory_config.h"
#include "profile_store.h"
#include "settings.h"
#include "tab_sleep.h"

#include <filesystem>
#include <iostream>
#include <string>

namespace {

int g_fails = 0;

void expect(bool cond, const char* msg)
{
    if (!cond) {
        std::cerr << "FAIL: " << msg << "\n";
        ++g_fails;
    }
}

}  // namespace

int main()
{
    gork::BrowserSettings settings;
    expect(settings.privacy_defaults_hold(), "privacy defaults");
    expect(settings.search_template == "https://kagi.com/search?q=%s", "kagi default search");
    expect(!settings.auto_update_content_blockers, "content blockers do not auto-update");
    expect(!settings.telemetry_enabled, "telemetry disabled");

    gork::TabSleepController sleep(1000);
    sleep.on_focus(1);
    sleep.on_blur(1);
    sleep.tick(999);
    expect(!sleep.should_unload(1), "tab stays awake before threshold");
    sleep.tick(1);
    expect(sleep.should_unload(1), "tab sleeps after idle threshold");

    gork::SleepingTabSnapshot snap;
    snap.url = "https://example.com";
    snap.title = "Example";
    snap.favicon_png = { 9, 8, 7 };
    snap.scroll_y = 240;
    sleep.preserve(1, snap);
    const auto* kept = sleep.snapshot(1);
    expect(kept && kept->url == "https://example.com", "sleep preserves url");
    expect(kept && kept->title == "Example", "sleep preserves title");
    expect(kept && kept->favicon_png.size() == 3, "sleep preserves favicon");
    expect(kept && kept->scroll_y == 240, "sleep preserves scroll");

    sleep.on_focus(1);
    expect(sleep.state(1) == gork::SleepState::Awake, "focus wakes tab");

    auto memory = gork::WebKitMemoryConfig::defaults();
    expect(memory.memory_cache_capacity_bytes > 0, "memory cache cap");
    expect(memory.memory_cache_capacity_bytes <= 32u * 1024u * 1024u, "memory cache stays bounded");
    expect(!memory.page_cache_enabled, "back-forward page cache disabled by default");
    expect(memory.page_cache_capacity == 0, "page cache capacity is zero");
    expect(memory.use_document_viewer_cache_model, "document viewer cache model");
    expect(!memory.prewarm_processes, "process prewarm disabled");
    expect(memory.idle_trim_enabled, "idle memory trim enabled");
    expect(memory.release_process_on_tab_close, "release process on tab close");

    gork::ProfileStore store("gork-test-profile");
    store.record_visit("https://kagi.com", "Kagi");
    store.add_bookmark("https://kagi.com", "Kagi");
    expect(store.default_profile().history.size() == 1, "history records locally");
    expect(store.default_profile().bookmarks.size() == 1, "bookmark stored locally");
    expect(store.default_profile().settings.privacy_defaults_hold(), "profile settings defaults");

    const auto dump_dir = std::filesystem::temp_directory_path() / "gork-dump-test";
    std::string error;
    expect(gork::write_minidump(dump_dir.string(), true, &error), "qa minidump writes locally");
    expect(std::filesystem::exists(dump_dir / "gork-crash.dmp"), "dump file exists");

    gork::DomainBlocker blocker;
    blocker.set_domains_from_text("||doubleclick.net^\n0.0.0.0 ads.example\n");
    expect(blocker.url_is_blocked("https://ads.doubleclick.net/x"), "core matcher blocks subdomain");
    expect(!blocker.url_is_blocked("https://notdoubleclick.net/x"), "core matcher allows lookalike");
    blocker.set_enabled(false);
    expect(!blocker.url_is_blocked("https://ads.doubleclick.net/x"), "core matcher respects toggle");

    if (g_fails) {
        std::cerr << g_fails << " checks failed\n";
        return 1;
    }
    std::cout << "gork_core_tests passed\n";
    return 0;
}
