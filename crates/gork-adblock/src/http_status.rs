/// Adblock list refresh may replace the local cache only after a 2xx response.
pub fn refresh_status_ok(status: u16) -> bool {
    (200..=299).contains(&status)
}
