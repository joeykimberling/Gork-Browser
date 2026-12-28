//! In-memory credential store with an encrypted on-disk vault.

use std::fmt;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::cipher::{default_cipher, CipherError, VaultCipher};
use crate::csv::parse_apple_passwords_csv;
use crate::origin::{https_origin, origins_match};
use crate::zeroize::{zeroize_string, zeroize_vec};

pub const VAULT_FILE_NAME: &str = "passwords.vault.bin";
pub const VAULT_MAGIC: &[u8; 6] = b"GORKPW";
pub const VAULT_VERSION: u8 = 1;

const SOURCE_CSV: &str = "Apple Passwords CSV";

/// A stored login. `Debug` never prints password, notes, or OTP secrets.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Credential {
    pub title: String,
    pub url: String,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub otp_auth: String,
    /// Raw Base32 or `otpauth://` URI. Stored only inside the encrypted vault.
    #[serde(default)]
    pub totp_secret: String,
}

fn redact_secret(value: &str) -> &'static str {
    if value.is_empty() {
        ""
    } else {
        "[REDACTED]"
    }
}

impl fmt::Debug for Credential {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credential")
            .field("title", &self.title)
            .field("url", &self.url)
            .field("username", &self.username)
            .field("password", &"[REDACTED]")
            .field("notes", &redact_secret(&self.notes))
            .field("otp_auth", &redact_secret(&self.otp_auth))
            .field("totp_secret", &redact_secret(&self.totp_secret))
            .finish()
    }
}

impl Drop for Credential {
    fn drop(&mut self) {
        zeroize_string(&mut self.password);
        zeroize_string(&mut self.notes);
        zeroize_string(&mut self.otp_auth);
        zeroize_string(&mut self.totp_secret);
    }
}

impl Credential {
    pub fn totp_material(&self) -> &str {
        if !self.totp_secret.trim().is_empty() {
            self.totp_secret.as_str()
        } else {
            self.otp_auth.as_str()
        }
    }
}

/// UI-safe match row. Passwords are omitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CredentialMatch {
    pub index: usize,
    pub title: String,
    pub url: String,
    pub username: String,
    pub site_label: String,
    pub source: String,
}

/// Origin-scoped credential lookup.
pub trait PasswordProvider {
    fn matching_for_url(&self, url: &str) -> Vec<CredentialMatch>;
    fn count(&self) -> usize;
}

#[derive(Debug, Error)]
pub enum VaultError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("CSV import failed: {0}")]
    Csv(#[from] crate::csv::CsvImportError),
    #[error("vault cipher error: {0}")]
    Cipher(#[from] CipherError),
    #[error("vault file is corrupt or has an unknown header")]
    Corrupt,
    #[error("vault JSON is invalid")]
    InvalidPayload,
}

/// Local password vault stored under the user data directory.
pub struct PasswordVault {
    path: PathBuf,
    cipher: Arc<dyn VaultCipher>,
    entries: Vec<Credential>,
}

impl fmt::Debug for PasswordVault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PasswordVault")
            .field("path", &self.path)
            .field("count", &self.entries.len())
            .finish()
    }
}

impl PasswordVault {
    pub fn open(user_data_dir: &Path) -> Result<Self, VaultError> {
        Self::open_with_cipher(user_data_dir, default_cipher())
    }

    pub fn open_with_cipher(
        user_data_dir: &Path,
        cipher: Box<dyn VaultCipher>,
    ) -> Result<Self, VaultError> {
        let path = user_data_dir.join(VAULT_FILE_NAME);
        let cipher: Arc<dyn VaultCipher> = Arc::from(cipher);
        let entries = if path.exists() {
            load_entries(&path, cipher.as_ref())?
        } else {
            Vec::new()
        };
        Ok(Self {
            path,
            cipher,
            entries,
        })
    }

    pub fn import_csv(&mut self, csv: &str) -> Result<usize, VaultError> {
        let imported = parse_apple_passwords_csv(csv)?;
        let added = imported.len();
        for entry in imported {
            if let Some(existing) = self.entries.iter_mut().find(|saved| {
                origins_match(&saved.url, &entry.url) && saved.username == entry.username
            }) {
                *existing = entry;
            } else {
                self.entries.push(entry);
            }
        }
        self.persist()?;
        Ok(added)
    }

    /// Import already-parsed Chromium/Firefox/Apple rows. Secrets stay in the vault.
    pub fn import_parsed_logins(
        &mut self,
        rows: &[(String, String, String)],
    ) -> Result<usize, VaultError> {
        let mut added = 0usize;
        for (origin, username, password) in rows {
            if password.is_empty() {
                continue;
            }
            let Some(normalized) = crate::origin::normalized_https_origin(origin).or_else(|| {
                if origin.starts_with("http://") {
                    Some(origin.clone())
                } else {
                    None
                }
            }) else {
                continue;
            };
            if let Some(existing) = self.entries.iter_mut().find(|saved| {
                (origins_match(&saved.url, &normalized) || saved.url == normalized)
                    && saved.username == *username
            }) {
                existing.password = password.clone();
                existing.url = normalized;
            } else {
                self.entries.push(Credential {
                    title: normalized.clone(),
                    url: normalized,
                    username: username.clone(),
                    password: password.clone(),
                    notes: String::new(),
                    otp_auth: String::new(),
                    totp_secret: String::new(),
                });
            }
            added += 1;
        }
        self.persist()?;
        Ok(added)
    }

    pub fn matching_for_url(&self, url: &str) -> Vec<CredentialMatch> {
        PasswordProvider::matching_for_url(self, url)
    }

    pub fn credential_at(&self, index: usize) -> Option<&Credential> {
        self.entries.get(index)
    }

    pub fn entries(&self) -> &[Credential] {
        &self.entries
    }

    pub fn save_login(
        &mut self,
        origin: &str,
        username: &str,
        password: &str,
    ) -> Result<bool, VaultError> {
        let mut updated = false;
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|saved| origins_match(&saved.url, origin) && saved.username == username)
        {
            existing.password = password.to_string();
            existing.url = origin.to_string();
            updated = true;
        } else {
            self.entries.push(Credential {
                title: origin.to_string(),
                url: origin.to_string(),
                username: username.to_string(),
                password: password.to_string(),
                notes: String::new(),
                otp_auth: String::new(),
                totp_secret: String::new(),
            });
        }
        self.persist()?;
        Ok(updated)
    }

    pub fn set_totp_secret(&mut self, index: usize, secret: &str) -> Result<(), VaultError> {
        let Some(entry) = self.entries.get_mut(index) else {
            return Err(VaultError::InvalidPayload);
        };
        entry.totp_secret = secret.trim().to_string();
        self.persist()
    }

    pub fn count(&self) -> usize {
        self.entries.len()
    }

    pub fn clear(&mut self) -> Result<(), VaultError> {
        self.entries.clear();
        remove_vault_file_at(&self.path)
    }

    /// Delete the vault file without decrypting it. Safe for corrupt files.
    pub fn remove_vault_file(user_data_dir: &Path) -> Result<(), VaultError> {
        remove_vault_file_at(&user_data_dir.join(VAULT_FILE_NAME))
    }

    fn persist(&self) -> Result<(), VaultError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut payload =
            serde_json::to_vec(&self.entries).map_err(|_| VaultError::InvalidPayload)?;
        let encrypted = self.cipher.encrypt(&payload);
        zeroize_vec(&mut payload);
        let encrypted = encrypted?;
        let mut blob = Vec::with_capacity(VAULT_MAGIC.len() + 1 + encrypted.len());
        blob.extend_from_slice(VAULT_MAGIC);
        blob.push(VAULT_VERSION);
        blob.extend_from_slice(&encrypted);
        atomic_write(&self.path, &blob)?;
        Ok(())
    }
}

fn remove_if_present(path: &Path) -> Result<(), VaultError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.into()),
    }
}

fn remove_vault_file_at(path: &Path) -> Result<(), VaultError> {
    remove_if_present(path)?;
    remove_if_present(&sibling_with_suffix(path, ".bak"))?;
    remove_if_present(&sibling_with_suffix(path, ".tmp"))?;
    Ok(())
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), VaultError> {
    let tmp = sibling_with_suffix(path, ".tmp");
    let write_result = (|| -> Result<(), VaultError> {
        {
            let mut file = fs::File::create(&tmp)?;
            file.write_all(bytes)?;
            file.sync_all()?;
        }
        replace_file(&tmp, path)?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    write_result
}

fn replace_file(tmp: &Path, target: &Path) -> Result<(), VaultError> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::{
            MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
        };

        fn wide(path: &Path) -> Vec<u16> {
            path.as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect()
        }

        let from = wide(tmp);
        let to = wide(target);
        unsafe {
            MoveFileExW(
                PCWSTR(from.as_ptr()),
                PCWSTR(to.as_ptr()),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
            .map_err(|err| std::io::Error::other(err.to_string()))?;
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        fs::rename(tmp, target)?;
        Ok(())
    }
}

fn sibling_with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| VAULT_FILE_NAME.into());
    name.push(suffix);
    path.with_file_name(name)
}

impl PasswordProvider for PasswordVault {
    fn matching_for_url(&self, url: &str) -> Vec<CredentialMatch> {
        if https_origin(url).is_none() {
            return Vec::new();
        }
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| origins_match(url, &entry.url))
            .map(|(index, entry)| CredentialMatch {
                index,
                title: entry.title.clone(),
                url: entry.url.clone(),
                username: entry.username.clone(),
                site_label: site_label(entry),
                source: SOURCE_CSV.to_string(),
            })
            .collect()
    }

    fn count(&self) -> usize {
        self.entries.len()
    }
}

fn site_label(entry: &Credential) -> String {
    if !entry.title.trim().is_empty() {
        return entry.title.clone();
    }
    https_origin(&entry.url)
        .map(|origin| origin.host)
        .unwrap_or_else(|| entry.url.clone())
}

fn load_entries(path: &Path, cipher: &dyn VaultCipher) -> Result<Vec<Credential>, VaultError> {
    let blob = fs::read(path)?;
    if blob.len() < VAULT_MAGIC.len() + 1 || &blob[..VAULT_MAGIC.len()] != VAULT_MAGIC {
        return Err(VaultError::Corrupt);
    }
    if blob[VAULT_MAGIC.len()] != VAULT_VERSION {
        return Err(VaultError::Corrupt);
    }
    let mut plain = cipher.decrypt(&blob[VAULT_MAGIC.len() + 1..])?;
    let parsed = serde_json::from_slice(&plain).map_err(|_| VaultError::InvalidPayload);
    zeroize_vec(&mut plain);
    parsed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cipher::TestCipher;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("gork-passwords-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn debug_redacts_password() {
        let entry = Credential {
            title: "Example".into(),
            url: "https://example.com".into(),
            username: "ada".into(),
            password: "super-secret-password".into(),
            notes: "private recovery note".into(),
            otp_auth: "otpauth://totp/Example:ada?secret=TOTPSECRET".into(),
            totp_secret: "TOTPSECRETVALUE".into(),
        };
        let rendered = format!("{entry:?}");
        assert!(rendered.contains("[REDACTED]"));
        assert!(!rendered.contains("super-secret-password"));
        assert!(!rendered.contains("private recovery note"));
        assert!(!rendered.contains("TOTPSECRET"));
        assert!(!rendered.contains("otpauth://"));
        assert!(!rendered.contains("TOTPSECRETVALUE"));
    }

    #[test]
    fn save_login_and_totp_secret_round_trip_inside_vault() {
        let dir = temp_dir();
        let mut vault = PasswordVault::open_with_cipher(&dir, Box::new(TestCipher)).unwrap();
        vault
            .save_login("https://example.com", "ada", "pw")
            .unwrap();
        vault
            .set_totp_secret(0, "otpauth://totp/Example:ada?secret=GEZDGNBVGY3TQOJQ")
            .unwrap();
        let disk = fs::read(dir.join(VAULT_FILE_NAME)).unwrap();
        let as_text = String::from_utf8_lossy(&disk);
        assert!(!as_text.contains("GEZDGNBVGY3TQOJQ"));
        assert!(!as_text.contains("totp_secret"));
        let reopened = PasswordVault::open_with_cipher(&dir, Box::new(TestCipher)).unwrap();
        let entry = reopened.credential_at(0).unwrap();
        assert_eq!(entry.username, "ada");
        assert!(entry.totp_secret.contains("GEZDGNBVGY3TQOJQ"));
        let updated = {
            let mut vault = reopened;
            vault
                .save_login("https://example.com", "ada", "pw2")
                .unwrap()
        };
        assert!(updated);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clear_removes_corrupt_vault_without_decrypting() {
        let dir = temp_dir();
        let path = dir.join(VAULT_FILE_NAME);
        fs::write(&path, b"not-a-valid-vault").unwrap();
        assert!(PasswordVault::open_with_cipher(&dir, Box::new(TestCipher)).is_err());
        PasswordVault::remove_vault_file(&dir).unwrap();
        assert!(!path.exists());
        let vault = PasswordVault::open_with_cipher(&dir, Box::new(TestCipher)).unwrap();
        assert_eq!(vault.count(), 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn matching_is_https_and_origin_strict() {
        let dir = temp_dir();
        let mut vault = PasswordVault::open_with_cipher(&dir, Box::new(TestCipher)).unwrap();
        vault
            .import_csv(
                "Title,URL,Username,Password,Notes,OTPAuth\n\
Example,https://example.com,ada,pw1,,\n\
Evil,https://evil-example.com,eve,pw2,,\n",
            )
            .unwrap();
        let hits = vault.matching_for_url("https://example.com/login");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].username, "ada");
        assert!(vault.matching_for_url("http://example.com").is_empty());
        assert!(vault
            .matching_for_url("https://evil-example.com")
            .iter()
            .all(|row| row.username == "eve"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn vault_round_trip_rejects_corruption_and_clear_deletes_file() {
        let dir = temp_dir();
        let mut vault = PasswordVault::open_with_cipher(&dir, Box::new(TestCipher)).unwrap();
        vault
            .import_csv("Title,URL,Username,Password\nSite,https://example.com,ada,pw\n")
            .unwrap();
        assert_eq!(vault.count(), 1);
        let path = dir.join(VAULT_FILE_NAME);
        assert!(path.exists());
        let disk = fs::read(&path).unwrap();
        assert!(disk.starts_with(VAULT_MAGIC));
        let as_text = String::from_utf8_lossy(&disk);
        assert!(!as_text.contains("\"password\""));
        assert!(!as_text.contains("ada"));

        let reopened = PasswordVault::open_with_cipher(&dir, Box::new(TestCipher)).unwrap();
        assert_eq!(reopened.count(), 1);
        assert_eq!(reopened.credential_at(0).unwrap().username, "ada");

        let mut corrupted = disk;
        let last = corrupted.len() - 1;
        corrupted[last] ^= 0x5A;
        fs::write(&path, &corrupted).unwrap();
        let err = PasswordVault::open_with_cipher(&dir, Box::new(TestCipher)).unwrap_err();
        assert!(matches!(
            err,
            VaultError::Cipher(_) | VaultError::Corrupt | VaultError::InvalidPayload
        ));

        fs::write(&path, b"GORKPW\x01not-valid-ciphertext-at-all............").unwrap();
        let mut vault =
            PasswordVault::open_with_cipher(&dir, Box::new(TestCipher)).unwrap_or_else(|_| {
                // Recreate a valid vault so clear() can be asserted independently.
                fs::remove_file(&path).ok();
                let mut fresh =
                    PasswordVault::open_with_cipher(&dir, Box::new(TestCipher)).unwrap();
                fresh
                    .import_csv("Title,URL,Username,Password\nSite,https://example.com,ada,pw\n")
                    .unwrap();
                fresh
            });
        vault.clear().unwrap();
        assert_eq!(vault.count(), 0);
        assert!(!path.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_write_replaces_existing_vault_without_bak() {
        let dir = temp_dir();
        let mut vault = PasswordVault::open_with_cipher(&dir, Box::new(TestCipher)).unwrap();
        vault
            .import_csv("Title,URL,Username,Password\nSite,https://example.com,ada,pw\n")
            .unwrap();
        vault
            .import_csv("Title,URL,Username,Password\nSite,https://example.com,ada,pw2\n")
            .unwrap();
        let path = dir.join(VAULT_FILE_NAME);
        assert!(path.exists());
        assert!(!dir.join(format!("{VAULT_FILE_NAME}.bak")).exists());
        assert!(!dir.join(format!("{VAULT_FILE_NAME}.tmp")).exists());
        let reopened = PasswordVault::open_with_cipher(&dir, Box::new(TestCipher)).unwrap();
        assert_eq!(reopened.credential_at(0).unwrap().password, "pw2");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clear_removes_stray_bak_and_tmp_without_opening_vault() {
        let dir = temp_dir();
        let path = dir.join(VAULT_FILE_NAME);
        fs::write(&path, b"not-a-valid-vault").unwrap();
        fs::write(dir.join(format!("{VAULT_FILE_NAME}.bak")), b"old-bak").unwrap();
        fs::write(dir.join(format!("{VAULT_FILE_NAME}.tmp")), b"old-tmp").unwrap();
        PasswordVault::remove_vault_file(&dir).unwrap();
        assert!(!path.exists());
        assert!(!dir.join(format!("{VAULT_FILE_NAME}.bak")).exists());
        assert!(!dir.join(format!("{VAULT_FILE_NAME}.tmp")).exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
