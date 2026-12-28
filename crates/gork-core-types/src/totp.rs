//! Local RFC 4226 / RFC 6238 TOTP. No network calls and no telemetry.

use hmac::{Hmac, Mac};
use sha1::Sha1;
use sha2::{Sha256, Sha512};

pub const TOTP_DEFAULT_DIGITS: u32 = 6;
pub const TOTP_DEFAULT_PERIOD: u64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TotpAlgorithm {
    #[default]
    Sha1,
    Sha256,
    Sha512,
}

impl TotpAlgorithm {
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_uppercase().as_str() {
            "SHA256" | "SHA-256" => Self::Sha256,
            "SHA512" | "SHA-512" => Self::Sha512,
            _ => Self::Sha1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TotpParams {
    pub secret: Vec<u8>,
    pub algorithm: TotpAlgorithm,
    pub digits: u32,
    pub period: u64,
}

impl Default for TotpParams {
    fn default() -> Self {
        Self {
            secret: Vec::new(),
            algorithm: TotpAlgorithm::Sha1,
            digits: TOTP_DEFAULT_DIGITS,
            period: TOTP_DEFAULT_PERIOD,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TotpCode {
    pub code: String,
    pub remaining_secs: u64,
    pub period: u64,
}

/// Decode RFC 4648 Base32, ignoring ASCII whitespace and `=` padding.
pub fn decode_base32(input: &str) -> Option<Vec<u8>> {
    let mut bits: u32 = 0;
    let mut bit_count: u32 = 0;
    let mut out = Vec::new();
    for ch in input.chars() {
        if ch.is_ascii_whitespace() || ch == '=' || ch == '-' {
            continue;
        }
        let value = match ch.to_ascii_uppercase() {
            'A'..='Z' => ch.to_ascii_uppercase() as u32 - 'A' as u32,
            '2'..='7' => ch as u32 - '2' as u32 + 26,
            _ => return None,
        };
        bits = (bits << 5) | value;
        bit_count += 5;
        if bit_count >= 8 {
            bit_count -= 8;
            out.push(((bits >> bit_count) & 0xFF) as u8);
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

pub fn parse_otpauth_or_base32(input: &str) -> Option<TotpParams> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.to_ascii_lowercase().starts_with("otpauth://") {
        parse_otpauth(trimmed)
    } else {
        Some(TotpParams {
            secret: decode_base32(trimmed)?,
            ..TotpParams::default()
        })
    }
}

pub fn parse_otpauth(uri: &str) -> Option<TotpParams> {
    let trimmed = uri.trim();
    let rest = trimmed
        .strip_prefix("otpauth://")
        .or_else(|| trimmed.strip_prefix("OTPAUTH://"))?;
    let (kind, rest) = rest.split_once('/')?;
    if !kind.eq_ignore_ascii_case("totp") {
        return None;
    }
    let query = rest.split_once('?').map(|(_, q)| q).unwrap_or("");
    let mut secret = None;
    let mut algorithm = TotpAlgorithm::Sha1;
    let mut digits = TOTP_DEFAULT_DIGITS;
    let mut period = TOTP_DEFAULT_PERIOD;
    for pair in query.split('&') {
        let Some((key, value)) = pair.split_once('=') else {
            continue;
        };
        let decoded = percent_decode(value);
        match key.to_ascii_lowercase().as_str() {
            "secret" => secret = decode_base32(&decoded),
            "algorithm" => algorithm = TotpAlgorithm::parse(&decoded),
            "digits" => {
                if let Ok(parsed) = decoded.parse::<u32>() {
                    if (6..=8).contains(&parsed) {
                        digits = parsed;
                    }
                }
            }
            "period" => {
                if let Ok(parsed) = decoded.parse::<u64>() {
                    if parsed > 0 && parsed <= 300 {
                        period = parsed;
                    }
                }
            }
            _ => {}
        }
    }
    Some(TotpParams {
        secret: secret?,
        algorithm,
        digits,
        period,
    })
}

pub fn hotp(secret: &[u8], counter: u64, digits: u32, algorithm: TotpAlgorithm) -> Option<String> {
    if secret.is_empty() || digits == 0 || digits > 9 {
        return None;
    }
    let mut msg = [0u8; 8];
    msg.copy_from_slice(&counter.to_be_bytes());
    let hmac = hmac_digest(algorithm, secret, &msg)?;
    let offset = (hmac[hmac.len() - 1] & 0x0F) as usize;
    if offset + 4 > hmac.len() {
        return None;
    }
    let bin = ((u32::from(hmac[offset]) & 0x7F) << 24)
        | (u32::from(hmac[offset + 1]) << 16)
        | (u32::from(hmac[offset + 2]) << 8)
        | u32::from(hmac[offset + 3]);
    let modulo = 10u32.pow(digits);
    Some(format!("{:0width$}", bin % modulo, width = digits as usize))
}

pub fn totp_at(params: &TotpParams, unix_secs: u64) -> Option<TotpCode> {
    if params.period == 0 {
        return None;
    }
    let counter = unix_secs / params.period;
    let code = hotp(&params.secret, counter, params.digits, params.algorithm)?;
    let remaining = params.period - (unix_secs % params.period);
    Some(TotpCode {
        code,
        remaining_secs: remaining,
        period: params.period,
    })
}

pub fn totp_now(secret_or_uri: &str, unix_secs: u64) -> Option<TotpCode> {
    let params = parse_otpauth_or_base32(secret_or_uri)?;
    totp_at(&params, unix_secs)
}

fn hmac_digest(algorithm: TotpAlgorithm, key: &[u8], message: &[u8]) -> Option<Vec<u8>> {
    match algorithm {
        TotpAlgorithm::Sha1 => {
            let mut mac = Hmac::<Sha1>::new_from_slice(key).ok()?;
            mac.update(message);
            Some(mac.finalize().into_bytes().to_vec())
        }
        TotpAlgorithm::Sha256 => {
            let mut mac = Hmac::<Sha256>::new_from_slice(key).ok()?;
            mac.update(message);
            Some(mac.finalize().into_bytes().to_vec())
        }
        TotpAlgorithm::Sha512 => {
            let mut mac = Hmac::<Sha512>::new_from_slice(key).ok()?;
            mac.update(message);
            Some(mac.finalize().into_bytes().to_vec())
        }
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (from_hex(bytes[i + 1]), from_hex(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn from_hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RFC_SECRET: &[u8] = b"12345678901234567890";
    const RFC_SECRET_SHA256: &[u8] = b"12345678901234567890123456789012";
    const RFC_SECRET_SHA512: &[u8] =
        b"1234567890123456789012345678901234567890123456789012345678901234";

    #[test]
    fn rfc4226_hotp_vectors() {
        let expected = [
            "755224", "287082", "359152", "969429", "338314", "254676", "287922", "162583",
            "399871", "520489",
        ];
        for (counter, code) in expected.iter().enumerate() {
            assert_eq!(
                hotp(RFC_SECRET, counter as u64, 6, TotpAlgorithm::Sha1).as_deref(),
                Some(*code)
            );
        }
    }

    #[test]
    fn rfc6238_totp_vectors() {
        let cases = [
            (59u64, TotpAlgorithm::Sha1, RFC_SECRET, "94287082"),
            (59, TotpAlgorithm::Sha256, RFC_SECRET_SHA256, "46119246"),
            (59, TotpAlgorithm::Sha512, RFC_SECRET_SHA512, "90693936"),
            (1111111109, TotpAlgorithm::Sha1, RFC_SECRET, "07081804"),
            (
                1111111109,
                TotpAlgorithm::Sha256,
                RFC_SECRET_SHA256,
                "68084774",
            ),
            (
                1111111109,
                TotpAlgorithm::Sha512,
                RFC_SECRET_SHA512,
                "25091201",
            ),
            (1111111111, TotpAlgorithm::Sha1, RFC_SECRET, "14050471"),
            (
                1111111111,
                TotpAlgorithm::Sha256,
                RFC_SECRET_SHA256,
                "67062674",
            ),
            (
                1111111111,
                TotpAlgorithm::Sha512,
                RFC_SECRET_SHA512,
                "99943326",
            ),
            (1234567890, TotpAlgorithm::Sha1, RFC_SECRET, "89005924"),
            (
                1234567890,
                TotpAlgorithm::Sha256,
                RFC_SECRET_SHA256,
                "91819424",
            ),
            (
                1234567890,
                TotpAlgorithm::Sha512,
                RFC_SECRET_SHA512,
                "93441116",
            ),
            (2000000000, TotpAlgorithm::Sha1, RFC_SECRET, "69279037"),
            (
                2000000000,
                TotpAlgorithm::Sha256,
                RFC_SECRET_SHA256,
                "90698825",
            ),
            (
                2000000000,
                TotpAlgorithm::Sha512,
                RFC_SECRET_SHA512,
                "38618901",
            ),
            (20000000000, TotpAlgorithm::Sha1, RFC_SECRET, "65353130"),
            (
                20000000000,
                TotpAlgorithm::Sha256,
                RFC_SECRET_SHA256,
                "77737706",
            ),
            (
                20000000000,
                TotpAlgorithm::Sha512,
                RFC_SECRET_SHA512,
                "47863826",
            ),
        ];
        for (time, algorithm, secret, expected) in cases {
            let params = TotpParams {
                secret: secret.to_vec(),
                algorithm,
                digits: 8,
                period: 30,
            };
            let code = totp_at(&params, time).expect("totp");
            assert_eq!(code.code, expected, "t={time} alg={algorithm:?}");
            assert!(code.remaining_secs <= 30);
        }
    }

    #[test]
    fn base32_ignores_whitespace_and_padding() {
        let decoded = decode_base32("GEZD GNBV GY3T QOJQ GEZD GNBV GY3T QOJQ====").unwrap();
        assert_eq!(decoded, RFC_SECRET);
        assert!(decode_base32("!!!!").is_none());
    }

    #[test]
    fn otpauth_uri_parses_algorithm_digits_period() {
        let params = parse_otpauth(
            "otpauth://totp/Example:ada?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&algorithm=SHA256&digits=8&period=45",
        )
        .unwrap();
        assert_eq!(params.secret, RFC_SECRET);
        assert_eq!(params.algorithm, TotpAlgorithm::Sha256);
        assert_eq!(params.digits, 8);
        assert_eq!(params.period, 45);
        let code = totp_now("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ", 59).unwrap();
        assert_eq!(code.code, "287082");
        assert_eq!(code.remaining_secs, 1);
    }

    #[test]
    fn otpauth_hotp_is_rejected() {
        assert!(parse_otpauth(
            "otpauth://hotp/Example:ada?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&counter=1",
        )
        .is_none());
        assert!(parse_otpauth(
            "otpauth://totp/Example:ada?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ",
        )
        .is_some());
    }
}
