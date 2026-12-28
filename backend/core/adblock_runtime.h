#pragma once

#include <string>
#include <unordered_map>
#include <vector>

namespace gork {

struct ViewAdblockState {
    int shield_mode = 1;
    unsigned blocked_count = 0;
    std::vector<std::string> blocked_domains;
    std::string cosmetic_css;
    std::string cosmetic_script;
};

class AdblockRuntime {
public:
    void set_shield_mode(int mode);
    int shield_mode() const { return shield_mode_; }

    void set_content_blocker_json(const char* json);
    const std::string& content_blocker_json() const { return content_blocker_json_; }

    void set_view_state(void* view, int mode, const char* cosmetic_css, const char* cosmetic_script);
    void clear_view(void* view);
    void reset_view_stats(void* view);
    void note_blocked(void* view, const char* url);

    int view_mode(void* view) const;
    unsigned view_blocked_count(void* view) const;
    std::string view_blocked_domains(void* view) const;
    std::string view_cosmetic_script(void* view) const;

    std::string rewrite_url(const char* url) const;
    std::string rewrite_url_for_view(void* view, const char* url) const;
    bool view_enabled(void* view) const;
    static std::string strip_tracking_params(const std::string& url);
    static std::string unwrap_bounce_tracker(const std::string& url);

private:
    int shield_mode_ = 1;
    std::string content_blocker_json_ = "[]";
    std::unordered_map<void*, ViewAdblockState> views_;
};

}  // namespace gork
