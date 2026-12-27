//! Volatile zero-fill helpers for plaintext secrets.
//!
//! `compiler_fence` keeps LLVM from eliding the stores before drop.

use std::sync::atomic::{compiler_fence, Ordering};

/// Overwrite `buf` with zeros using volatile stores.
pub fn zeroize_bytes(buf: &mut [u8]) {
    for byte in buf.iter_mut() {
        unsafe {
            std::ptr::write_volatile(byte, 0);
        }
    }
    compiler_fence(Ordering::SeqCst);
}

/// Overwrite a `String`'s UTF-8 buffer, then clear it.
pub fn zeroize_string(value: &mut String) {
    unsafe {
        zeroize_bytes(value.as_bytes_mut());
    }
    value.clear();
}

/// Overwrite a `Vec<u8>` and then clear it.
pub fn zeroize_vec(value: &mut Vec<u8>) {
    zeroize_bytes(value.as_mut_slice());
    value.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeroize_bytes_clears_buffer() {
        let mut buf = *b"super-secret";
        zeroize_bytes(&mut buf);
        assert!(buf.iter().all(|b| *b == 0));
    }

    #[test]
    fn zeroize_string_clears_and_empties() {
        let mut secret = String::from("totp-secret-value");
        zeroize_string(&mut secret);
        assert!(secret.is_empty());
    }
}
