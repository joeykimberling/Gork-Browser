#include "gork_backend.h"

#include <chrono>
#include <iostream>
#include <mutex>
#include <string>
#include <thread>

#if defined(_WIN32)
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  include <windows.h>
#endif

namespace {

int g_fails = 0;
std::mutex g_mu;
int g_kind = 0;
std::string g_payload;
uint64_t g_request_id = 0;

void expect(bool cond, const char* msg)
{
    if (!cond) {
        std::cerr << "FAIL: " << msg << "\n";
        ++g_fails;
    }
}

void on_security(void*, GorkHwnd, int kind, const char* payload)
{
    std::lock_guard<std::mutex> lock(g_mu);
    g_kind = kind;
    g_payload = payload ? payload : "";
    g_request_id = 0;
    const auto first = g_payload.find('\n');
    if (first != std::string::npos) {
        const auto second = g_payload.find('\n', first + 1);
        const std::string id = g_payload.substr(first + 1, second == std::string::npos ? std::string::npos : second - first - 1);
        try {
            g_request_id = std::stoull(id);
        } catch (...) {
            g_request_id = 0;
        }
    }
}

bool wait_for_challenge(int timeout_ms)
{
    const auto deadline = std::chrono::steady_clock::now() + std::chrono::milliseconds(timeout_ms);
    while (std::chrono::steady_clock::now() < deadline) {
        {
            std::lock_guard<std::mutex> lock(g_mu);
            if (g_kind == 1 && g_request_id != 0)
                return true;
        }
        std::this_thread::sleep_for(std::chrono::milliseconds(10));
    }
    return false;
}

}  // namespace

int main()
{
    GorkBackendConfig config {};
    config.abi_version = GORK_BACKEND_ABI_VERSION;
    config.user_data_dir = "gork-client-cert-profile";
    config.qa_mode = 1;
    GorkBackend* backend = gork_backend_create(&config);
    expect(backend != nullptr, "backend creates");
    if (!backend)
        return 1;

    expect(gork_backend_abi_version() == 2, "ABI stays at version 2");
    expect(
        gork_backend_client_certificate_mtls_available(backend) == 1,
        "stub engine reports client-certificate mTLS capability");

    GorkHwnd parent = nullptr;
#if defined(_WIN32)
    parent = CreateWindowExW(
        0, L"STATIC", L"gork-cert-parent", WS_OVERLAPPED, 0, 0, 320, 240, nullptr, nullptr,
        GetModuleHandleW(nullptr), nullptr);
#endif

    gork_backend_set_security_callback(backend, &on_security, nullptr);
    GorkViewCallbacks callbacks {};
    GorkHwnd view = gork_backend_create_view(backend, parent, "about:blank", &callbacks);
    expect(view != nullptr, "view creates");

    expect(gork_backend_load_url(backend, view, "https://cac.gork.test/") == 1, "CAC test URL starts");
    expect(wait_for_challenge(1000), "stub emits client-certificate challenge");
    uint64_t request_id = 0;
    {
        std::lock_guard<std::mutex> lock(g_mu);
        request_id = g_request_id;
        expect(g_payload.find("cac.gork.test") == 0, "challenge payload includes host");
        expect(g_payload.find("DOD ID CA-59") != std::string::npos, "challenge payload includes CA issuer hints");
        expect(g_payload.find("\n1") != std::string::npos, "challenge payload reports patched/stub capability");
    }

    expect(
        gork_backend_security_respond(backend, request_id, 1, "not-a-thumbprint") == 0,
        "invalid thumbprint fails closed");

    {
        std::lock_guard<std::mutex> lock(g_mu);
        g_kind = 0;
        g_request_id = 0;
        g_payload.clear();
    }
    expect(gork_backend_load_url(backend, view, "https://cac.gork.test/login") == 1, "second CAC load starts");
    expect(wait_for_challenge(1000), "second challenge arrives");
    {
        std::lock_guard<std::mutex> lock(g_mu);
        request_id = g_request_id;
    }
    expect(
        gork_backend_security_respond(backend, request_id, 0, "") == 0,
        "cancel fails closed");

    {
        std::lock_guard<std::mutex> lock(g_mu);
        g_kind = 0;
        g_request_id = 0;
        g_payload.clear();
    }
    expect(gork_backend_load_url(backend, view, "https://cac.gork.test/ok") == 1, "third CAC load starts");
    expect(wait_for_challenge(1000), "third challenge arrives");
    {
        std::lock_guard<std::mutex> lock(g_mu);
        request_id = g_request_id;
    }
    expect(
        gork_backend_security_respond(
            backend, request_id, 1, "AABBCCDDEEFF00112233445566778899AABBCCDD")
            == 1,
        "C-ABI round-trip accepts a 40-character SHA-1 thumbprint");

    {
        std::lock_guard<std::mutex> lock(g_mu);
        g_kind = 0;
        g_request_id = 0;
        g_payload.clear();
    }
    expect(gork_backend_load_url(backend, view, "https://cac.gork.test/drop") == 1, "pending CAC load starts");
    expect(wait_for_challenge(1000), "pending challenge arrives before view destroy");
    {
        std::lock_guard<std::mutex> lock(g_mu);
        request_id = g_request_id;
    }
    gork_backend_destroy_view(backend, view);
    expect(
        gork_backend_security_respond(backend, request_id, 1, "AABBCCDDEEFF00112233445566778899AABBCCDD")
            == 0,
        "destroyed view drops the pending client-certificate challenge");

    view = gork_backend_create_view(backend, parent, "about:blank", &callbacks);
    expect(view != nullptr, "view recreates after pending challenge drain");
    {
        std::lock_guard<std::mutex> lock(g_mu);
        g_kind = 0;
        g_request_id = 0;
        g_payload.clear();
    }
    gork_backend_set_security_callback(backend, nullptr, nullptr);
    expect(gork_backend_load_url(backend, view, "https://cac.gork.test/nocb") == 1, "CAC load without callback starts");
    expect(
        !wait_for_challenge(200),
        "missing security callback fails closed without emitting a hanging challenge");

    gork_backend_destroy_view(backend, view);
    gork_backend_destroy(backend);
#if defined(_WIN32)
    if (parent)
        DestroyWindow(parent);
#endif

    if (g_fails) {
        std::cerr << g_fails << " client cert mTLS checks failed\n";
        return 1;
    }
    std::cout << "client_cert_mtls_tests passed\n";
    return 0;
}
