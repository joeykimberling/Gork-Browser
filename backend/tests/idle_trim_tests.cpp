#include "gork_backend.h"

#include <cstdlib>
#include <iostream>
#include <string>

#if defined(_WIN32)
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>
#else
#  include <dlfcn.h>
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

void* load_engine()
{
    if (const char* override_path = std::getenv("GORK_ENGINE_DLL")) {
        if (override_path[0]) {
#if defined(_WIN32)
            return LoadLibraryA(override_path);
#else
            return dlopen(override_path, RTLD_NOW);
#endif
        }
    }
#if defined(_WIN32)
    void* module = LoadLibraryW(L"gork_engine_stub.dll");
    if (!module)
        module = LoadLibraryW(L"gork_engine_wk.dll");
    return module;
#else
    void* module = dlopen("./libgork_engine_stub.so", RTLD_NOW);
    if (!module)
        module = dlopen("libgork_engine_stub.so", RTLD_NOW);
    if (!module)
        module = dlopen("./libgork_engine_wk.so", RTLD_NOW);
    if (!module)
        module = dlopen("libgork_engine_wk.so", RTLD_NOW);
    return module;
#endif
}

void* engine_sym(void* module, const char* name)
{
#if defined(_WIN32)
    return reinterpret_cast<void*>(GetProcAddress(static_cast<HMODULE>(module), name));
#else
    return dlsym(module, name);
#endif
}

}  // namespace

int main()
{
    GorkBackendConfig config {};
    config.abi_version = GORK_BACKEND_ABI_VERSION;
    config.user_data_dir = "gork-idle-trim-profile";
    config.qa_mode = 1;
    GorkBackend* backend = gork_backend_create(&config);
    expect(backend != nullptr, "backend creates");
    if (!backend)
        return 1;

    void* engine = load_engine();
    expect(engine != nullptr, "stub engine module is loaded");
    auto trim_count = engine ? reinterpret_cast<int (*)()>(engine_sym(engine, "GorkStubTrimMemoryCount"))
                             : nullptr;
    auto reset_count =
        engine ? reinterpret_cast<void (*)()>(engine_sym(engine, "GorkStubResetTrimMemoryCount"))
               : nullptr;
    expect(trim_count != nullptr, "stub exposes GorkStubTrimMemoryCount");
    expect(reset_count != nullptr, "stub exposes GorkStubResetTrimMemoryCount");
    if (!trim_count || !reset_count) {
        gork_backend_destroy(backend);
        return 1;
    }

    reset_count();
    expect(trim_count() == 0, "trim count starts at zero");

    for (int i = 0; i < 29; ++i)
        gork_backend_tick_idle(backend, 1000);
    expect(trim_count() == 0, "1-second ticks below 30s do not call trim_memory");

    gork_backend_tick_idle(backend, 1000);
    expect(trim_count() == 1, "reaching 30s of idle fires trim_memory once");

    for (int i = 0; i < 29; ++i)
        gork_backend_tick_idle(backend, 1000);
    expect(trim_count() == 1, "ticks within the next 30s stay throttled");

    gork_backend_tick_idle(backend, 1000);
    expect(trim_count() == 2, "the following 30s idle window fires trim_memory once more");

    gork_backend_destroy(backend);

    if (g_fails) {
        std::cerr << g_fails << " idle trim checks failed\n";
        return 1;
    }
    std::cout << "idle_trim_tests passed\n";
    return 0;
}
