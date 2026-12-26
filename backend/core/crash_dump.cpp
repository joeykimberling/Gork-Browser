#include "crash_dump.h"

#include <filesystem>
#include <fstream>

#if defined(_WIN32)
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>
#  include <dbghelp.h>
#endif

namespace gork {

bool write_minidump(const std::string& dump_dir, bool qa_mode, std::string* error)
{
    namespace fs = std::filesystem;
    std::error_code ec;
    fs::create_directories(dump_dir, ec);
    if (ec) {
        if (error)
            *error = "failed to create dump directory";
        return false;
    }

    const fs::path dump_path = fs::path(dump_dir) / "gork-crash.dmp";

#if defined(_WIN32)
    HANDLE file = CreateFileW(
        dump_path.wstring().c_str(),
        GENERIC_WRITE,
        0,
        nullptr,
        CREATE_ALWAYS,
        FILE_ATTRIBUTE_NORMAL,
        nullptr);
    if (file == INVALID_HANDLE_VALUE) {
        if (error)
            *error = "CreateFile failed for minidump";
        return false;
    }

    const BOOL ok = MiniDumpWriteDump(
        GetCurrentProcess(),
        GetCurrentProcessId(),
        file,
        MiniDumpWithDataSegs,
        nullptr,
        nullptr,
        nullptr);
    CloseHandle(file);
    if (!ok) {
        if (error)
            *error = "MiniDumpWriteDump failed";
        return false;
    }
    if (!qa_mode) {
        // Interactive builds may surface a later recovery UI; never auto-upload.
    }
    return true;
#else
    std::ofstream out(dump_path, std::ios::binary);
    if (!out) {
        if (error)
            *error = "failed to write stub dump";
        return false;
    }
    out << "GORK_STUB_MINIDUMP\n";
    (void)qa_mode;
    return true;
#endif
}

}  // namespace gork
