#include "gork_backend.h"

#include <cstdint>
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
#if defined(_WIN32)
    return LoadLibraryW(L"gork_engine_wk.dll");
#else
    void* module = dlopen("./libgork_engine_wk.so", RTLD_NOW);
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
        gork_autofill_credentials(nullptr, nullptr, "user", "pass") == 0,
        "null backend is rejected");
    expect(
        gork_autofill_credentials(nullptr, nullptr, nullptr, "pass") == 0,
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
        gork_autofill_credentials(backend, nullptr, "user", "pass") == 0,
        "null view is rejected");
    expect(
        gork_autofill_credentials(
            backend, reinterpret_cast<GorkHwnd>(static_cast<uintptr_t>(0x11)), "user", "pass")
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
        gork_autofill_credentials(backend, view, nullptr, "pass") == 0,
        "null username on live view is rejected");
    expect(
        gork_autofill_credentials(backend, view, "user", nullptr) == 0,
        "null password on live view is rejected");

    void* engine = load_engine();
    expect(engine != nullptr, "engine plugin loads for stub inspection");
    auto called = reinterpret_cast<int (*)()>(engine_sym(engine, "GorkStubAutofillCalledCount"));
    auto last_user =
        reinterpret_cast<const char* (*)()>(engine_sym(engine, "GorkStubAutofillLastUsername"));
    auto last_len = reinterpret_cast<int (*)()>(engine_sym(engine, "GorkStubAutofillLastPasswordLen"));
    auto last_safe =
        reinterpret_cast<int (*)()>(engine_sym(engine, "GorkStubAutofillLastJsEscapedSafely"));
    expect(called && last_user && last_len && last_safe, "stub inspection exports exist");

    const int before = called ? called() : 0;
    expect(
        gork_autofill_credentials(backend, view, "ada", "simple") == 1,
        "explicit autofill succeeds on a live view");
    if (called)
        expect(called() == before + 1, "stub records the autofill invocation");
    if (last_user)
        expect(std::string(last_user()) == "ada", "stub records the username");
    if (last_len)
        expect(last_len() == 6, "stub records password length without logging the secret");
    if (last_safe)
        expect(last_safe() == 1, "simple credentials escape safely");

    const char* tricky_user = "user\"name";
    const char* tricky_pass = "p\"a\\ss\n</script>`~";
    expect(
        gork_autofill_credentials(backend, view, tricky_user, tricky_pass) == 1,
        "special-character autofill succeeds");
    if (last_user)
        expect(std::string(last_user()) == tricky_user, "special username is recorded");
    if (last_len)
        expect(
            last_len() == static_cast<int>(std::strlen(tricky_pass)),
            "special password length is recorded");
    if (last_safe)
        expect(last_safe() == 1, "quotes, slashes, newlines, </script>, and backticks escape safely");

    gork_backend_destroy_view(backend, view);
    expect(
        gork_autofill_credentials(backend, view, "ada", "pw") == 0,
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
