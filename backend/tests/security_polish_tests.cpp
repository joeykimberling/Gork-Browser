#include "js_escape.h"
#include "secure_zero.h"

#include <cstring>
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
    char secret[] = "super-secret-password";
    gork_secure_zero(secret, sizeof(secret) - 1);
    expect(std::memcmp(secret, "\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0", 20) == 0,
           "gork_secure_zero clears plaintext password bytes");

    std::string token = "totp-secret-value";
    gork_secure_zero_string(token);
    expect(token.empty(), "gork_secure_zero_string clears and empties the secret");

    const std::string script =
        gork_autofill_script("ada", "p@ss", "https://example.com");
    expect(script.find("isVisible") != std::string::npos, "autofill script has isVisible");
    expect(script.find("offsetParent===null") != std::string::npos,
           "visibility guard rejects offsetParent===null unless position is fixed");
    expect(script.find("s.position!=='fixed'") != std::string::npos,
           "fixed-position inputs remain eligible");
    expect(script.find("node.parentElement") != std::string::npos,
           "visibility guard walks ancestor elements");
    expect(script.find("node.nodeType===1") != std::string::npos,
           "ancestor walk stays on element nodes");
    expect(script.find("display==='none'") != std::string::npos, "ancestor display:none is rejected");
    expect(script.find("visibility==='hidden'") != std::string::npos,
           "ancestor visibility:hidden is rejected");
    expect(script.find("visibility==='collapse'") != std::string::npos,
           "ancestor visibility:collapse is rejected");
    expect(script.find("node.hidden===true") != std::string::npos, "ancestor hidden=true is rejected");

    if (g_fails) {
        std::cerr << g_fails << " security polish checks failed\n";
        return 1;
    }
    std::cout << "security_polish_tests passed\n";
    return 0;
}
