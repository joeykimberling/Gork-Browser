use crate::matcher::extract_host;

const TRACKING_PARAMS: &[&str] = &[
    "utm_source",
    "utm_medium",
    "utm_campaign",
    "utm_term",
    "utm_content",
    "utm_id",
    "utm_name",
    "utm_cid",
    "utm_reader",
    "utm_social",
    "fbclid",
    "gclid",
    "gclsrc",
    "dclid",
    "gbraid",
    "wbraid",
    "mc_eid",
    "mc_cid",
    "igshid",
    "msclkid",
    "twclid",
    "yclid",
    "_hsenc",
    "_hsmi",
    "mkt_tok",
    "oly_anon_id",
    "oly_enc_id",
    "vero_id",
    "wickedid",
    "rb_clickid",
];

const BOUNCE_HOSTS: &[&str] = &[
    "bounce-tracker.invalid",
    "l.facebook.com",
    "lm.facebook.com",
    "l.instagram.com",
    "away.vk.com",
    "outbound.mailhop.org",
];

const BOUNCE_QUERY_KEYS: &[&str] = &["url", "u", "q", "redirect", "dest", "destination", "target"];

pub fn is_http_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// Strip known tracking query parameters. Non-tracking parameters stay in order.
pub fn strip_tracking_params(url: &str) -> String {
    if !is_http_url(url) {
        return url.to_string();
    }
    let Some((base, rest)) = url.split_once('?') else {
        return url.to_string();
    };
    let (query, fragment) = rest.split_once('#').unwrap_or((rest, ""));
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| {
            if pair.is_empty() {
                return false;
            }
            let key = pair.split('=').next().unwrap_or(pair);
            let decoded = percent_decode(key).to_ascii_lowercase();
            !TRACKING_PARAMS.iter().any(|name| decoded == *name)
        })
        .collect();
    let mut out = base.to_string();
    if !kept.is_empty() {
        out.push('?');
        out.push_str(&kept.join("&"));
    }
    if !fragment.is_empty() {
        out.push('#');
        out.push_str(fragment);
    }
    out
}

/// Unwrap a bounce-tracker URL when the wrapper host is a known redirector.
pub fn unwrap_bounce_tracker(url: &str) -> String {
    if !is_http_url(url) {
        return url.to_string();
    }
    let Some(host) = extract_host(url) else {
        return url.to_string();
    };
    if !BOUNCE_HOSTS
        .iter()
        .any(|known| host == *known || host.ends_with(&format!(".{known}")))
    {
        return url.to_string();
    }
    let Some((_, rest)) = url.split_once('?') else {
        return url.to_string();
    };
    let query = rest.split('#').next().unwrap_or(rest);
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = percent_decode(key).to_ascii_lowercase();
        if !BOUNCE_QUERY_KEYS.iter().any(|name| key == *name) {
            continue;
        }
        let decoded = percent_decode(value);
        if is_http_url(&decoded) {
            return decoded;
        }
    }
    url.to_string()
}

pub fn rewrite_navigation_url(url: &str) -> String {
    strip_tracking_params(&unwrap_bounce_tracker(url))
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = &value[i + 1..i + 3];
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            other => {
                out.push(other);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn tracking_param_names() -> &'static [&'static str] {
    TRACKING_PARAMS
}
