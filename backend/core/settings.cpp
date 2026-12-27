#include "settings.h"

namespace gork {

bool BrowserSettings::privacy_defaults_hold() const
{
    return search_template == "https://kagi.com/search?q=%s"
        && !auto_update_content_blockers
        && share_crash_reports == ShareCrashReports::Never
        && !kagi_suggestions_enabled
        && !telemetry_enabled
        && feedback_webhook_url.empty()
        && feedback_webhook_token.empty();
}

}  // namespace gork
