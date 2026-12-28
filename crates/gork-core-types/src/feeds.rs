//! Bounded RSS 2.0 / Atom 1.0 parser. No XXE, no entity expansion, http(s) links only.

pub const FEED_MAX_BYTES: usize = 512 * 1024;
pub const FEED_MAX_ITEMS: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedItem {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedFeed {
    pub title: String,
    pub items: Vec<FeedItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeedParseError {
    Empty,
    TooLarge,
    UnsafeXml,
    Malformed,
    Unsupported,
}

/// Parse RSS 2.0 or Atom 1.0. Rejects oversized, entity-expanding, or malformed XML.
pub fn parse_feed(xml: &str) -> Result<ParsedFeed, FeedParseError> {
    if xml.len() > FEED_MAX_BYTES {
        return Err(FeedParseError::TooLarge);
    }
    let trimmed = xml.trim();
    if trimmed.is_empty() {
        return Err(FeedParseError::Empty);
    }
    if looks_unsafe(trimmed) {
        return Err(FeedParseError::UnsafeXml);
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("<rss") || lower.contains("<rdf:rdf") {
        parse_rss(trimmed)
    } else if lower.contains("<feed") {
        parse_atom(trimmed)
    } else {
        Err(FeedParseError::Unsupported)
    }
}

fn looks_unsafe(xml: &str) -> bool {
    let lower = xml.to_ascii_lowercase();
    lower.contains("<!entity")
        || lower.contains("<!doctype") && lower.contains("entity")
        || lower.contains("system ")
        || lower.contains("public ")
}

fn parse_rss(xml: &str) -> Result<ParsedFeed, FeedParseError> {
    let title = first_tag_text(xml, "title").unwrap_or_else(|| "Live Folder".into());
    let mut items = Vec::new();
    for block in split_blocks(xml, "item") {
        if items.len() >= FEED_MAX_ITEMS {
            break;
        }
        let item_title = first_tag_text(&block, "title").unwrap_or_else(|| "Untitled".into());
        let link = first_tag_text(&block, "link")
            .or_else(|| attr_value(&block, "link", "href"))
            .unwrap_or_default();
        if let Some(url) = safe_http_url(&link) {
            items.push(FeedItem {
                title: decode_xml_text(&item_title),
                url,
            });
        }
    }
    if items.is_empty() && !xml.to_ascii_lowercase().contains("<item") {
        return Err(FeedParseError::Malformed);
    }
    Ok(ParsedFeed {
        title: decode_xml_text(&title),
        items,
    })
}

fn parse_atom(xml: &str) -> Result<ParsedFeed, FeedParseError> {
    let title = first_tag_text(xml, "title").unwrap_or_else(|| "Live Folder".into());
    let mut items = Vec::new();
    for block in split_blocks(xml, "entry") {
        if items.len() >= FEED_MAX_ITEMS {
            break;
        }
        let item_title = first_tag_text(&block, "title").unwrap_or_else(|| "Untitled".into());
        let link = atom_link(&block).unwrap_or_default();
        if let Some(url) = safe_http_url(&link) {
            items.push(FeedItem {
                title: decode_xml_text(&item_title),
                url,
            });
        }
    }
    if items.is_empty() && !xml.to_ascii_lowercase().contains("<entry") {
        return Err(FeedParseError::Malformed);
    }
    Ok(ParsedFeed {
        title: decode_xml_text(&title),
        items,
    })
}

fn atom_link(block: &str) -> Option<String> {
    let lower = block.to_ascii_lowercase();
    let mut search = 0;
    while let Some(rel) = lower[search..].find("<link") {
        let start = search + rel;
        let end = block[start..].find('>')? + start;
        let tag = &block[start..=end];
        let href = attr_in_tag(tag, "href")?;
        let rel_attr = attr_in_tag(tag, "rel").unwrap_or_else(|| "alternate".into());
        if rel_attr.eq_ignore_ascii_case("alternate") || rel_attr.is_empty() {
            return Some(href);
        }
        search = end + 1;
    }
    first_tag_text(block, "link")
}

fn split_blocks(xml: &str, tag: &str) -> Vec<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let lower = xml.to_ascii_lowercase();
    let open_l = open.to_ascii_lowercase();
    let close_l = close.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut search = 0;
    while let Some(rel) = lower[search..].find(&open_l) {
        let start = search + rel;
        let Some(rel_end) = lower[start..].find(&close_l) else {
            break;
        };
        let end = start + rel_end + close_l.len();
        out.push(xml[start..end].to_string());
        search = end;
        if out.len() >= FEED_MAX_ITEMS {
            break;
        }
    }
    out
}

fn first_tag_text(xml: &str, tag: &str) -> Option<String> {
    let lower = xml.to_ascii_lowercase();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let start = lower.find(&open)?;
    let after = xml[start..].find('>')? + start + 1;
    let end_rel = lower[after..].find(&close)?;
    let raw = xml[after..after + end_rel].trim();
    let text = strip_cdata(raw);
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn strip_cdata(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed
        .strip_prefix("<![CDATA[")
        .and_then(|rest| rest.strip_suffix("]]>"))
    {
        inner.trim().to_string()
    } else {
        trimmed.to_string()
    }
}

fn attr_value(xml: &str, tag: &str, attr: &str) -> Option<String> {
    let lower = xml.to_ascii_lowercase();
    let open = format!("<{tag}");
    let start = lower.find(&open)?;
    let end = xml[start..].find('>')? + start;
    attr_in_tag(&xml[start..=end], attr)
}

fn attr_in_tag(tag: &str, attr: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let key = format!("{attr}=");
    let idx = lower.find(&key)?;
    let rest = tag.get(idx + key.len()..)?.trim_start();
    let quote = rest.chars().next()?;
    if quote == '"' || quote == '\'' {
        let inner = rest.get(1..)?;
        let end = inner.find(quote)?;
        Some(inner[..end].to_string())
    } else {
        let end = rest
            .find(|ch: char| ch.is_whitespace() || ch == '>' || ch == '/')
            .unwrap_or(rest.len());
        Some(rest[..end].to_string())
    }
}

fn safe_http_url(raw: &str) -> Option<String> {
    let decoded = decode_xml_text(raw);
    let trimmed = decoded.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        if crate::site_origin::url_is_http_or_https(trimmed) {
            Some(trimmed.to_string())
        } else {
            None
        }
    } else {
        None
    }
}

pub fn decode_xml_text(input: &str) -> String {
    let mut out = String::new();
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '&' {
            out.push(ch);
            continue;
        }
        let mut entity = String::new();
        while let Some(&next) = chars.peek() {
            chars.next();
            if next == ';' {
                break;
            }
            entity.push(next);
            if entity.len() > 16 {
                break;
            }
        }
        match entity.as_str() {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            other if other.starts_with("#x") || other.starts_with("#X") => {
                if let Ok(value) = u32::from_str_radix(&other[2..], 16) {
                    if let Some(decoded) = char::from_u32(value) {
                        out.push(decoded);
                    }
                }
            }
            other if other.starts_with('#') => {
                if let Ok(value) = other[1..].parse::<u32>() {
                    if let Some(decoded) = char::from_u32(value) {
                        out.push(decoded);
                    }
                }
            }
            _ => {
                out.push('&');
                out.push_str(&entity);
            }
        }
    }
    out
}

/// Live Folders refresh only after an explicit user click.
pub fn live_folder_refresh_allowed(explicit_user_click: bool) -> bool {
    explicit_user_click
}
