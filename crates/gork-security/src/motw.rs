//! Mark-of-the-Web (`Zone.Identifier`) formatting for completed web downloads.

pub const MOTW_ZONE_ID: u8 = 3;

/// True for `http://` and `https://` download sources. `about:`, `file:`, and
/// `gork-ui:` never receive a Zone.Identifier stream.
pub fn motw_should_apply(source_url: &str) -> bool {
    let lower = source_url.trim().to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

/// Strip CR, LF, and NUL so a URL cannot inject extra INI keys.
pub fn sanitize_motw_url(url: &str) -> String {
    url.chars()
        .filter(|ch| *ch != '\r' && *ch != '\n' && *ch != '\0')
        .collect()
}

/// Build the NTFS Alternate Data Stream body.
///
/// Private Windows still write `[ZoneTransfer]\r\nZoneId=3\r\n` and omit
/// `HostUrl` / `ReferrerUrl`.
pub fn format_zone_identifier(
    download_url: &str,
    referrer_url: &str,
    private_window: bool,
) -> Option<String> {
    if !motw_should_apply(download_url) {
        return None;
    }
    if private_window {
        return Some("[ZoneTransfer]\r\nZoneId=3\r\n".into());
    }
    let host = sanitize_motw_url(download_url);
    let referrer = sanitize_motw_url(referrer_url);
    let mut body = String::from("[ZoneTransfer]\r\nZoneId=3\r\n");
    if !host.is_empty() {
        body.push_str("HostUrl=");
        body.push_str(&host);
        body.push_str("\r\n");
    }
    if !referrer.is_empty() {
        body.push_str("ReferrerUrl=");
        body.push_str(&referrer);
        body.push_str("\r\n");
    }
    Some(body)
}
