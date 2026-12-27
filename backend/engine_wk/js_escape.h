#pragma once

#include <cstdio>
#include <string>

// JSON-escape a UTF-8 string, including surrounding quotes. Escapes `\`, `"`,
// control chars, `<`, `>`, `/`, U+2028, and U+2029 so passwords cannot break
// out of a JavaScript string literal.
inline std::string gork_json_escape(const std::string& input)
{
    std::string out;
    out.push_back('"');
    for (size_t i = 0; i < input.size();) {
        const unsigned char c = static_cast<unsigned char>(input[i]);
        if (c == 0xE2 && i + 2 < input.size()
            && static_cast<unsigned char>(input[i + 1]) == 0x80
            && (static_cast<unsigned char>(input[i + 2]) == 0xA8
                || static_cast<unsigned char>(input[i + 2]) == 0xA9)) {
            out += (static_cast<unsigned char>(input[i + 2]) == 0xA8) ? "\\u2028" : "\\u2029";
            i += 3;
            continue;
        }
        switch (c) {
        case '\\':
            out += "\\\\";
            break;
        case '"':
            out += "\\\"";
            break;
        case '\b':
            out += "\\b";
            break;
        case '\f':
            out += "\\f";
            break;
        case '\n':
            out += "\\n";
            break;
        case '\r':
            out += "\\r";
            break;
        case '\t':
            out += "\\t";
            break;
        case '<':
            out += "\\u003C";
            break;
        case '>':
            out += "\\u003E";
            break;
        case '/':
            out += "\\/";
            break;
        default:
            if (c < 0x20) {
                char buf[8];
                std::snprintf(buf, sizeof(buf), "\\u%04X", c);
                out += buf;
            } else {
                out.push_back(static_cast<char>(c));
            }
            break;
        }
        ++i;
    }
    out.push_back('"');
    return out;
}

inline bool gork_json_escape_is_safe(const std::string& escaped)
{
    if (escaped.size() < 2 || escaped.front() != '"' || escaped.back() != '"')
        return false;
    if (escaped.find("</") != std::string::npos)
        return false;
    if (escaped.find('\n') != std::string::npos || escaped.find('\r') != std::string::npos)
        return false;
    bool escape = false;
    for (size_t i = 1; i + 1 < escaped.size(); ++i) {
        const unsigned char c = static_cast<unsigned char>(escaped[i]);
        if (escape) {
            escape = false;
            continue;
        }
        if (c == '\\') {
            escape = true;
            continue;
        }
        if (c == '"' || c < 0x20)
            return false;
    }
    return !escape;
}

inline std::string gork_autofill_script(const std::string& username, const std::string& password)
{
    const std::string user = gork_json_escape(username);
    const std::string pass = gork_json_escape(password);
    std::string script;
    script += "(function(){try{";
    script += "var u=";
    script += user;
    script += ";var p=";
    script += pass;
    script += ";";
    script += "function setNative(el,v){if(!el)return;";
    script += "var proto=window.HTMLInputElement&&HTMLInputElement.prototype;";
    script += "var desc=proto&&Object.getOwnPropertyDescriptor(proto,'value');";
    script += "if(desc&&desc.set)desc.set.call(el,v);else el.value=v;";
    script += "el.dispatchEvent(new Event('input',{bubbles:true}));";
    script += "el.dispatchEvent(new Event('change',{bubbles:true}));}";
    script += "var pw=document.querySelector('input[type=\"password\"]');";
    script += "if(!pw)return;";
    script += "var user=null;var form=pw.form||document;";
    script += "var nodes=form.querySelectorAll('input');";
    script += "for(var i=0;i<nodes.length;i++){var el=nodes[i];";
    script += "if(el===pw)break;";
    script += "var t=(el.type||'').toLowerCase();";
    script += "var ac=(el.autocomplete||'').toLowerCase();";
    script += "if(t==='text'||t==='email'||t==='tel'||t==='username'||ac==='username'||ac==='email')user=el;}";
    script += "if(!user){var prev=pw.previousElementSibling;";
    script += "while(prev){if(prev.tagName==='INPUT'){user=prev;break;}prev=prev.previousElementSibling;}}";
    script += "setNative(user,u);setNative(pw,p);";
    script += "}catch(e){}})();";
    return script;
}
