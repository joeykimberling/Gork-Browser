#pragma once

#include <cstdint>
#include <cstring>
#include <string>

inline constexpr uint32_t kGorkMaxPageContextChars = 16384;

inline uint32_t gork_clamp_max_chars(uint32_t max_chars)
{
    if (max_chars == 0)
        return 0;
    return max_chars > kGorkMaxPageContextChars ? kGorkMaxPageContextChars : max_chars;
}

inline size_t gork_utf8_seq_len(unsigned char lead)
{
    if ((lead & 0x80) == 0)
        return 1;
    if ((lead & 0xE0) == 0xC0)
        return 2;
    if ((lead & 0xF0) == 0xE0)
        return 3;
    if ((lead & 0xF8) == 0xF0)
        return 4;
    return 1;
}

inline std::string gork_truncate_utf8_chars(const std::string& input, uint32_t max_chars)
{
    max_chars = gork_clamp_max_chars(max_chars);
    if (max_chars == 0)
        return {};
    uint32_t chars = 0;
    size_t i = 0;
    while (i < input.size()) {
        const size_t len = gork_utf8_seq_len(static_cast<unsigned char>(input[i]));
        if (i + len > input.size())
            break;
        if (chars + 1 > max_chars)
            break;
        ++chars;
        i += len;
    }
    return input.substr(0, i);
}

inline std::string gork_truncate_utf8_bytes(const std::string& input, uint32_t max_bytes)
{
    if (max_bytes == 0)
        return {};
    if (input.size() <= max_bytes)
        return input;
    size_t i = 0;
    while (i < input.size()) {
        const size_t len = gork_utf8_seq_len(static_cast<unsigned char>(input[i]));
        if (i + len > input.size() || i + len > max_bytes)
            break;
        i += len;
    }
    return input.substr(0, i);
}

// Writes a NUL-terminated UTF-8 string. Returns bytes written excluding NUL,
// or -1 when the output buffer is missing or empty.
inline int gork_copy_page_context(
    const std::string& text,
    uint32_t max_chars,
    char* out_buf,
    uint32_t out_buf_len)
{
    if (!out_buf || out_buf_len == 0)
        return -1;
    std::string bounded = gork_truncate_utf8_chars(text, max_chars);
    bounded = gork_truncate_utf8_bytes(bounded, out_buf_len - 1);
    std::memcpy(out_buf, bounded.data(), bounded.size());
    out_buf[bounded.size()] = '\0';
    return static_cast<int>(bounded.size());
}
