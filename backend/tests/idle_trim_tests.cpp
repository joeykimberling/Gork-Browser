#include "gork_backend.h"

#include <cstdint>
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

GorkBackend* create_backend(const char* profile)
{
    GorkBackendConfig config {};
    config.abi_version = GORK_BACKEND_ABI_VERSION;
    config.user_data_dir = profile;
    config.qa_mode = 1;
    return gork_backend_create(&config);
}

GorkHwnd make_parent()
{
#if defined(_WIN32)
    return CreateWindowExW(
        0,
        L"STATIC",
        L"gork-idle-trim-parent",
        WS_OVERLAPPED,
        0,
        0,
        320,
        240,
        nullptr,
        nullptr,
        GetModuleHandleW(nullptr),
        nullptr);
#else
    return nullptr;
#endif
}

void destroy_parent(GorkHwnd parent)
{
#if defined(_WIN32)
    if (parent)
        DestroyWindow(parent);
#else
    (void)parent;
#endif
}

void tick_ms(GorkBackend* backend, uint32_t total_ms, uint32_t step_ms = 1000)
{
    uint32_t remaining = total_ms;
    while (remaining > 0) {
        const uint32_t step = remaining < step_ms ? remaining : step_ms;
        gork_backend_tick_idle(backend, step);
        remaining -= step;
    }
}

}  // namespace

int main()
{
    void* engine = load_engine();
    expect(engine != nullptr, "stub engine module is loaded");
    auto trim_count = engine ? reinterpret_cast<int (*)()>(engine_sym(engine, "GorkStubTrimMemoryCount"))
                             : nullptr;
    auto reset_count =
        engine ? reinterpret_cast<void (*)()>(engine_sym(engine, "GorkStubResetTrimMemoryCount"))
               : nullptr;
    expect(trim_count != nullptr, "stub exposes GorkStubTrimMemoryCount");
    expect(reset_count != nullptr, "stub exposes GorkStubResetTrimMemoryCount");
    if (!trim_count || !reset_count)
        return 1;

    GorkHwnd parent = make_parent();
#if defined(_WIN32)
    expect(parent != nullptr, "parent window creates");
#endif

    {
        GorkBackend* backend = create_backend("gork-idle-trim-profile");
        expect(backend != nullptr, "backend creates");
        if (!backend)
            return 1;

        reset_count();
        expect(trim_count() == 0, "trim count starts at zero");

        tick_ms(backend, 29'000);
        expect(trim_count() == 0, "1-second ticks below 30s do not call trim_memory");

        gork_backend_tick_idle(backend, 1000);
        expect(trim_count() == 1, "reaching 30s of idle fires trim_memory once");

        tick_ms(backend, 29'000);
        expect(trim_count() == 1, "ticks within the next 30s stay throttled");

        gork_backend_tick_idle(backend, 1000);
        expect(trim_count() == 2, "the following 30s idle window fires trim_memory once more");

        gork_backend_destroy(backend);
    }

    {
        GorkBackend* backend = create_backend("gork-idle-trim-invalid-profile");
        expect(backend != nullptr, "invalid-view backend creates");
        if (!backend)
            return 1;
        reset_count();

        gork_backend_sleep_view(backend, nullptr);
        expect(trim_count() == 0, "sleeping a null view does not fire trim_memory");

        gork_backend_sleep_view(backend, reinterpret_cast<GorkHwnd>(static_cast<uintptr_t>(0x51ee)));
        expect(trim_count() == 0, "sleeping a bogus view handle does not fire trim_memory");

        gork_backend_destroy(backend);
    }

    {
        GorkBackend* backend = create_backend("gork-idle-trim-manual-sleep-profile");
        expect(backend != nullptr, "manual-sleep backend creates");
        if (!backend)
            return 1;
        reset_count();

        GorkHwnd first = gork_backend_create_view(backend, parent, "https://kagi.com", nullptr);
        GorkHwnd second = gork_backend_create_view(backend, parent, "https://example.com", nullptr);
        GorkHwnd third = gork_backend_create_view(backend, parent, "https://example.org", nullptr);
        expect(first && second && third, "manual-sleep views create");

        gork_backend_sleep_view(backend, first);
        expect(gork_backend_view_is_sleeping(backend, first) != 0, "first manual sleep succeeds");
        expect(trim_count() == 1, "first real manual sleep transition fires trim_memory once");

        gork_backend_sleep_view(backend, first);
        expect(trim_count() == 1, "sleeping an already-sleeping view does not fire trim_memory");

        gork_backend_tick_idle(backend, 1000);
        gork_backend_sleep_view(backend, second);
        expect(gork_backend_view_is_sleeping(backend, second) != 0, "second view sleeps");
        expect(trim_count() == 1, "sleeping a second view within 30s stays throttled");

        for (int i = 0; i < 30; ++i) {
            gork_backend_tick_idle(backend, 1000);
            gork_backend_set_view_focused(backend, third, 1);
        }
        const int before_third_sleep = trim_count();
        gork_backend_sleep_view(backend, third);
        expect(gork_backend_view_is_sleeping(backend, third) != 0, "third view sleeps after cooldown");
        expect(trim_count() == before_third_sleep + 1,
               "after 30s elapses, another sleep transition fires trim_memory again");

        gork_backend_destroy_view(backend, first);
        gork_backend_destroy_view(backend, second);
        gork_backend_destroy_view(backend, third);
        gork_backend_destroy(backend);
    }

    {
        GorkBackend* backend = create_backend("gork-idle-trim-auto-sleep-profile");
        expect(backend != nullptr, "auto-sleep backend creates");
        if (!backend)
            return 1;
        reset_count();
        gork_backend_set_idle_threshold_ms(backend, 50);

        GorkHwnd first = gork_backend_create_view(backend, parent, "https://kagi.com", nullptr);
        GorkHwnd second = gork_backend_create_view(backend, parent, "https://example.com", nullptr);
        GorkHwnd active = gork_backend_create_view(backend, parent, "https://example.org", nullptr);
        expect(first && second && active, "auto-sleep views create");

        gork_backend_set_view_focused(backend, first, 0);
        gork_backend_set_view_focused(backend, active, 1);
        gork_backend_tick_idle(backend, 50);
        expect(gork_backend_view_is_sleeping(backend, first) != 0, "first inactive tab auto-sleeps");
        expect(trim_count() == 1, "first auto-sleep transition fires trim_memory once");

        gork_backend_set_view_focused(backend, second, 0);
        gork_backend_tick_idle(backend, 50);
        expect(gork_backend_view_is_sleeping(backend, second) != 0, "second inactive tab auto-sleeps");
        expect(trim_count() == 1, "consecutive auto-sleeps within 30s respect the cooldown");

        gork_backend_destroy_view(backend, first);
        gork_backend_destroy_view(backend, second);
        gork_backend_destroy_view(backend, active);
        gork_backend_destroy(backend);
    }

    {
        GorkBackend* backend = create_backend("gork-idle-trim-activity-profile");
        expect(backend != nullptr, "activity backend creates");
        if (!backend)
            return 1;
        reset_count();

        GorkHwnd view = gork_backend_create_view(backend, parent, "https://kagi.com", nullptr);
        GorkHwnd other = gork_backend_create_view(backend, parent, "https://example.com", nullptr);
        expect(view && other, "activity views create");

        tick_ms(backend, 29'000);
        expect(trim_count() == 0, "29s idle before activity does not trim");
        expect(gork_backend_load_url(backend, view, "https://example.com") == 1, "load_url starts");
        tick_ms(backend, 29'000);
        expect(trim_count() == 0, "load_url resets the 30s idle timer");
        gork_backend_tick_idle(backend, 1000);
        expect(trim_count() == 1, "idle trim fires 30s after load_url");

        tick_ms(backend, 29'000);
        expect(trim_count() == 1, "29s after the previous trim stays throttled");
        gork_backend_set_view_focused(backend, view, 1);
        tick_ms(backend, 29'000);
        expect(trim_count() == 1, "focus resets the 30s idle timer");
        gork_backend_tick_idle(backend, 1000);
        expect(trim_count() == 2, "idle trim fires 30s after focus");

        gork_backend_sleep_view(backend, other);
        tick_ms(backend, 30'000);
        const int before_wake = trim_count();
        tick_ms(backend, 29'000);
        GorkHwnd woken = gork_backend_wake_view_hwnd(backend, other);
        expect(woken != nullptr, "wake returns a live view");
        tick_ms(backend, 29'000);
        expect(trim_count() == before_wake, "wake_view_hwnd resets the 30s idle timer");
        gork_backend_tick_idle(backend, 1000);
        expect(trim_count() == before_wake + 1, "idle trim fires 30s after wake");

        gork_backend_destroy_view(backend, view);
        gork_backend_destroy_view(backend, woken);
        gork_backend_destroy(backend);
    }

    destroy_parent(parent);

    if (g_fails) {
        std::cerr << g_fails << " idle trim checks failed\n";
        return 1;
    }
    std::cout << "idle_trim_tests passed\n";
    return 0;
}
