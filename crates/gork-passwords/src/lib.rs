//! Origin-scoped password matching, Apple Passwords CSV import, and a
//! DPAPI-backed local vault.
//!
//! Matching is HTTPS-only and never substring-matches hosts. Credential
//! `Debug` implementations redact passwords. Apple iCloud detection is
//! on-demand only: this crate never polls the registry at startup.

mod apple;
mod cipher;
mod csv;
mod origin;
mod vault;
mod zeroize;

pub use apple::{detect_apple_passwords, ApplePasswordsStatus, APPLE_PASSWORD_MANAGER_HOST};
pub use cipher::{default_cipher, TestCipher, VaultCipher};
pub use csv::{parse_apple_passwords_csv, CsvImportError};
pub use origin::{https_origin, normalized_https_origin, origins_match, HttpsOrigin};
pub use vault::{
    Credential, CredentialMatch, PasswordProvider, PasswordVault, VaultError, VAULT_FILE_NAME,
    VAULT_MAGIC, VAULT_VERSION,
};
pub use zeroize::{zeroize_bytes, zeroize_string, zeroize_vec};
