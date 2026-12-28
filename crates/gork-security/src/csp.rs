//! Strict Content-Security-Policy for every `gork-ui://` document.

/// Required CSP tokens. `'self'` is added so bundled `glass.css` and
/// `liquid-glass.js` still load from the local UI directory.
pub const GORK_UI_CSP: &str = "default-src 'none'; style-src 'unsafe-inline' 'self'; script-src 'unsafe-inline' 'self'; img-src data: 'self'; connect-src 'none'";

pub const GORK_UI_CSP_META: &str = "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline' 'self'; script-src 'unsafe-inline' 'self'; img-src data: 'self'; connect-src 'none'\">";

pub fn html_has_strict_csp(html: &str) -> bool {
    html.contains("Content-Security-Policy")
        && html.contains("default-src 'none'")
        && html.contains("connect-src 'none'")
        && html.contains("script-src")
        && html.contains("style-src")
}

pub fn inject_strict_csp(html: &str) -> String {
    if html_has_strict_csp(html) {
        return html.to_string();
    }
    if let Some(index) = html.find("<head>") {
        let insert_at = index + "<head>".len();
        let mut out = String::with_capacity(html.len() + GORK_UI_CSP_META.len() + 1);
        out.push_str(&html[..insert_at]);
        out.push('\n');
        out.push_str("  ");
        out.push_str(GORK_UI_CSP_META);
        out.push_str(&html[insert_at..]);
        return out;
    }
    format!("{GORK_UI_CSP_META}\n{html}")
}
