use adblock::Engine;

/// Build a document-start user script that injects cosmetic CSS for one origin.
pub fn cosmetic_user_script(origin_host: &str, css: &str) -> String {
    let host = json_escape(origin_host);
    let css = json_escape(css);
    format!(
        "(function(){{try{{var h=(location.hostname||'').toLowerCase();if(h!=={host}&&h.slice(-( {host}.length+1))!==('.'+{host}))return;\
var id='gork-shield-css';var prev=document.getElementById(id);if(prev)prev.remove();\
if(!{css})return;var s=document.createElement('style');s.id=id;s.setAttribute('data-gork-shield','1');\
s.textContent={css};(document.documentElement||document.head||document.body).appendChild(s);}}catch(e){{}}}})();"
    )
}

pub fn cosmetic_css_for_url(engine: &Engine, url: &str) -> String {
    cosmetic_css_for_url_with_lists(engine, url, &[])
}

pub fn cosmetic_css_for_url_with_lists(engine: &Engine, url: &str, lists: &[&str]) -> String {
    let resources = engine.url_cosmetic_resources(url);
    let mut selectors: Vec<String> = resources.hide_selectors.into_iter().collect();
    selectors.extend(generic_hide_selectors(lists, url));
    let exceptions = cosmetic_exceptions(lists, url);
    selectors.retain(|selector| !exceptions.iter().any(|item| item == selector));
    selectors.sort();
    selectors.dedup();
    if selectors.is_empty() {
        return String::new();
    }
    let mut css = String::new();
    for selector in selectors {
        if !selector_is_safe(&selector) {
            continue;
        }
        css.push_str(&selector);
        css.push_str("{display:none!important;}");
    }
    css
}

/// Document-start hide rules. Generic `##.class` selectors are injected immediately
/// so first paint does not wait for a class/id scan.
pub fn generic_hide_selectors(lists: &[&str], url: &str) -> Vec<String> {
    let host = crate::extract_host(url).unwrap_or_default();
    let mut selectors = Vec::new();
    for list in lists {
        for raw in list.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('!') || line.contains("#?#") {
                continue;
            }
            if line.contains("#@#") {
                continue;
            }
            let Some((prefix, selector)) = line.split_once("##") else {
                continue;
            };
            if selector.is_empty() || !selector_is_safe(selector) {
                continue;
            }
            if cosmetic_prefix_matches(&host, prefix) {
                selectors.push(selector.to_string());
            }
        }
    }
    selectors
}

pub fn cosmetic_exceptions(lists: &[&str], url: &str) -> Vec<String> {
    let host = crate::extract_host(url).unwrap_or_default();
    let mut selectors = Vec::new();
    for list in lists {
        for raw in list.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('!') {
                continue;
            }
            let Some((prefix, selector)) = line.split_once("#@#") else {
                continue;
            };
            if selector.is_empty() || !selector_is_safe(selector) {
                continue;
            }
            if cosmetic_prefix_matches(&host, prefix) {
                selectors.push(selector.to_string());
            }
        }
    }
    selectors
}

fn cosmetic_prefix_matches(host: &str, prefix: &str) -> bool {
    let prefix = prefix.trim();
    if prefix.is_empty() {
        return true;
    }
    let mut included = false;
    let mut saw_include = false;
    for raw in prefix.split(',') {
        let domain = raw.trim();
        if domain.is_empty() {
            continue;
        }
        if let Some(excluded) = domain.strip_prefix('~') {
            if host_matches_cosmetic_domain(host, excluded) {
                return false;
            }
            continue;
        }
        saw_include = true;
        if host_matches_cosmetic_domain(host, domain) {
            included = true;
        }
    }
    if saw_include {
        included
    } else {
        true
    }
}

fn host_matches_cosmetic_domain(host: &str, domain: &str) -> bool {
    let domain = domain.trim().trim_start_matches('.').to_ascii_lowercase();
    if domain.is_empty() {
        return true;
    }
    host == domain || host.ends_with(&format!(".{domain}"))
}

pub fn selector_is_safe(selector: &str) -> bool {
    let trimmed = selector.trim();
    if trimmed.is_empty() || trimmed.len() > 512 {
        return false;
    }
    !trimmed.contains(['{', '}', '<', '>', ';'])
        && !trimmed.to_ascii_lowercase().contains("expression")
        && !trimmed.contains("url(")
}

fn json_escape(value: &str) -> String {
    let mut out = String::from("\"");
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
