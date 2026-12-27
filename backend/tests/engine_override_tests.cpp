#include "gork_backend.h"

#include <cstdlib>
#include <iostream>

#ifndef GORK_EXPECT_ENGINE_OVERRIDE
#  define GORK_EXPECT_ENGINE_OVERRIDE 0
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

}  // namespace

int main()
{
#if GORK_EXPECT_ENGINE_OVERRIDE
    const char* stub_path = std::getenv("GORK_ENGINE_DLL");
    expect(stub_path && stub_path[0], "ctest supplies GORK_ENGINE_DLL for the test backend");

    set_engine_override("/definitely/missing/gork-engine-override.so");
    GorkBackend* missing = create_backend();
    expect(missing == nullptr, "test backend honors GORK_ENGINE_DLL and fails on a missing plugin");
    if (missing)
        gork_backend_destroy(missing);

    set_engine_override(stub_path);
    GorkBackend* allowed = create_backend();
    expect(allowed != nullptr, "test backend loads the stub plugin from GORK_ENGINE_DLL");
    if (allowed)
        gork_backend_destroy(allowed);
#else
    set_engine_override("/definitely/missing/gork-engine-override.so");
    GorkBackend* backend = create_backend();
    expect(backend != nullptr,
           "production gork_backend ignores GORK_ENGINE_DLL and loads the adjacent engine plugin");
    if (backend)
        gork_backend_destroy(backend);
#endif

    if (g_fails) {
        std::cerr << g_fails << " engine override checks failed\n";
        return 1;
    }
    std::cout << "engine_override_tests passed\n";
    return 0;
}
