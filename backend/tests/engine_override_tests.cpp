#include "gork_backend.h"

#include <cstdlib>
#include <cstring>
#include <iostream>
#include <string>

#ifndef GORK_EXPECT_ENGINE_OVERRIDE
#  define GORK_EXPECT_ENGINE_OVERRIDE 0
#endif
#ifndef GORK_EXPECT_REAL_ENGINE
#  define GORK_EXPECT_REAL_ENGINE 0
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

std::string read_engine_override()
{
#if defined(_WIN32)
    char* buf = nullptr;
    size_t len = 0;
    std::string value;
    if (_dupenv_s(&buf, &len, "GORK_ENGINE_DLL") == 0 && buf) {
        value = buf;
        free(buf);
    }
    return value;
#else
    if (const char* path = std::getenv("GORK_ENGINE_DLL"))
        return path;
    return {};
#endif
}

void set_engine_override(const char* path)
{
#if defined(_WIN32)
    _putenv_s("GORK_ENGINE_DLL", path ? path : "");
#else
    if (path && path[0])
        setenv("GORK_ENGINE_DLL", path, 1);
    else
        unsetenv("GORK_ENGINE_DLL");
#endif
}

GorkBackend* create_backend()
{
    GorkBackendConfig config {};
    config.abi_version = GORK_BACKEND_ABI_VERSION;
    config.user_data_dir = "gork-engine-override-profile";
    config.qa_mode = 1;
    return gork_backend_create(&config);
}

#if GORK_EXPECT_ENGINE_OVERRIDE || GORK_EXPECT_REAL_ENGINE
bool version_is_stub(const char* version)
{
    return version && std::strstr(version, "stub") != nullptr;
}
#endif

}  // namespace

int main()
{
#if GORK_EXPECT_ENGINE_OVERRIDE
    const std::string stub_path = read_engine_override();
    expect(!stub_path.empty(), "ctest supplies GORK_ENGINE_DLL for the test backend");

    set_engine_override("/definitely/missing/gork-engine-override.so");
    GorkBackend* missing = create_backend();
    expect(missing == nullptr, "test backend honors GORK_ENGINE_DLL and fails on a missing plugin");
    if (missing)
        gork_backend_destroy(missing);

    set_engine_override(stub_path.c_str());
    GorkBackend* allowed = create_backend();
    expect(allowed != nullptr, "test backend loads the stub plugin from GORK_ENGINE_DLL");
    if (allowed) {
        expect(version_is_stub(gork_backend_webkit_version()),
               "test backend reports the stub engine version");
        gork_backend_destroy(allowed);
    }
#else
    const std::string stub_path = read_engine_override();
    expect(!stub_path.empty(), "ctest supplies a stub GORK_ENGINE_DLL for the ignore check");

    set_engine_override(stub_path.c_str());
    GorkBackend* ignored_stub = create_backend();
    expect(ignored_stub != nullptr,
           "production gork_backend ignores GORK_ENGINE_DLL and loads the adjacent engine plugin");
    if (ignored_stub) {
#if GORK_EXPECT_REAL_ENGINE
        expect(!version_is_stub(gork_backend_webkit_version()),
               "production gork_backend never loads the stub plugin from GORK_ENGINE_DLL");
#endif
        gork_backend_destroy(ignored_stub);
    }

    set_engine_override("/definitely/missing/gork-engine-override.dll");
    GorkBackend* ignored_missing = create_backend();
    expect(ignored_missing != nullptr,
           "production gork_backend still loads the adjacent engine when GORK_ENGINE_DLL is missing");
    if (ignored_missing) {
#if GORK_EXPECT_REAL_ENGINE
        expect(!version_is_stub(gork_backend_webkit_version()),
               "production gork_backend still reports the adjacent engine, not the stub");
#endif
        gork_backend_destroy(ignored_missing);
    }
#endif

    if (g_fails) {
        std::cerr << g_fails << " engine override checks failed\n";
        return 1;
    }
    std::cout << "engine_override_tests passed\n";
    return 0;
}
