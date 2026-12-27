#pragma once

#include <cstddef>
#include <string>

#if defined(_WIN32)
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>
#endif

inline void gork_secure_zero(void* ptr, size_t len)
{
    if (!ptr || len == 0)
        return;
#if defined(_WIN32)
    SecureZeroMemory(ptr, len);
#else
    volatile unsigned char* bytes = static_cast<volatile unsigned char*>(ptr);
    while (len--)
        *bytes++ = 0;
#endif
}

inline void gork_secure_zero_string(std::string& value)
{
    if (!value.empty())
        gork_secure_zero(value.data(), value.size());
    value.clear();
}
