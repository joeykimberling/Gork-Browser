//! Local HTML for TLS, HTTPS-First, certificate, and permission interstitials.

use crate::csp::GORK_UI_CSP_META;

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn page(title: &str, body: &str) -> String {
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">{csp}<title>{title}</title>\
         <style>body{{font:15px 'Segoe UI',sans-serif;margin:32px;background:#f4f6fa;color:#15141a}}\
         .card{{max-width:560px;padding:20px 22px;border-radius:16px;background:#fff;box-shadow:0 8px 30px rgba(0,0,0,.08)}}\
         button{{margin-right:8px;padding:8px 12px;border-radius:10px;border:0;cursor:pointer}}\
         .primary{{background:#15ce6a}}</style></head><body><div class=\"card\">{body}</div></body></html>",
        csp = GORK_UI_CSP_META,
        title = escape(title),
        body = body
    )
}

pub fn tls_interstitial_html(
    host: &str,
    reason: &str,
    subject: &str,
    issuer: &str,
    dates: &str,
) -> String {
    page(
        "Connection is not private",
        &format!(
            "<h1>Connection is not private</h1>\
             <p>Gork Browser refused to bypass a TLS certificate error.</p>\
             <p><strong>Host:</strong> {host}</p>\
             <p><strong>Reason:</strong> {reason}</p>\
             <p><strong>Subject:</strong> {subject}</p>\
             <p><strong>Issuer:</strong> {issuer}</p>\
             <p><strong>Dates:</strong> {dates}</p>\
             <p><button class=\"primary\" onclick=\"location.href='gork-ui://interstitial/back'\">Go Back</button></p>",
            host = escape(host),
            reason = escape(reason),
            subject = escape(subject),
            issuer = escape(issuer),
            dates = escape(dates),
        ),
    )
}

pub fn https_fallback_html(http_url: &str) -> String {
    https_fallback_html_with_http(http_url, true)
}

pub fn https_fallback_html_with_http(http_url: &str, allow_http: bool) -> String {
    let continue_http = if allow_http {
        "<button class=\"primary\" onclick=\"location.href='gork-ui://interstitial/continue-http'\">Continue to HTTP (this session only)</button>"
    } else {
        ""
    };
    page(
        "HTTPS is unavailable",
        &format!(
            "<h1>This site did not load over HTTPS</h1>\
             <p>HTTPS-First Mode could not open a secure connection.</p>\
             <p>{url}</p>\
             <p><button onclick=\"location.href='gork-ui://interstitial/back'\">Go Back</button>\
             {continue_http}</p>",
            url = escape(http_url)
        ),
    )
}

pub fn permission_prompt_html(origin: &str, kind: &str) -> String {
    page(
        "Site permission",
        &format!(
            "<h1>Allow {kind}?</h1>\
             <p>{origin} wants to use {kind}.</p>\
             <p><button onclick=\"location.href='gork-ui://permission/deny'\">Deny</button>\
             <button class=\"primary\" onclick=\"location.href='gork-ui://permission/allow'\">Allow</button></p>",
            origin = escape(origin),
            kind = escape(kind)
        ),
    )
}

pub fn cert_picker_html(origin: &str, rows: &[(String, String, String, String, bool)]) -> String {
    let mut list = String::new();
    for (sha1, cn, issuer, expiry, hardware) in rows {
        let badge = if *hardware {
            " · Smart Card / Hardware"
        } else {
            ""
        };
        list.push_str(&format!(
            "<p><button onclick=\"location.href='gork-ui://certs/select?thumb={thumb}'\">{cn}</button>\
             <br><span>{issuer} · expires {expiry}{badge}</span></p>",
            thumb = escape(sha1),
            cn = escape(cn),
            issuer = escape(issuer),
            expiry = escape(expiry),
        ));
    }
    if list.is_empty() {
        list.push_str(
            "<p>No matching client certificates were found in the Windows Personal store.</p>",
        );
    }
    page(
        "Select a certificate",
        &format!(
            "<h1>Select a certificate</h1><p>{origin} requested a client certificate.</p>{list}\
             <p><button onclick=\"location.href='gork-ui://certs/cancel'\">Cancel</button></p>",
            origin = escape(origin)
        ),
    )
}
