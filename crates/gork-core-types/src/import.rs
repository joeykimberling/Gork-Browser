//! 100% local browser-data import. Zero network. http(s) URLs only.

use serde_json::Value;

use crate::bookmarks::BookmarkStore;
use crate::feeds::decode_xml_text;
use crate::site_origin::url_is_http_or_https;

pub const IMPORT_MAX_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedBookmark {
    pub title: String,
    pub url: String,
    pub folder: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedPassword {
    pub origin: String,
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportError {
    Empty,
    TooLarge,
    Malformed,
    UnsafePath,
}

pub fn check_import_bytes(len: usize) -> Result<(), ImportError> {
    if len == 0 {
        Err(ImportError::Empty)
    } else if len > IMPORT_MAX_BYTES {
        Err(ImportError::TooLarge)
    } else {
        Ok(())
    }
}

/// Reject path traversal and empty paths before reading an import file.
pub fn safe_import_path(path: &str) -> Result<(), ImportError> {
    let trimmed = path.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return Err(ImportError::UnsafePath);
    }
    if trimmed.contains("..") {
        return Err(ImportError::UnsafePath);
    }
    Ok(())
}

pub fn parse_netscape_bookmarks(html: &str) -> Result<Vec<ImportedBookmark>, ImportError> {
    check_import_bytes(html.len())?;
    let mut out = Vec::new();
    let mut folders: Vec<String> = Vec::new();
    let lower = html.to_ascii_lowercase();
    let mut i = 0;
    while i < html.len() {
        let Some(rest) = lower.get(i..) else {
            break;
        };
        if let Some(rel) = rest.find('<') {
            i += rel;
        } else {
            break;
        }
        if i >= html.len() || !html.is_char_boundary(i) {
            break;
        }
        if starts_with_ascii(&lower, i, "<h3") {
            let Some(tag_end) = find_byte_after(html, i, b'>') else {
                break;
            };
            if let Some(close) = find_ascii_after(&lower, tag_end, "</h3>") {
                if let Some(raw) = safe_slice(html, tag_end, close) {
                    let name = decode_html_entities(raw.trim());
                    if !name.is_empty() {
                        folders.push(name);
                    }
                }
                i = close.saturating_add(5).min(html.len());
                continue;
            }
            i = tag_end;
            continue;
        }
        if starts_with_ascii(&lower, i, "</dl") {
            folders.pop();
            i = i.saturating_add(4).min(html.len());
            continue;
        }
        if starts_with_ascii(&lower, i, "<a ")
            || starts_with_ascii(&lower, i, "<a\n")
            || starts_with_ascii(&lower, i, "<a\t")
        {
            let Some(tag_end) = find_gt(html, i) else {
                return Err(ImportError::Malformed);
            };
            let Some(tag) = safe_slice(html, i, tag_end) else {
                return Err(ImportError::Malformed);
            };
            let href = html_attr(tag, "href").unwrap_or_default();
            let close = find_ascii_after(&lower, tag_end.saturating_add(1), "</a>");
            let title_end = close.unwrap_or(html.len());
            let title = safe_slice(html, tag_end.saturating_add(1), title_end)
                .map(|raw| decode_html_entities(raw.trim()))
                .unwrap_or_default();
            if let Some(url) = sanitize_bookmark_url(&href) {
                out.push(ImportedBookmark {
                    title: if title.is_empty() { url.clone() } else { title },
                    url,
                    folder: folder_path(&folders),
                });
            }
            i = match close {
                Some(end) => end.saturating_add(4).min(html.len()),
                None => html.len(),
            };
            continue;
        }
        i = next_char_boundary(html, i);
    }
    Ok(out)
}

pub fn parse_chromium_bookmarks(json: &str) -> Result<Vec<ImportedBookmark>, ImportError> {
    check_import_bytes(json.len())?;
    let value: Value = serde_json::from_str(json).map_err(|_| ImportError::Malformed)?;
    let roots = value.get("roots").ok_or(ImportError::Malformed)?;
    let mut out = Vec::new();
    for key in ["bookmark_bar", "other", "synced"] {
        if let Some(node) = roots.get(key) {
            walk_chromium_node(node, None, &mut out);
        }
    }
    Ok(out)
}

fn walk_chromium_node(node: &Value, folder: Option<String>, out: &mut Vec<ImportedBookmark>) {
    let kind = node.get("type").and_then(Value::as_str).unwrap_or("");
    if kind == "url" {
        let url = node.get("url").and_then(Value::as_str).unwrap_or("");
        if let Some(safe) = sanitize_bookmark_url(url) {
            let title = node
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(&safe)
                .to_string();
            out.push(ImportedBookmark {
                title,
                url: safe,
                folder: folder.clone(),
            });
        }
        return;
    }
    let name = node
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let next_folder = if name.is_empty() {
        folder
    } else {
        Some(match folder {
            Some(parent) => format!("{parent}/{name}"),
            None => name,
        })
    };
    if let Some(children) = node.get("children").and_then(Value::as_array) {
        for child in children {
            walk_chromium_node(child, next_folder.clone(), out);
        }
    }
}

pub fn apply_imported_bookmarks(store: &mut BookmarkStore, items: &[ImportedBookmark]) -> usize {
    let mut added = 0;
    for item in items {
        if store.find(&item.url).is_some() {
            continue;
        }
        if store.add_bookmark(&item.url, &item.title, item.folder.as_deref()) {
            added += 1;
        }
    }
    added
}

pub fn parse_password_csv(csv: &str) -> Result<Vec<ImportedPassword>, ImportError> {
    check_import_bytes(csv.len())?;
    let text = csv.strip_prefix('\u{feff}').unwrap_or(csv);
    if text.trim().is_empty() {
        return Err(ImportError::Empty);
    }
    let rows = parse_rfc4180(text);
    let mut rows = rows.into_iter();
    let header = rows.next().ok_or(ImportError::Malformed)?;
    let columns = PasswordColumns::from_header(&header).ok_or(ImportError::Malformed)?;
    let mut out = Vec::new();
    let mut seen = Vec::new();
    for row in rows {
        if row.iter().all(|cell| cell.trim().is_empty()) {
            continue;
        }
        let url = columns.get(&row, columns.url).unwrap_or("").trim();
        let username = columns.get(&row, columns.username).unwrap_or("").trim();
        let password = columns.get(&row, columns.password).unwrap_or("");
        let Some(origin) = password_origin(url) else {
            continue;
        };
        if password.is_empty() {
            continue;
        }
        let key = format!("{origin}\n{username}");
        if seen.iter().any(|item| item == &key) {
            continue;
        }
        seen.push(key);
        out.push(ImportedPassword {
            origin,
            username: username.to_string(),
            password: password.to_string(),
        });
    }
    Ok(out)
}

fn password_origin(url: &str) -> Option<String> {
    crate::site_origin::normalized_site_origin(url).or_else(|| {
        if url_is_http_or_https(&format!("https://{url}")) {
            crate::site_origin::normalized_site_origin(&format!("https://{url}"))
        } else {
            None
        }
    })
}

fn sanitize_bookmark_url(raw: &str) -> Option<String> {
    let decoded = decode_html_entities(raw.trim());
    if url_is_http_or_https(&decoded) {
        Some(decoded)
    } else {
        None
    }
}

fn folder_path(folders: &[String]) -> Option<String> {
    if folders.is_empty() {
        None
    } else {
        Some(folders.join("/"))
    }
}

fn starts_with_ascii(haystack: &str, index: usize, needle: &str) -> bool {
    haystack
        .get(index..)
        .is_some_and(|rest| rest.starts_with(needle))
}

fn find_gt(html: &str, index: usize) -> Option<usize> {
    html.get(index..)
        .and_then(|rest| rest.find('>'))
        .map(|rel| index + rel)
}

fn find_byte_after(html: &str, index: usize, byte: u8) -> Option<usize> {
    html.as_bytes()
        .get(index..)?
        .iter()
        .position(|item| *item == byte)
        .map(|rel| index + rel + 1)
}

fn find_ascii_after(haystack: &str, index: usize, needle: &str) -> Option<usize> {
    haystack
        .get(index..)
        .and_then(|rest| rest.find(needle))
        .map(|rel| index + rel)
}

fn safe_slice(html: &str, start: usize, end: usize) -> Option<&str> {
    if start <= end && html.is_char_boundary(start) && html.is_char_boundary(end) {
        html.get(start..end)
    } else {
        None
    }
}

fn next_char_boundary(html: &str, index: usize) -> usize {
    let mut next = index.saturating_add(1);
    while next < html.len() && !html.is_char_boundary(next) {
        next += 1;
    }
    next.min(html.len())
}

fn html_attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let key = format!("{name}=");
    let idx = lower.find(&key)?;
    let rest = tag.get(idx + key.len()..)?.trim_start();
    let quote = rest.chars().next()?;
    if quote == '"' || quote == '\'' {
        let inner = rest.get(1..)?;
        let end = inner.find(quote)?;
        Some(decode_html_entities(&inner[..end]))
    } else {
        let end = rest
            .find(|ch: char| ch.is_whitespace() || ch == '>')
            .unwrap_or(rest.len());
        Some(decode_html_entities(&rest[..end]))
    }
}

pub fn decode_html_entities(input: &str) -> String {
    decode_xml_text(input)
}

struct PasswordColumns {
    url: Option<usize>,
    username: Option<usize>,
    password: Option<usize>,
}

impl PasswordColumns {
    fn from_header(header: &[String]) -> Option<Self> {
        let mut cols = Self {
            url: None,
            username: None,
            password: None,
        };
        for (index, name) in header.iter().enumerate() {
            match normalize_header(name).as_str() {
                "url" | "origin" | "hostname" | "formactionorigin" => cols.url = Some(index),
                "username" | "login" | "user" | "login_username" => cols.username = Some(index),
                "password" | "login_password" => cols.password = Some(index),
                _ => {}
            }
        }
        if cols.url.is_some() && cols.password.is_some() {
            Some(cols)
        } else {
            None
        }
    }

    fn get<'a>(&self, row: &'a [String], index: Option<usize>) -> Option<&'a str> {
        index.and_then(|i| row.get(i).map(String::as_str))
    }
}

fn normalize_header(name: &str) -> String {
    name.trim()
        .trim_start_matches('\u{feff}')
        .to_ascii_lowercase()
        .replace([' ', '_', '-'], "")
}

fn parse_rfc4180(input: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut chars = input.chars().peekable();
    let mut in_quotes = false;
    let mut saw_any = false;
    while let Some(ch) = chars.next() {
        saw_any = true;
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(ch);
            }
            continue;
        }
        match ch {
            '"' => in_quotes = true,
            ',' => row.push(std::mem::take(&mut field)),
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            _ => field.push(ch),
        }
    }
    if saw_any && (in_quotes || !field.is_empty() || !row.is_empty()) {
        row.push(field);
        rows.push(row);
    }
    rows
}

/// Helper used by tests to seed folders from imported paths.
pub fn ensure_folder_path(store: &mut BookmarkStore, path: &str) -> Option<u64> {
    store.add_folder_path(path)
}
