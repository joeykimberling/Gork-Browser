#include "gork_backend.h"

#include <cstdint>
#include <cstdlib>
#include <cstring>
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
    expect(
        gork_autofill_credentials(nullptr, nullptr, "user", "pass", "https://example.com") == 0,
        "null backend is rejected");
    expect(
        gork_autofill_credentials(nullptr, nullptr, nullptr, "pass", "https://example.com") == 0,
        "null username is rejected");

    GorkBackendConfig config {};
    config.abi_version = GORK_BACKEND_ABI_VERSION;
    config.user_data_dir = "gork-autofill-profile";
    config.qa_mode = 1;
    GorkBackend* backend = gork_backend_create(&config);
    expect(backend != nullptr, "backend creates");
    if (!backend)
        return 1;

    expect(
        gork_autofill_credentials(backend, nullptr, "user", "pass", "https://example.com") == 0,
        "null view is rejected");
    expect(
        gork_autofill_credentials(
            backend,
            reinterpret_cast<GorkHwnd>(static_cast<uintptr_t>(0x11)),
            "user",
            "pass",
            "https://example.com")
            == 0,
        "unknown view handle is rejected");

    GorkHwnd parent = nullptr;
#if defined(_WIN32)
    parent = CreateWindowExW(
        0,
        L"STATIC",
        L"gork-autofill-parent",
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

    GorkHwnd view = gork_backend_create_view(backend, parent, "https://example.com/login", nullptr);
    expect(view != nullptr, "view creates");

    expect(
        gork_autofill_credentials(backend, view, nullptr, "pass", "https://example.com") == 0,
        "null username on live view is rejected");
    expect(
        gork_autofill_credentials(backend, view, "user", nullptr, "https://example.com") == 0,
        "null password on live view is rejected");
    expect(
        gork_autofill_credentials(backend, view, "user", "pass", nullptr) == 0,
        "null expected origin is rejected");
    expect(
        gork_autofill_credentials(backend, view, "user", "pass", "") == 0,
        "empty expected origin is rejected");
    expect(
        gork_autofill_credentials(backend, view, "user", "pass", "http://example.com") == 0,
        "non-HTTPS expected origin is rejected");

    void* engine = load_engine();
    expect(engine != nullptr, "engine plugin loads for stub inspection");
    auto called = reinterpret_cast<int (*)()>(engine_sym(engine, "GorkStubAutofillCalledCount"));
    auto last_user =
        reinterpret_cast<const char* (*)()>(engine_sym(engine, "GorkStubAutofillLastUsername"));
    auto last_len = reinterpret_cast<int (*)()>(engine_sym(engine, "GorkStubAutofillLastPasswordLen"));
    auto last_safe =
        reinterpret_cast<int (*)()>(engine_sym(engine, "GorkStubAutofillLastJsEscapedSafely"));
    auto last_origin =
        reinterpret_cast<const char* (*)()>(engine_sym(engine, "GorkStubAutofillLastOrigin"));
    auto has_origin =
        reinterpret_cast<int (*)()>(engine_sym(engine, "GorkStubAutofillScriptHasOriginGuard"));
    auto has_visible =
        reinterpret_cast<int (*)()>(engine_sym(engine, "GorkStubAutofillScriptHasVisibilityGuard"));
    expect(
        called && last_user && last_len && last_safe && last_origin && has_origin && has_visible,
        "stub inspection exports exist");

    const int before = called ? called() : 0;
    expect(
        gork_autofill_credentials(backend, view, "ada", "simple", "https://example.com") == 1,
        "explicit autofill succeeds on a live view");
    if (called)
        expect(called() == before + 1, "stub records the autofill invocation");
    if (last_user)
        expect(std::string(last_user()) == "ada", "stub records the username");
    if (last_len)
        expect(last_len() == 6, "stub records password length without logging the secret");
    if (last_safe)
        expect(last_safe() == 1, "simple credentials escape safely");
    if (last_origin)
        expect(std::string(last_origin()) == "https://example.com", "stub records expected origin");
    if (has_origin)
        expect(has_origin() == 1, "generated JS checks window.location.origin");
    if (has_visible)
        expect(has_visible() == 1, "generated JS skips hidden inputs");

    const char* tricky_user = "user\"name";
    const char* tricky_pass = "p\"a\\ss\n</script>`~";
    const char* tricky_origin = "https://example.com";
    expect(
        gork_autofill_credentials(backend, view, tricky_user, tricky_pass, tricky_origin) == 1,
        "special-character autofill succeeds");
    if (last_user)
        expect(std::string(last_user()) == tricky_user, "special username is recorded");
    if (last_len)
        expect(
            last_len() == static_cast<int>(std::strlen(tricky_pass)),
            "special password length is recorded");
    if (last_safe)
        expect(last_safe() == 1, "quotes, slashes, newlines, </script>, and backticks escape safely");
    if (has_origin)
        expect(has_origin() == 1, "escaped script still contains the origin guard");

    gork_backend_destroy_view(backend, view);
    expect(
        gork_autofill_credentials(backend, view, "ada", "pw", "https://example.com") == 0,
        "destroyed view is rejected");
    gork_backend_destroy(backend);

#if defined(_WIN32)
    if (parent)
        DestroyWindow(parent);
    if (engine)
        FreeLibrary(static_cast<HMODULE>(engine));
#else
    if (engine)
        dlclose(engine);
#endif

    if (g_fails) {
        std::cerr << g_fails << " autofill checks failed\n";
        return 1;
    }
    std::cout << "autofill tests passed\n";
    return 0;
}
