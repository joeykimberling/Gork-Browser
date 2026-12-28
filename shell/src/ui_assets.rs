//! Bundled local HTML/CSS for WebKit2 glass modals. Zero network.

use std::fs;
use std::path::{Path, PathBuf};

const GLASS_CSS: &str = include_str!("../assets/ui/glass.css");
const SETTINGS_HTML: &str = include_str!("../assets/ui/settings.html");
const ASK_GORK_HTML: &str = include_str!("../assets/ui/ask-gork.html");
const LIBRARY_HTML: &str = include_str!("../assets/ui/library.html");
const LIQUID_GLASS_JS: &str = include_str!("../assets/liquidglass/liquid-glass.js");
const LIQUID_GLASS_LICENSE: &str = include_str!("../assets/liquidglass/LICENSE");

pub const SETTINGS_CALLBACK_TAB_ID: u64 = u64::MAX - 2;

pub fn ui_dir(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join("ui")
}

pub fn write_bundled_ui(user_data_dir: &Path) -> std::io::Result<PathBuf> {
    let dir = ui_dir(user_data_dir);
    fs::create_dir_all(&dir)?;
    fs::create_dir_all(user_data_dir.join("liquidglass"))?;
    fs::write(dir.join("glass.css"), GLASS_CSS)?;
    fs::write(dir.join("settings.html"), SETTINGS_HTML)?;
    fs::write(dir.join("ask-gork.html"), ASK_GORK_HTML)?;
    fs::write(dir.join("library.html"), LIBRARY_HTML)?;
    fs::write(
        user_data_dir.join("liquidglass").join("liquid-glass.js"),
        LIQUID_GLASS_JS,
    )?;
    fs::write(
        user_data_dir.join("liquidglass").join("LICENSE"),
        LIQUID_GLASS_LICENSE,
    )?;
    Ok(dir)
}

pub fn file_url(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    if raw.starts_with('/') {
        format!("file://{raw}")
    } else {
        format!("file:///{raw}")
    }
}

pub fn settings_page_url(user_data_dir: &Path, boot_js: &str) -> String {
    let dir = ui_dir(user_data_dir);
    let html = SETTINGS_HTML.replace(
        "<script src=\"../liquidglass/liquid-glass.js\"></script>",
        &format!("<script>{boot_js}</script>\n  <script src=\"../liquidglass/liquid-glass.js\"></script>"),
    );
    let path = dir.join("settings-live.html");
    let _ = fs::write(&path, html);
    file_url(&path)
}

pub fn ask_gork_page_url(user_data_dir: &Path) -> String {
    let path = ui_dir(user_data_dir).join("ask-gork.html");
    let _ = fs::remove_file(ui_dir(user_data_dir).join("ask-gork-live.html"));
    file_url(&path)
}

pub fn library_page_url(user_data_dir: &Path) -> String {
    let path = ui_dir(user_data_dir).join("library.html");
    let _ = fs::remove_file(ui_dir(user_data_dir).join("library-live.html"));
    file_url(&path)
}

pub type GorkUiAction = (String, String, Vec<(String, String)>);

pub fn parse_gork_ui(url: &str) -> Option<GorkUiAction> {
    let rest = url.strip_prefix("gork-ui://")?;
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let (host, action) = path.split_once('/').unwrap_or((path, ""));
    let mut pairs = Vec::new();
    if !query.is_empty() {
        for part in query.split('&') {
            let (k, v) = part.split_once('=').unwrap_or((part, ""));
            pairs.push((decode(k), decode(v)));
        }
    }
    Some((host.to_string(), action.to_string(), pairs))
}

pub fn query_get<'a>(pairs: &'a [(String, String)], key: &str) -> &'a str {
    pairs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
        .unwrap_or("")
}

fn decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = &input[i + 1..i + 3];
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

pub fn js_string(value: &str) -> String {
    let mut out = String::from("\"");
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '<' => out.push_str("\\u003c"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}
