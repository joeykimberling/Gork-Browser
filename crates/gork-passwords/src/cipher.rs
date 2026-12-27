//! Platform vault cipher. Windows production uses DPAPI; tests use `TestCipher`.

use thiserror::Error;

#[cfg(windows)]
use crate::zeroize::zeroize_bytes;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum CipherError {
    #[error("vault encryption failed")]
    EncryptFailed,
    #[error("vault decryption failed")]
    DecryptFailed,
}

/// Encrypts and decrypts vault payloads. Implementations must reject tampering.
pub trait VaultCipher: Send + Sync {
    fn encrypt(&self, plaintext: &[u8]) -> Result<Vec<u8>, CipherError>;
    fn decrypt(&self, ciphertext: &[u8]) -> Result<Vec<u8>, CipherError>;
}

/// Deterministic test cipher with an integrity trailer. Not used on Windows production.
#[derive(Debug, Default, Clone, Copy)]
pub struct TestCipher;

const TEST_MAGIC: &[u8] = b"GORKTEST";

impl VaultCipher for TestCipher {
    fn encrypt(&self, plaintext: &[u8]) -> Result<Vec<u8>, CipherError> {
        let mut out = Vec::with_capacity(TEST_MAGIC.len() + plaintext.len() + 4);
        out.extend_from_slice(TEST_MAGIC);
        for (i, byte) in plaintext.iter().enumerate() {
            out.push(byte ^ test_key(i));
        }
        out.extend_from_slice(&checksum(plaintext).to_le_bytes());
        Ok(out)
    }

    fn decrypt(&self, ciphertext: &[u8]) -> Result<Vec<u8>, CipherError> {
        if ciphertext.len() < TEST_MAGIC.len() + 4 || !ciphertext.starts_with(TEST_MAGIC) {
            return Err(CipherError::DecryptFailed);
        }
        let body = &ciphertext[TEST_MAGIC.len()..ciphertext.len() - 4];
        let mut plain = Vec::with_capacity(body.len());
        for (i, byte) in body.iter().enumerate() {
            plain.push(byte ^ test_key(i));
        }
        let expected = u32::from_le_bytes(
            ciphertext[ciphertext.len() - 4..]
                .try_into()
                .map_err(|_| CipherError::DecryptFailed)?,
        );
        if checksum(&plain) != expected {
            return Err(CipherError::DecryptFailed);
        }
        Ok(plain)
    }
}

fn test_key(index: usize) -> u8 {
    0xA5u8.wrapping_add((index as u8).wrapping_mul(31))
}

fn checksum(bytes: &[u8]) -> u32 {
    let mut hash = 0x811C_9DC5u32;
    for byte in bytes {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

/// Production cipher: DPAPI on Windows, test cipher on other hosts.
pub fn default_cipher() -> Box<dyn VaultCipher> {
    #[cfg(windows)]
    {
        Box::new(DpapiCipher)
    }
    #[cfg(not(windows))]
    {
        Box::new(TestCipher)
    }
}

#[cfg(windows)]
#[derive(Debug, Default, Clone, Copy)]
pub struct DpapiCipher;

#[cfg(windows)]
impl VaultCipher for DpapiCipher {
    fn encrypt(&self, plaintext: &[u8]) -> Result<Vec<u8>, CipherError> {
        dpapi_protect(plaintext)
    }

    fn decrypt(&self, ciphertext: &[u8]) -> Result<Vec<u8>, CipherError> {
        dpapi_unprotect(ciphertext)
    }
}

#[cfg(windows)]
fn dpapi_protect(plaintext: &[u8]) -> Result<Vec<u8>, CipherError> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: plaintext.len() as u32,
            pbData: plaintext.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB::default();
        CryptProtectData(
            &input,
            windows::core::PCWSTR::null(),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
        .map_err(|_| CipherError::EncryptFailed)?;
        if output.pbData.is_null() {
            return Err(CipherError::EncryptFailed);
        }
        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        zeroize_dpapi_blob(output.pbData, output.cbData);
        let _ = LocalFree(HLOCAL(output.pbData as *mut _));
        Ok(bytes)
    }
}

#[cfg(windows)]
fn dpapi_unprotect(ciphertext: &[u8]) -> Result<Vec<u8>, CipherError> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    unsafe {
        let input = CRYPT_INTEGER_BLOB {
            cbData: ciphertext.len() as u32,
            pbData: ciphertext.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB::default();
        CryptUnprotectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
        .map_err(|_| CipherError::DecryptFailed)?;
        if output.pbData.is_null() {
            return Err(CipherError::DecryptFailed);
        }
        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        zeroize_dpapi_blob(output.pbData, output.cbData);
        let _ = LocalFree(HLOCAL(output.pbData as *mut _));
        Ok(bytes)
    }
}

#[cfg(windows)]
fn zeroize_dpapi_blob(ptr: *mut u8, len: u32) {
    if ptr.is_null() || len == 0 {
        return;
    }
    unsafe {
        zeroize_bytes(std::slice::from_raw_parts_mut(ptr, len as usize));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cipher_round_trip_and_rejects_corruption() {
        let cipher = TestCipher;
        let encrypted = cipher.encrypt(b"secret-bytes").unwrap();
        assert_ne!(encrypted, b"secret-bytes");
        assert_eq!(cipher.decrypt(&encrypted).unwrap(), b"secret-bytes");
        let mut corrupted = encrypted.clone();
        let last = corrupted.len() - 1;
        corrupted[last] ^= 0xFF;
        assert_eq!(
            cipher.decrypt(&corrupted).unwrap_err(),
            CipherError::DecryptFailed
        );
        assert_eq!(
            cipher.decrypt(b"nope").unwrap_err(),
            CipherError::DecryptFailed
        );
    }
}
