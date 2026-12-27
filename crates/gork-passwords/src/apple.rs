//! On-demand detection of the Apple Passwords native messaging host.
//!
//! Registry is read only when the caller asks (Passwords dropdown or Settings).
//! There is no startup polling, IPC, or network traffic.

use std::path::PathBuf;

/// Native messaging host name used by iCloud for Windows.
pub const APPLE_PASSWORD_MANAGER_HOST: &str = "com.apple.passwordmanager";

/// Installation status for the Apple Passwords native bridge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplePasswordsStatus {
    Installed { manifest_path: PathBuf },
    NotInstalled,
    UnsupportedPlatform,
}

impl ApplePasswordsStatus {
    pub fn label(&self) -> String {
        match self {
            Self::Installed { .. } => "iCloud for Windows: installed".into(),
            Self::NotInstalled => "iCloud for Windows: not installed".into(),
            Self::UnsupportedPlatform => "iCloud for Windows: unsupported on this platform".into(),
        }
    }
}

/// Detect the Apple Passwords native messaging host. Call only on user demand.
pub fn detect_apple_passwords() -> ApplePasswordsStatus {
    #[cfg(windows)]
    {
        detect_windows()
    }
    #[cfg(not(windows))]
    {
        ApplePasswordsStatus::UnsupportedPlatform
    }
}

#[cfg(windows)]
fn detect_windows() -> ApplePasswordsStatus {
    const KEYS: &[&str] = &[
        r"SOFTWARE\Google\Chrome\NativeMessagingHosts\com.apple.passwordmanager",
        r"SOFTWARE\Microsoft\Edge\NativeMessagingHosts\com.apple.passwordmanager",
        r"SOFTWARE\WOW6432Node\Google\Chrome\NativeMessagingHosts\com.apple.passwordmanager",
        r"SOFTWARE\WOW6432Node\Microsoft\Edge\NativeMessagingHosts\com.apple.passwordmanager",
    ];

    for hive in [
        windows::Win32::System::Registry::HKEY_CURRENT_USER,
        windows::Win32::System::Registry::HKEY_LOCAL_MACHINE,
    ] {
        for subkey in KEYS {
            if let Some(path) = read_manifest_path(hive, subkey) {
                if path.is_file() {
                    return ApplePasswordsStatus::Installed {
                        manifest_path: path,
                    };
                }
            }
        }
    }
    ApplePasswordsStatus::NotInstalled
}

#[cfg(windows)]
fn read_manifest_path(
    hive: windows::Win32::System::Registry::HKEY,
    subkey: &str,
) -> Option<PathBuf> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_SZ};

    let wide_key: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
    let mut bytes = 0u32;
    let first = unsafe {
        RegGetValueW(
            hive,
            PCWSTR(wide_key.as_ptr()),
            PCWSTR::null(),
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut bytes),
        )
    };
    if first.is_err() || bytes < 2 {
        return None;
    }
    let mut buf = vec![0u16; (bytes as usize).div_ceil(2)];
    let mut bytes_inout = bytes;
    let second = unsafe {
        RegGetValueW(
            hive,
            PCWSTR(wide_key.as_ptr()),
            PCWSTR::null(),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut bytes_inout),
        )
    };
    if second.is_err() {
        return None;
    }
    let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    let path = String::from_utf16_lossy(&buf[..len]);
    if path.trim().is_empty() {
        None
    } else {
        Some(PathBuf::from(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detection_is_unsupported_off_windows() {
        let status = detect_apple_passwords();
        #[cfg(not(windows))]
        assert_eq!(status, ApplePasswordsStatus::UnsupportedPlatform);
        #[cfg(windows)]
        assert!(matches!(
            status,
            ApplePasswordsStatus::Installed { .. } | ApplePasswordsStatus::NotInstalled
        ));
        assert!(!status.label().is_empty());
    }
}
