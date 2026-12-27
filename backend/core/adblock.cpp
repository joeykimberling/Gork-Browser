#include "adblock.h"

#include <cctype>
#include <sstream>

namespace gork {
namespace {

std::string to_lower(std::string value)
{
    for (char& ch : value)
        ch = static_cast<char>(std::tolower(static_cast<unsigned char>(ch)));
    return value;
}

std::string trim(const std::string& value)
{
    size_t start = 0;
    while (start < value.size() && std::isspace(static_cast<unsigned char>(value[start])))
        ++start;
    size_t end = value.size();
    while (end > start && std::isspace(static_cast<unsigned char>(value[end - 1])))
        --end;
    return value.substr(start, end - start);
}

bool is_hosts_ip(const std::string& value)
{
    return value == "0.0.0.0" || value == "127.0.0.1" || value == "::1" || value == "::";
}

bool ignored_host(const std::string& host)
{
    return host.find('.') == std::string::npos || host == "localhost"
        || host == "localhost.localdomain" || host == "local" || host == "broadcasthost";
}

}  // namespace

std::string DomainBlocker::normalize_host(const std::string& value)
{
    std::string host = to_lower(trim(value));
    while (!host.empty() && host.front() == '.')
        host.erase(host.begin());
    while (!host.empty() && host.back() == '.')
        host.pop_back();
    if (host.empty())
        return {};
    if (host.front() == '[') {
        const auto end = host.find(']');
        if (end == std::string::npos)
            return {};
        return host.substr(1, end - 1);
    }
    const auto colon = host.rfind(':');
    if (colon != std::string::npos && colon > 0) {
        bool digits = colon + 1 < host.size();
        for (size_t i = colon + 1; i < host.size(); ++i) {
            if (!std::isdigit(static_cast<unsigned char>(host[i])))
                digits = false;
        }
        if (digits)
            host = host.substr(0, colon);
        while (!host.empty() && host.back() == '.')
            host.pop_back();
    }
    if (host.empty() || host.find('/') != std::string::npos || host.find(' ') != std::string::npos)
        return {};
    return host;
}

std::string DomainBlocker::extract_host(const char* url)
{
    if (!url)
        return {};
    std::string input = trim(url);
    if (input.empty())
        return {};
    const auto scheme = input.find("://");
    std::string rest;
    if (scheme != std::string::npos) {
        const std::string proto = to_lower(input.substr(0, scheme));
        if (proto != "http" && proto != "https")
            return {};
        rest = input.substr(scheme + 3);
    } else if (input.find('/') != std::string::npos || input.find('?') != std::string::npos) {
        return {};
    } else {
        rest = input;
    }
    const auto cut = rest.find_first_of("/?#");
    std::string authority = cut == std::string::npos ? rest : rest.substr(0, cut);
    const auto at = authority.rfind('@');
    if (at != std::string::npos)
        authority = authority.substr(at + 1);
    return normalize_host(authority);
}

std::vector<std::string> parse_adblock_rules(const std::string& text)
{
    std::vector<std::string> rules;
    std::istringstream stream(text);
    std::string raw;
    while (std::getline(stream, raw)) {
        std::string line = trim(raw);
        if (line.empty() || line[0] == '#' || line[0] == '!')
            continue;
        std::string candidate;
        if (line.rfind("||", 0) == 0) {
            candidate = line.substr(2);
            const auto stop = candidate.find_first_of("^$/|");
            if (stop != std::string::npos)
                candidate = candidate.substr(0, stop);
        } else {
            std::istringstream parts(line);
            std::string first;
            parts >> first;
            std::string second;
            if (is_hosts_ip(first)) {
                if (!(parts >> second))
                    continue;
                candidate = second;
            } else if (parts >> second) {
                continue;
            } else {
                candidate = first;
            }
        }
        const std::string host = DomainBlocker::normalize_host(candidate);
        if (host.empty() || ignored_host(host))
            continue;
        bool seen = false;
        for (const auto& existing : rules) {
            if (existing == host) {
                seen = true;
                break;
            }
        }
        if (!seen)
            rules.push_back(host);
    }
    return rules;
}

DomainBlocker::DomainBlocker()
{
    set_domains_from_text(
        "doubleclick.net\n"
        "googlesyndication.com\n"
        "googleadservices.com\n"
        "adnxs.com\n"
        "adsrvr.org\n"
        "criteo.com\n"
        "taboola.com\n"
        "outbrain.com\n"
        "scorecardresearch.com\n");
}

void DomainBlocker::set_enabled(bool enabled)
{
    enabled_ = enabled;
}

void DomainBlocker::set_domains_from_text(const char* newline_separated)
{
    domains_.clear();
    if (!newline_separated)
        return;
    for (const auto& host : parse_adblock_rules(newline_separated))
        domains_.insert(host);
}

bool DomainBlocker::host_is_blocked(const std::string& host) const
{
    std::string current = normalize_host(host);
    while (!current.empty()) {
        if (domains_.count(current) != 0)
            return true;
        const auto dot = current.find('.');
        if (dot == std::string::npos)
            break;
        current = current.substr(dot + 1);
    }
    return false;
}

bool DomainBlocker::url_is_blocked(const char* url) const
{
    if (!enabled_)
        return false;
    const std::string host = extract_host(url);
    return !host.empty() && host_is_blocked(host);
}

}  // namespace gork
