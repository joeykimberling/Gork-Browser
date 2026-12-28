#include "security_policy.h"

#include <cctype>
#include <fstream>
#include <string>

#if defined(_WIN32)
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>
#endif

namespace gork {
namespace {

std::string ascii_lower(std::string value)
{
    for (char& ch : value)
        ch = static_cast<char>(std::tolower(static_cast<unsigned char>(ch)));
    return value;
}

std::string trim_ascii_copy(const std::string& value)
{
    size_t start = 0;
    while (start < value.size()
           && std::isspace(static_cast<unsigned char>(value[start])))
        ++start;
    size_t end = value.size();
    while (end > start && std::isspace(static_cast<unsigned char>(value[end - 1])))
        --end;
    return value.substr(start, end - start);
}

bool starts_with_ci(const std::string& value, const char* prefix)
{
    const std::string lower = ascii_lower(trim_ascii_copy(value));
    const std::string pre = ascii_lower(prefix);
    return lower.rfind(pre, 0) == 0;
}

std::string host_of(const std::string& url)
{
    std::string rest = url;
    const auto scheme = rest.find("://");
    if (scheme != std::string::npos)
        rest = rest.substr(scheme + 3);
    const auto slash = rest.find('/');
    if (slash != std::string::npos)
        rest = rest.substr(0, slash);
    const auto at = rest.rfind('@');
    if (at != std::string::npos)
        rest = rest.substr(at + 1);
    if (!rest.empty() && rest.front() == '[') {
        const auto close = rest.find(']');
        if (close != std::string::npos)
            return ascii_lower(rest.substr(1, close - 1));
    }
    const auto colon = rest.rfind(':');
    if (colon != std::string::npos && rest.find(':') == colon)
        rest = rest.substr(0, colon);
    return ascii_lower(rest);
}

bool parse_ipv4(const std::string& host, unsigned out[4])
{
    unsigned parts[4] = {0, 0, 0, 0};
    size_t start = 0;
    for (int i = 0; i < 4; ++i) {
        const auto dot = host.find('.', start);
        const std::string piece = i == 3 ? host.substr(start) : host.substr(start, dot - start);
        if (piece.empty() || (i < 3 && dot == std::string::npos))
            return false;
        unsigned value = 0;
        for (char ch : piece) {
            if (ch < '0' || ch > '9')
                return false;
            value = value * 10 + static_cast<unsigned>(ch - '0');
            if (value > 255)
                return false;
        }
        parts[i] = value;
        start = dot == std::string::npos ? host.size() : dot + 1;
    }
    for (int i = 0; i < 4; ++i)
        out[i] = parts[i];
    return true;
}

}  // namespace

bool motw_should_apply(const std::string& source_url)
{
    return starts_with_ci(source_url, "http://") || starts_with_ci(source_url, "https://");
}

std::string sanitize_motw_url(const std::string& url)
{
    std::string out;
    out.reserve(url.size());
    for (unsigned char ch : url) {
        if (ch != '\r' && ch != '\n' && ch != '\0')
            out.push_back(static_cast<char>(ch));
    }
    return out;
}

std::string format_zone_identifier(
    const std::string& download_url,
    const std::string& referrer_url,
    bool private_window)
{
    if (!motw_should_apply(download_url))
        return {};
    if (private_window)
        return "[ZoneTransfer]\r\nZoneId=3\r\n";
    std::string body = "[ZoneTransfer]\r\nZoneId=3\r\n";
    const std::string host = sanitize_motw_url(download_url);
    const std::string referrer = sanitize_motw_url(referrer_url);
    if (!host.empty())
        body += "HostUrl=" + host + "\r\n";
    if (!referrer.empty())
        body += "ReferrerUrl=" + referrer + "\r\n";
    return body;
}

bool write_zone_identifier(
    const std::string& file_path,
    const std::string& download_url,
    const std::string& referrer_url,
    bool private_window)
{
    const std::string body = format_zone_identifier(download_url, referrer_url, private_window);
    if (body.empty() || file_path.empty())
        return false;
#if defined(_WIN32)
    const std::string ads = file_path + ":Zone.Identifier";
    std::ofstream out(ads, std::ios::binary);
    if (!out)
        return false;
    out.write(body.data(), static_cast<std::streamsize>(body.size()));
    return static_cast<bool>(out);
#else
    (void)private_window;
    return true;
#endif
}

bool https_first_exempt_host(const std::string& host)
{
    const std::string lower = ascii_lower(host);
    if (lower == "localhost" || lower == "::1" || lower == "[::1]")
        return true;
    unsigned ip[4] {};
    if (!parse_ipv4(lower, ip))
        return false;
    if (ip[0] == 127 || ip[0] == 10)
        return true;
    if (ip[0] == 192 && ip[1] == 168)
        return true;
    if (ip[0] == 169 && ip[1] == 254)
        return true;
    if (ip[0] == 172 && ip[1] >= 16 && ip[1] <= 31)
        return true;
    return false;
}

std::string trim_ascii(const std::string& value)
{
    return trim_ascii_copy(value);
}

std::string http_url_host(const std::string& url)
{
    return host_of(trim_ascii_copy(url));
}

std::string upgrade_http_url(const std::string& url, bool https_first, bool hsts_requires_https)
{
    const std::string trimmed = trim_ascii_copy(url);
    if (!starts_with_ci(trimmed, "http://"))
        return trimmed.empty() ? url : trimmed;
    const std::string host = host_of(trimmed);
    if (!hsts_requires_https && (!https_first || https_first_exempt_host(host)))
        return trimmed;
    return std::string("https://") + trimmed.substr(7);
}

bool is_web_url(const std::string& url)
{
    return starts_with_ci(url, "http://") || starts_with_ci(url, "https://");
}

bool is_bundled_ui_file(const std::string& url)
{
    std::string lower = ascii_lower(trim_ascii_copy(url));
    for (char& ch : lower) {
        if (ch == '\\')
            ch = '/';
    }
    if (lower.rfind("file:", 0) != 0)
        return false;
    return lower.find("/ui/settings.html") != std::string::npos
        || lower.find("/ui/settings-live.html") != std::string::npos
        || lower.find("/ui/library.html") != std::string::npos
        || lower.find("/ui/ask-gork.html") != std::string::npos;
}

bool is_trusted_internal_caller(const std::string& url)
{
    return starts_with_ci(url, "gork-ui:") || is_bundled_ui_file(url);
}

bool is_internal_url(const std::string& url)
{
    return is_trusted_internal_caller(url);
}

bool blocks_web_to_internal(const std::string& current_url, const std::string& target_url)
{
    const std::string current = trim_ascii_copy(current_url);
    const std::string target = trim_ascii_copy(target_url);
    if (starts_with_ci(target, "gork-ui:"))
        return !is_trusted_internal_caller(current);
    if (starts_with_ci(target, "file:")) {
        const std::string lower = ascii_lower(current);
        if (current.empty() || lower == "about:blank")
            return false;
        if (is_trusted_internal_caller(current))
            return false;
        return true;
    }
    return false;
}

bool popup_allowed(bool block_popups, bool has_user_gesture)
{
    return !block_popups || has_user_gesture;
}

}  // namespace gork
