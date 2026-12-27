#include "engine_loader.h"

#include <cstdlib>
#include <filesystem>

static_assert(GORK_ENGINE_ABI_VERSION == GORK_BACKEND_ABI_VERSION,
              "engine and backend ABI versions must stay in lockstep");

#if defined(_WIN32)
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>
#else
#  include <dlfcn.h>
#endif
#include <string>

namespace gork {
namespace {

std::filesystem::path plugin_path()
{
#ifdef GORK_ALLOW_ENGINE_OVERRIDE
    std::string override_path;
#if defined(_WIN32)
    char* override_buf = nullptr;
    size_t override_len = 0;
    if (_dupenv_s(&override_buf, &override_len, "GORK_ENGINE_DLL") == 0 && override_buf) {
        override_path = override_buf;
        free(override_buf);
    }
#else
    if (const char* env_path = std::getenv("GORK_ENGINE_DLL"))
        override_path = env_path;
#endif
    if (!override_path.empty())
        return override_path;
#endif
#if defined(_WIN32)
    wchar_t module_path[MAX_PATH];
    HMODULE self = nullptr;
    GetModuleHandleExW(
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
        reinterpret_cast<LPCWSTR>(&plugin_path),
        &self);
    GetModuleFileNameW(self, module_path, MAX_PATH);
    std::filesystem::path dir = std::filesystem::path(module_path).parent_path();
    auto candidate = dir / "gork_engine_wk.dll";
    if (std::filesystem::exists(candidate))
        return candidate;
    return dir / "engines" / "webkit" / "gork_engine_wk.dll";
#else
    Dl_info info {};
    if (dladdr(reinterpret_cast<const void*>(&plugin_path), &info) && info.dli_fname) {
        std::filesystem::path dir = std::filesystem::path(info.dli_fname).parent_path();
        auto candidate = dir / "libgork_engine_wk.so";
        if (std::filesystem::exists(candidate))
            return candidate;
    }
    return std::filesystem::path("libgork_engine_wk.so");
#endif
}

}  // namespace

bool EngineLoader::load(std::string* error)
{
    if (vtable_)
        return true;

    const auto path = plugin_path();
#if defined(_WIN32)
    HMODULE module = LoadLibraryExW(path.c_str(), nullptr, LOAD_WITH_ALTERED_SEARCH_PATH);
    if (!module) {
        if (error)
            *error = "failed to load gork_engine_wk.dll";
        return false;
    }
    auto create = reinterpret_cast<const GorkEngineVTable* (*)()>(
        GetProcAddress(module, "GorkCreateEngine"));
    if (!create) {
        if (error)
            *error = "GorkCreateEngine export missing";
        FreeLibrary(module);
        return false;
    }
    module_ = module;
#else
    void* module = dlopen(path.c_str(), RTLD_NOW);
    if (!module) {
        // Also try the build-tree relative path used by unit tests.
        module = dlopen("./libgork_engine_wk.so", RTLD_NOW);
    }
    if (!module) {
        if (error)
            *error = std::string("failed to load engine plugin: ") + dlerror();
        return false;
    }
    auto create = reinterpret_cast<const GorkEngineVTable* (*)()>(dlsym(module, "GorkCreateEngine"));
    if (!create) {
        if (error)
            *error = "GorkCreateEngine export missing";
        dlclose(module);
        return false;
    }
    module_ = module;
#endif

    vtable_ = create();
    if (!vtable_ || vtable_->abi_version != GORK_ENGINE_ABI_VERSION) {
        if (error)
            *error = "engine ABI mismatch";
        unload();
        return false;
    }
    return true;
}

void* EngineLoader::symbol(const char* name) const
{
    if (!module_ || !name)
        return nullptr;
#if defined(_WIN32)
    return reinterpret_cast<void*>(GetProcAddress(static_cast<HMODULE>(module_), name));
#else
    return dlsym(module_, name);
#endif
}

void EngineLoader::unload()
{
    if (engine_ && vtable_)
        vtable_->destroy(engine_);
    engine_ = nullptr;
    vtable_ = nullptr;
#if defined(_WIN32)
    if (module_)
        FreeLibrary(static_cast<HMODULE>(module_));
#else
    if (module_)
        dlclose(module_);
#endif
    module_ = nullptr;
}

}  // namespace gork
