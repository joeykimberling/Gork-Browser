#pragma once

#include <string>
#include <unordered_set>
#include <vector>

namespace gork {

class DomainBlocker {
public:
    DomainBlocker();

    void set_enabled(bool enabled);
    bool enabled() const { return enabled_; }

    void set_domains_from_text(const char* newline_separated);
    bool url_is_blocked(const char* url) const;
    bool host_is_blocked(const std::string& host) const;

    static std::string extract_host(const char* url);
    static std::string normalize_host(const std::string& value);

private:
    bool enabled_ = true;
    std::unordered_set<std::string> domains_;
};

std::vector<std::string> parse_adblock_rules(const std::string& text);

}  // namespace gork
