//! Enumerate client certificates from the Windows Personal (`MY`) store.
//!
//! Uses CryptoAPI / CNG only. Smart-card private keys stay on the card; the
//! native Windows PIN prompt appears when TLS later acquires the key. No
//! custom PKCS#11 stack is used.

use gork_security::ClientCertInfo;

/// Normalize a SHA-1 certificate thumbprint to 40 lowercase hex characters.
///
/// Accepts optional whitespace and mixed case. Empty, short, long, or non-hex
/// values are rejected so callers fail closed instead of guessing.
pub fn normalize_sha1_thumbprint(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.len() != 40 {
        return None;
    }
    if !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(trimmed.to_ascii_lowercase())
}

/// List client certificates currently in the user Personal store.
///
/// Non-Windows hosts return an empty list so unit tests stay portable.
pub fn enumerate_personal_client_certificates() -> Vec<ClientCertInfo> {
    #[cfg(windows)]
    {
        windows_my::enumerate()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[cfg(not(windows))]
pub fn personal_store_available() -> bool {
    false
}

#[cfg(windows)]
pub fn personal_store_available() -> bool {
    true
}

#[cfg(windows)]
mod windows_my {
    use super::*;
    use std::fmt::Write;

    use windows::Win32::Foundation::BOOL;
    use windows::Win32::Security::Cryptography::{
        CertCloseStore, CertEnumCertificatesInStore, CertGetCertificateContextProperty,
        CertGetEnhancedKeyUsage, CertGetNameStringW, CertNameToStrW, CertOpenSystemStoreW,
        CryptAcquireCertificatePrivateKey, CryptReleaseContext, NCryptFreeObject,
        NCryptGetProperty, CERT_CONTEXT, CERT_HASH_PROP_ID, CERT_KEY_SPEC, CERT_NAME_ISSUER_FLAG,
        CERT_NAME_SIMPLE_DISPLAY_TYPE, CERT_NCRYPT_KEY_SPEC, CERT_X500_NAME_STR,
        CRYPT_ACQUIRE_FLAGS, CRYPT_ACQUIRE_ONLY_NCRYPT_KEY_FLAG, CRYPT_ACQUIRE_SILENT_FLAG,
        CTL_USAGE, HCRYPTPROV_OR_NCRYPT_KEY_HANDLE, NCRYPT_HANDLE, NCRYPT_IMPL_HARDWARE_FLAG,
        NCRYPT_IMPL_TYPE_PROPERTY,
    };
    use windows::Win32::Security::OBJECT_SECURITY_INFORMATION;

    pub fn enumerate() -> Vec<ClientCertInfo> {
        let mut out = Vec::new();
        unsafe {
            let Ok(store) = CertOpenSystemStoreW(None, windows::core::w!("MY")) else {
                return out;
            };
            let mut prev: Option<*const CERT_CONTEXT> = None;
            loop {
                let ctx = CertEnumCertificatesInStore(store, prev);
                if ctx.is_null() {
                    break;
                }
                if let Some(info) = cert_info(ctx) {
                    out.push(info);
                }
                prev = Some(ctx as *const CERT_CONTEXT);
            }
            let _ = CertCloseStore(store, 0);
        }
        out
    }

    unsafe fn cert_info(ctx: *mut CERT_CONTEXT) -> Option<ClientCertInfo> {
        let subject_cn = cert_name(ctx, 0);
        let issuer_cn = cert_name(ctx, CERT_NAME_ISSUER_FLAG);
        let subject_dn = cert_x500_dn(ctx, false).unwrap_or_else(|| subject_cn.clone());
        let issuer_dn = cert_x500_dn(ctx, true).unwrap_or_else(|| issuer_cn.clone());
        let (not_before_unix, not_after_unix) = validity(ctx);
        let (has_private_key, hardware_backed) = private_key_flags(ctx);
        Some(ClientCertInfo {
            sha1: sha1_hex(ctx),
            subject_cn,
            subject_dn,
            issuer_cn,
            issuer_dn,
            not_before_unix,
            not_after_unix,
            eku_oids: enhanced_key_usage(ctx),
            has_private_key,
            hardware_backed,
        })
    }

    unsafe fn cert_x500_dn(ctx: *mut CERT_CONTEXT, issuer: bool) -> Option<String> {
        let info = (*ctx).pCertInfo.as_ref()?;
        let blob = if issuer { &info.Issuer } else { &info.Subject };
        let needed = CertNameToStrW(
            windows::Win32::Security::Cryptography::X509_ASN_ENCODING,
            blob,
            CERT_X500_NAME_STR,
            None,
        );
        if needed <= 1 {
            return None;
        }
        let mut buf = vec![0u16; needed as usize];
        let written = CertNameToStrW(
            windows::Win32::Security::Cryptography::X509_ASN_ENCODING,
            blob,
            CERT_X500_NAME_STR,
            Some(&mut buf),
        );
        if written <= 1 {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..(written as usize - 1)]))
    }

    unsafe fn cert_name(ctx: *mut CERT_CONTEXT, flags: u32) -> String {
        let needed = CertGetNameStringW(ctx, CERT_NAME_SIMPLE_DISPLAY_TYPE, flags, None, None);
        if needed <= 1 {
            return String::new();
        }
        let mut buf = vec![0u16; needed as usize];
        let written = CertGetNameStringW(
            ctx,
            CERT_NAME_SIMPLE_DISPLAY_TYPE,
            flags,
            None,
            Some(&mut buf),
        );
        if written <= 1 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..(written as usize - 1)])
    }

    unsafe fn validity(ctx: *mut CERT_CONTEXT) -> (i64, i64) {
        let Some(info) = (*ctx).pCertInfo.as_ref() else {
            return (0, 0);
        };
        (
            filetime_to_unix(info.NotBefore),
            filetime_to_unix(info.NotAfter),
        )
    }

    fn filetime_to_unix(ft: windows::Win32::Foundation::FILETIME) -> i64 {
        let ticks = ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64);
        const EPOCH_DIFF: u64 = 11_644_473_600;
        (ticks / 10_000_000).saturating_sub(EPOCH_DIFF) as i64
    }

    unsafe fn enhanced_key_usage(ctx: *mut CERT_CONTEXT) -> Vec<String> {
        let mut size = 0u32;
        if CertGetEnhancedKeyUsage(ctx, 0, None, &mut size).is_err() || size == 0 {
            return Vec::new();
        }
        let mut buf = vec![0u8; size as usize];
        let usage = buf.as_mut_ptr() as *mut CTL_USAGE;
        if CertGetEnhancedKeyUsage(ctx, 0, Some(usage), &mut size).is_err() {
            return Vec::new();
        }
        let usage = &*usage;
        if usage.cUsageIdentifier == 0 || usage.rgpszUsageIdentifier.is_null() {
            return Vec::new();
        }
        let ids =
            std::slice::from_raw_parts(usage.rgpszUsageIdentifier, usage.cUsageIdentifier as usize);
        ids.iter()
            .filter(|id| !id.0.is_null())
            .filter_map(|id| id.to_string().ok())
            .collect()
    }

    unsafe fn private_key_flags(ctx: *mut CERT_CONTEXT) -> (bool, bool) {
        let mut key = HCRYPTPROV_OR_NCRYPT_KEY_HANDLE::default();
        let mut spec = CERT_KEY_SPEC(0);
        let mut caller_free = BOOL(0);
        let silent_ncrypt =
            CRYPT_ACQUIRE_FLAGS(CRYPT_ACQUIRE_ONLY_NCRYPT_KEY_FLAG.0 | CRYPT_ACQUIRE_SILENT_FLAG.0);
        let acquired = CryptAcquireCertificatePrivateKey(
            ctx,
            silent_ncrypt,
            None,
            &mut key,
            Some(&mut spec),
            Some(&mut caller_free),
        );
        if acquired.is_err() {
            let acquired = CryptAcquireCertificatePrivateKey(
                ctx,
                CRYPT_ACQUIRE_SILENT_FLAG,
                None,
                &mut key,
                Some(&mut spec),
                Some(&mut caller_free),
            );
            if acquired.is_err() {
                return (false, false);
            }
        }
        let hardware = spec == CERT_NCRYPT_KEY_SPEC && ncrypt_is_hardware(key);
        if caller_free.as_bool() {
            if spec == CERT_NCRYPT_KEY_SPEC {
                let _ = NCryptFreeObject(NCRYPT_HANDLE(key.0));
            } else {
                let _ = CryptReleaseContext(key.0, 0);
            }
        }
        (true, hardware)
    }

    unsafe fn ncrypt_is_hardware(key: HCRYPTPROV_OR_NCRYPT_KEY_HANDLE) -> bool {
        let mut written = 0u32;
        let mut bytes = [0u8; 4];
        let status = NCryptGetProperty(
            NCRYPT_HANDLE(key.0),
            NCRYPT_IMPL_TYPE_PROPERTY,
            Some(&mut bytes),
            &mut written,
            OBJECT_SECURITY_INFORMATION(0),
        );
        if status.is_err() {
            return false;
        }
        (u32::from_le_bytes(bytes) & NCRYPT_IMPL_HARDWARE_FLAG) != 0
    }

    unsafe fn sha1_hex(ctx: *mut CERT_CONTEXT) -> String {
        let mut size = 0u32;
        if CertGetCertificateContextProperty(ctx, CERT_HASH_PROP_ID, None, &mut size).is_err()
            || size == 0
        {
            return String::new();
        }
        let mut buf = vec![0u8; size as usize];
        if CertGetCertificateContextProperty(
            ctx,
            CERT_HASH_PROP_ID,
            Some(buf.as_mut_ptr() as *mut _),
            &mut size,
        )
        .is_err()
        {
            return String::new();
        }
        let mut hex = String::with_capacity(buf.len() * 2);
        for byte in buf {
            let _ = write!(hex, "{byte:02x}");
        }
        hex
    }
}
