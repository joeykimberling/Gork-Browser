#include "security_policy.h"

#include <iostream>
#include <string>

namespace {

int g_fails = 0;

void expect(bool cond, const char* msg)
{
    if (!cond) {
        std::cerr << "FAIL: " << msg << "\n";
        ++g_fails;
    }
}

}  // namespace

int main()
{
    expect(gork::motw_should_apply("https://example.com/a.exe"), "https downloads get MOTW");
    expect(!gork::motw_should_apply("file:///tmp/a"), "file downloads skip MOTW");
    expect(!gork::motw_should_apply("gork-ui://library"), "gork-ui downloads skip MOTW");
    const std::string motw = gork::format_zone_identifier(
        "https://example.com/a.exe", "https://example.com/", false);
    expect(motw.find("ZoneId=3") != std::string::npos, "MOTW writes ZoneId=3");
    expect(motw.find("HostUrl=") != std::string::npos, "normal MOTW keeps HostUrl");
    const std::string private_motw =
        gork::format_zone_identifier("https://example.com/a.exe", "https://ref/", true);
    expect(private_motw == "[ZoneTransfer]\r\nZoneId=3\r\n", "private MOTW omits URLs");
    expect(
        gork::sanitize_motw_url("https://ex.com/\r\nZoneId=0") == "https://ex.com/ZoneId=0",
        "MOTW sanitizes CR/LF");

    expect(gork::https_first_exempt_host("localhost"), "localhost is exempt");
    expect(gork::https_first_exempt_host("127.0.0.1"), "loopback is exempt");
    expect(gork::https_first_exempt_host("192.168.1.1"), "RFC1918 is exempt");
    expect(gork::https_first_exempt_host("10.0.0.2"), "10/8 is exempt");
    expect(!gork::https_first_exempt_host("example.com"), "public hosts upgrade");
    expect(
        gork::upgrade_http_url("http://example.com/x", true, false) == "https://example.com/x",
        "HTTPS-First upgrades public HTTP");
    expect(
        gork::upgrade_http_url("http://127.0.0.1/fixture", true, false) == "http://127.0.0.1/fixture",
        "local fixtures stay HTTP");
    expect(
        gork::upgrade_http_url("  http://example.com/x", true, false) == "https://example.com/x",
        "HTTPS-First trims leading whitespace");

    expect(
        gork::blocks_web_to_internal("https://evil.example/", "gork-ui://settings"),
        "web cannot navigate to gork-ui");
    expect(
        gork::blocks_web_to_internal("https://evil.example/", "file:///tmp/x"),
        "web cannot navigate to file");
    expect(
        gork::blocks_web_to_internal("data:text/html,hi", "gork-ui://settings"),
        "data documents cannot open gork-ui");
    expect(
        gork::blocks_web_to_internal("about:blank", "gork-ui://interstitial/back"),
        "about:blank cannot open gork-ui");
    expect(
        gork::blocks_web_to_internal("file:///tmp/x", "gork-ui://certs/select"),
        "arbitrary file documents cannot open gork-ui");
    expect(
        gork::blocks_web_to_internal("", "  gork-ui://permission/allow"),
        "empty origins cannot open gork-ui");
    expect(
        gork::blocks_web_to_internal("https://evil.example/", "  file:///tmp/x"),
        "leading whitespace does not bypass the file lock");
    expect(
        !gork::blocks_web_to_internal("file:///C:/ui/settings.html", "gork-ui://settings/close"),
        "bundled UI pages may emit gork-ui actions");
    expect(
        !gork::blocks_web_to_internal("gork-ui://interstitial/", "gork-ui://interstitial/back"),
        "in-memory interstitial pages may emit gork-ui actions");
    expect(!gork::popup_allowed(true, false), "unsolicited popups are blocked");
    expect(gork::popup_allowed(true, true), "user-gesture popups are allowed");

    if (g_fails) {
        std::cerr << g_fails << " security hardening checks failed\n";
        return 1;
    }
    std::cout << "security_hardening_tests passed\n";
    return 0;
}
