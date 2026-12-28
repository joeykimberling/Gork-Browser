#pragma once

#include <string>

namespace gork {

bool motw_should_apply(const std::string& source_url);
std::string sanitize_motw_url(const std::string& url);
std::string format_zone_identifier(
    const std::string& download_url,
    const std::string& referrer_url,
    bool private_window);
bool write_zone_identifier(
    const std::string& file_path,
    const std::string& download_url,
    const std::string& referrer_url,
    bool private_window);

bool https_first_exempt_host(const std::string& host);
std::string upgrade_http_url(const std::string& url, bool https_first, bool hsts_requires_https);
std::string http_url_host(const std::string& url);
std::string trim_ascii(const std::string& value);

bool is_web_url(const std::string& url);
bool is_internal_url(const std::string& url);
bool is_trusted_internal_caller(const std::string& url);
bool blocks_web_to_internal(const std::string& current_url, const std::string& target_url);
bool popup_allowed(bool block_popups, bool has_user_gesture);

}  // namespace gork
