#pragma once

#include <string>

namespace gork {

enum class ShareCrashReports { Never };

struct BrowserSettings {
    std::string search_template = "https://kagi.com/search?q=%s";
    bool auto_update_content_blockers = false;
    ShareCrashReports share_crash_reports = ShareCrashReports::Never;
    bool kagi_suggestions_enabled = false;
    bool telemetry_enabled = false;
    std::string feedback_webhook_url;
    std::string feedback_webhook_token;

    bool privacy_defaults_hold() const;
};

}  // namespace gork
