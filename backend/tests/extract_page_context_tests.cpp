#include "gork_backend.h"

#include <cstdint>
#include <cstring>
#include <iostream>
#include <string>
#include <vector>

#if defined(_WIN32)
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>
#endif

namespace {

int g_fails = 0;

void expect(bool cond, const char* msg)
{
    if (!cond) {
        std::cerr << "FAIL: " << msg << "\n";
        ++g_fails;
    }
}

}  // namespace

int main()
{
    expect(
        gork_extract_page_context(nullptr, nullptr, 32, nullptr, 16) == -1,
        "null backend and null buffer is rejected");

    char tiny[8] = { 'x', 'x', 'x', 'x', 'x', 'x', 'x', 'x' };
    expect(
        gork_extract_page_context(nullptr, nullptr, 32, tiny, 0) == -1,
        "zero-length buffer is rejected");

    GorkBackendConfig config {};
    config.abi_version = GORK_BACKEND_ABI_VERSION;
    config.user_data_dir = "gork-extract-profile";
    config.qa_mode = 1;
    GorkBackend* backend = gork_backend_create(&config);
    expect(backend != nullptr, "backend creates");
    if (!backend)
        return 1;

    expect(
        gork_extract_page_context(backend, nullptr, 32, tiny, sizeof(tiny)) == -1,
        "null view is rejected");

    GorkHwnd parent = nullptr;
#if defined(_WIN32)
    parent = CreateWindowExW(
        0,
        L"STATIC",
        L"gork-extract-parent",
        WS_OVERLAPPED,
        0,
        0,
        200,
        200,
        nullptr,
        nullptr,
        GetModuleHandleW(nullptr),
        nullptr);
    expect(parent != nullptr, "parent HWND created on owner thread");
#endif

    GorkHwnd view = gork_backend_create_view(backend, parent, "https://kagi.com/search?q=gork", nullptr);
    expect(view != nullptr, "view creates");

    char invalid_buf[16];
    std::memset(invalid_buf, 0x5A, sizeof(invalid_buf));
    expect(
        gork_extract_page_context(backend, reinterpret_cast<GorkHwnd>(static_cast<uintptr_t>(0x11)), 32, invalid_buf, sizeof(invalid_buf))
            == -1,
        "unknown view handle is rejected");

    std::vector<char> buf(256, '\0');
    const int written = gork_extract_page_context(backend, view, 16384, buf.data(), static_cast<uint32_t>(buf.size()));
    expect(written > 0, "stub extraction returns text");
    const std::string extracted(buf.data());
    expect(extracted.find("https://kagi.com/search?q=gork") != std::string::npos, "stub context includes the view URL");
    expect(extracted.find("Gork stub page context") != std::string::npos, "stub context is deterministic");

    std::vector<char> again(256, '\0');
    const int written_again =
        gork_extract_page_context(backend, view, 16384, again.data(), static_cast<uint32_t>(again.size()));
    expect(written_again == written, "repeated extraction is deterministic");
    expect(std::string(again.data()) == extracted, "repeated extraction matches");

    std::vector<char> capped(256, '\0');
    const int capped_written = gork_extract_page_context(backend, view, 12, capped.data(), static_cast<uint32_t>(capped.size()));
    expect(capped_written == 12, "max_chars caps the extracted character count");
    expect(std::strlen(capped.data()) == 12, "capped output is NUL-terminated at max_chars");
    expect(extracted.compare(0, 12, capped.data()) == 0, "capped output is a prefix of the full stub text");

    char small[6] = {};
    const int small_written = gork_extract_page_context(backend, view, 16384, small, sizeof(small));
    expect(small_written >= 0 && small_written < 6, "small buffer truncates safely");
    expect(small[small_written] == '\0', "truncated buffer stays NUL-terminated");
    expect(extracted.compare(0, static_cast<size_t>(small_written), small) == 0, "buffer truncation keeps a prefix");

    std::vector<char> over_cap(64, '\0');
    const int over_written =
        gork_extract_page_context(backend, view, 20000, over_cap.data(), static_cast<uint32_t>(over_cap.size()));
    expect(over_written > 0, "max_chars above the hard cap still succeeds");
    expect(static_cast<uint32_t>(over_written) < over_cap.size(), "hard-capped extract fits the caller buffer");

    gork_backend_destroy_view(backend, view);
    gork_backend_destroy(backend);

#if defined(_WIN32)
    if (parent)
        DestroyWindow(parent);
#endif

    if (g_fails) {
        std::cerr << g_fails << " extract_page_context checks failed\n";
        return 1;
    }
    std::cout << "extract_page_context tests passed\n";
    return 0;
}
