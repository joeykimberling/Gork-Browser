#include "adblock_runtime.h"

#include "adblock.h"

#include <algorithm>
#include <cctype>
#include <cstdlib>
#include <sstream>

namespace gork {
namespace {

const char* kTrackingParams[] = {
    "utm_source", "utm_medium", "utm_campaign", "utm_term", "utm_content", "utm_id",
    "utm_name",   "utm_cid",    "utm_reader",   "utm_social", "fbclid",    "gclid",
    "gclsrc",     "dclid",      "gbraid",       "wbraid",     "mc_eid",    "mc_cid",
    "igshid",     "msclkid",    "twclid",       "yclid",      "_hsenc",    "_hsmi",
    "mkt_tok",    "oly_anon_id","oly_enc_id",   "vero_id",    "wickedid",  "rb_clickid",
};

const char* kBounceHosts[] = {
    "bounce-tracker.invalid",
    "l.facebook.com",
    "lm.facebook.com",
    "l.instagram.com",
};

bool is_http_url(const std::string& url)
{
    std::string lower = url;
    for (char& ch : lower)
        ch = static_cast<char>(std::tolower(static_cast<unsigned char>(ch)));
    return lower.rfind("http://", 0) == 0 || lower.rfind("https://", 0) == 0;
}

std::string to_lower(std::string value)
{
    for (char& ch : value)
        ch = static_cast<char>(std::tolower(static_cast<unsigned char>(ch)));
    return value;
}

std::string percent_decode(const std::string& value)
{
    std::string out;
    for (size_t i = 0; i < value.size(); ++i) {
        if (value[i] == '+') {
            out.push_back(' ');
        } else if (value[i] == '%' && i + 2 < value.size()) {
            const std::string hex = value.substr(i + 1, 2);
            char* end = nullptr;
            const long decoded = std::strtol(hex.c_str(), &end, 16);
            if (end && *end == '\0') {
                out.push_back(static_cast<char>(decoded));
                i += 2;
            } else {
                out.push_back(value[i]);
            }
        } else {
            out.push_back(value[i]);
        }
    }
    return out;
}

bool is_tracking_key(const std::string& key)
{
    const std::string lower = to_lower(percent_decode(key));
    for (const char* name : kTrackingParams) {
        if (lower == name)
            return true;
    }
    return false;
}

}  // namespace

void AdblockRuntime::set_shield_mode(int mode)
{
    if (mode < 0)
        mode = 0;
    if (mode > 2)
        mode = 2;
    shield_mode_ = mode;
}

void AdblockRuntime::set_content_blocker_json(const char* json)
{
    content_blocker_json_ = json && json[0] ? json : "[]";
}

void AdblockRuntime::set_view_state(
    void* view,
    int mode,
    const char* cosmetic_css,
    const char* cosmetic_script)
{
    if (!view)
        return;
    auto& state = views_[view];
    state.shield_mode = mode;
    state.cosmetic_css = cosmetic_css ? cosmetic_css : "";
    state.cosmetic_script = cosmetic_script ? cosmetic_script : "";
}

void AdblockRuntime::clear_view(void* view)
{
    views_.erase(view);
}

void AdblockRuntime::reset_view_stats(void* view)
{
    auto it = views_.find(view);
    if (it == views_.end())
        return;
    it->second.blocked_count = 0;
    it->second.blocked_domains.clear();
}

void AdblockRuntime::note_blocked(void* view, const char* url)
{
    if (!view)
        return;
    auto& state = views_[view];
    ++state.blocked_count;
    const std::string host = DomainBlocker::extract_host(url);
    if (host.empty())
        return;
    if (std::find(state.blocked_domains.begin(), state.blocked_domains.end(), host)
        == state.blocked_domains.end()) {
        state.blocked_domains.push_back(host);
        if (state.blocked_domains.size() > 12)
            state.blocked_domains.erase(state.blocked_domains.begin());
    }
}

int AdblockRuntime::view_mode(void* view) const
{
    auto it = views_.find(view);
    if (it == views_.end())
        return shield_mode_;
    return it->second.shield_mode;
}

unsigned AdblockRuntime::view_blocked_count(void* view) const
{
    auto it = views_.find(view);
    return it == views_.end() ? 0 : it->second.blocked_count;
}

std::string AdblockRuntime::view_blocked_domains(void* view) const
{
    auto it = views_.find(view);
    if (it == views_.end())
        return {};
    std::ostringstream out;
    for (size_t i = 0; i < it->second.blocked_domains.size(); ++i) {
        if (i)
            out << '\n';
        out << it->second.blocked_domains[i];
    }
    return out.str();
}

std::string AdblockRuntime::view_cosmetic_script(void* view) const
{
    auto it = views_.find(view);
    return it == views_.end() ? std::string() : it->second.cosmetic_script;
}

std::string AdblockRuntime::strip_tracking_params(const std::string& url)
{
    if (!is_http_url(url))
        return url;
    const auto q = url.find('?');
    if (q == std::string::npos)
        return url;
    const std::string base = url.substr(0, q);
    std::string rest = url.substr(q + 1);
    std::string fragment;
    const auto hash = rest.find('#');
    if (hash != std::string::npos) {
        fragment = rest.substr(hash);
        rest = rest.substr(0, hash);
    }
    std::string kept;
    std::stringstream stream(rest);
    std::string pair;
    while (std::getline(stream, pair, '&')) {
        if (pair.empty())
            continue;
        const auto eq = pair.find('=');
        const std::string key = eq == std::string::npos ? pair : pair.substr(0, eq);
        if (is_tracking_key(key))
            continue;
        if (!kept.empty())
            kept.push_back('&');
        kept += pair;
    }
    std::string out = base;
    if (!kept.empty()) {
        out.push_back('?');
        out += kept;
    }
    out += fragment;
    return out;
}

std::string AdblockRuntime::unwrap_bounce_tracker(const std::string& url)
{
    if (!is_http_url(url))
        return url;
    const std::string host = DomainBlocker::extract_host(url.c_str());
    bool bounce = false;
    for (const char* known : kBounceHosts) {
        if (host == known)
            bounce = true;
    }
    if (!bounce)
        return url;
    const auto q = url.find('?');
    if (q == std::string::npos)
        return url;
    std::string rest = url.substr(q + 1);
    const auto hash = rest.find('#');
    if (hash != std::string::npos)
        rest = rest.substr(0, hash);
    std::stringstream stream(rest);
    std::string pair;
    while (std::getline(stream, pair, '&')) {
        const auto eq = pair.find('=');
        if (eq == std::string::npos)
            continue;
        const std::string key = to_lower(percent_decode(pair.substr(0, eq)));
        if (key != "url" && key != "u" && key != "q" && key != "redirect" && key != "dest"
            && key != "destination" && key != "target")
            continue;
        const std::string decoded = percent_decode(pair.substr(eq + 1));
        if (is_http_url(decoded))
            return decoded;
    }
    return url;
}

std::string AdblockRuntime::rewrite_url(const char* url) const
{
    if (!url || shield_mode_ == 0)
        return url ? url : "";
    return strip_tracking_params(unwrap_bounce_tracker(url));
}

bool AdblockRuntime::view_enabled(void* view) const
{
    return view_mode(view) != 0;
}

std::string AdblockRuntime::rewrite_url_for_view(void* view, const char* url) const
{
    if (!url || !view_enabled(view))
        return url ? url : "";
    return strip_tracking_params(unwrap_bounce_tracker(url));
}

}  // namespace gork
