//! Executable and script download detection for the Downloads Manager.

pub const RISKY_DOWNLOAD_EXTENSIONS: &[&str] = &[
    "exe", "msi", "bat", "cmd", "ps1", "vbs", "js", "scr", "hta", "lnk", "iso", "reg", "dll",
];

/// Case-insensitive risky-extension check. Trailing dots and spaces are ignored
/// so `payload.exe.` and `payload.exe ` still match.
pub fn is_risky_download(filename: &str) -> bool {
    gork_core_types::is_risky_download(filename)
}
