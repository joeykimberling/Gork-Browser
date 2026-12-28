#pragma once

#include <cctype>
#include <string>

namespace gork {

inline std::string normalize_sha1_thumbprint(const char* input)
{
    if (!input)
        return {};
    std::string raw(input);
    while (!raw.empty() && std::isspace(static_cast<unsigned char>(raw.front())))
        raw.erase(raw.begin());
    while (!raw.empty() && std::isspace(static_cast<unsigned char>(raw.back())))
        raw.pop_back();
    if (raw.size() != 40)
        return {};
    for (char& ch : raw) {
        const unsigned char c = static_cast<unsigned char>(ch);
        if (!std::isxdigit(c))
            return {};
        ch = static_cast<char>(std::tolower(c));
    }
    return raw;
}

inline bool client_cert_url(const std::string& url)
{
    return url.find("https://cac.gork.test") == 0;
}

} // namespace gork
