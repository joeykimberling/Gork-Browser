#include "gork_backend.h"
#include "gork_engine.h"

#include <cstdlib>
#include <iostream>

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

GorkBackend* create_with_abi(uint32_t abi_version)
{
    GorkBackendConfig config {};
    config.abi_version = abi_version;
    config.user_data_dir = "gork-abi-profile";
    config.qa_mode = 1;
    return gork_backend_create(&config);
}

}  // namespace

int main()
{
    expect(GORK_BACKEND_ABI_VERSION == 2, "backend header ABI is 2");
    expect(GORK_ENGINE_ABI_VERSION == 2, "engine header ABI is 2");
    expect(gork_backend_abi_version() == 2, "runtime backend ABI is 2");
    expect(gork_backend_abi_version() != 1, "runtime backend ABI is not 1");

    GorkBackend* v2 = create_with_abi(2);
    expect(v2 != nullptr, "ABI version 2 succeeds");
    if (v2)
        gork_backend_destroy(v2);

    GorkBackend* v1 = create_with_abi(1);
    expect(v1 == nullptr, "mismatched ABI version 1 is rejected");
    if (v1)
        gork_backend_destroy(v1);

    void* engine = load_engine();
    expect(engine != nullptr, "engine plugin loads for ABI check");
    if (engine) {
        auto create = reinterpret_cast<const GorkEngineVTable* (*)()>(
            engine_sym(engine, "GorkCreateEngine"));
        expect(create != nullptr, "GorkCreateEngine export is present");
        if (create) {
            const GorkEngineVTable* vtable = create();
            expect(vtable != nullptr, "engine vtable is present");
            if (vtable) {
                expect(vtable->abi_version == 2, "engine vtable ABI is 2");
                expect(vtable->abi_version != 1, "engine vtable ABI is not 1");
                expect(vtable->trim_memory != nullptr, "ABI v2 exposes trim_memory");
            }
        }
    }

    if (g_fails) {
        std::cerr << g_fails << " ABI version checks failed\n";
        return 1;
    }
    std::cout << "abi_version_tests passed\n";
    return 0;
}
