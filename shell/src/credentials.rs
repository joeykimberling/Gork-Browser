use std::fs;
use std::path::Path;

use gork_passwords::zeroize_bytes;
use windows::core::PWSTR;
use windows::Win32::Security::Credentials::{
    CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_FLAGS, CRED_PERSIST_LOCAL_MACHINE,
    CRED_TYPE_GENERIC,
};

const TARGET: &str = "GorkBrowser/feedback_webhook_token";

pub fn load_token(user_data_dir: &Path) -> String {
    if let Some(token) = read_credential() {
        return token;
    }
    fs::read_to_string(secret_path(user_data_dir))
        .unwrap_or_default()
        .trim()
        .to_string()
}

pub fn store_token(user_data_dir: &Path, token: &str) {
    if token.is_empty() {
        let _ = fs::remove_file(secret_path(user_data_dir));
        write_credential("");
        return;
    }
    if !write_credential(token) {
        let _ = fs::create_dir_all(user_data_dir);
        let _ = fs::write(secret_path(user_data_dir), token);
    }
}

fn secret_path(user_data_dir: &Path) -> std::path::PathBuf {
    user_data_dir.join("feedback_webhook_token.local")
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn write_credential(token: &str) -> bool {
    unsafe {
        let mut target = wide(TARGET);
        let blob = token.as_bytes();
        let cred = CREDENTIALW {
            Flags: CRED_FLAGS(0),
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(target.as_mut_ptr()),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_ptr() as *mut u8,
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        CredWriteW(&cred, 0).is_ok()
    }
}

fn read_credential() -> Option<String> {
    unsafe {
        let target = wide(TARGET);
        let mut cred: *mut CREDENTIALW = std::ptr::null_mut();
        if CredReadW(
            windows::core::PCWSTR(target.as_ptr()),
            CRED_TYPE_GENERIC,
            0,
            &mut cred,
        )
        .is_err()
            || cred.is_null()
        {
            return None;
        }
        let cred_ref = &mut *cred;
        let token = if cred_ref.CredentialBlob.is_null() || cred_ref.CredentialBlobSize == 0 {
            String::new()
        } else {
            let bytes = std::slice::from_raw_parts_mut(
                cred_ref.CredentialBlob,
                cred_ref.CredentialBlobSize as usize,
            );
            let token = String::from_utf8_lossy(bytes).into_owned();
            zeroize_bytes(bytes);
            token
        };
        CredFree(cred as *const _);
        if token.is_empty() {
            None
        } else {
            Some(token)
        }
    }
}
