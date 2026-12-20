//! RFC 6238 TOTP generation, Base32 encoding/decoding, `otpauth://` URI parsing,
//! and Google Authenticator `otpauth-migration://` batch import.

use blink_core::{BlinkError, BlinkResult, TotpAlgorithm};
use ring::hmac;

mod migration;
mod otpauth;
#[cfg(test)]
mod tests;

pub use migration::parse_otpauth_migration_uri;
pub use otpauth::{format_otpauth_uri, parse_otpauth_uri};

const BASE32_ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// Parsed components of an `otpauth://totp/...` URI.
#[derive(Clone, PartialEq, Eq)]
pub struct ParsedOtpAuth {
    pub issuer: String,
    pub account: String,
    pub secret: Vec<u8>,
    pub algorithm: TotpAlgorithm,
    pub digits: u8,
    pub period: u32,
}

impl std::fmt::Debug for ParsedOtpAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ParsedOtpAuth")
            .field("issuer", &self.issuer)
            .field("account", &self.account)
            .field("secret", &"<redacted>")
            .field("algorithm", &self.algorithm)
            .field("digits", &self.digits)
            .field("period", &self.period)
            .finish()
    }
}

/// Decode an RFC 4648 Base32 secret (case-insensitive, ignores spaces and hyphens, optional `=` padding).
pub fn decode_base32(input: &str) -> BlinkResult<Vec<u8>> {
    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace() && *b != b'-')
        .map(|b| b.to_ascii_uppercase())
        .collect();

    if cleaned.is_empty() {
        return Err(BlinkError::InvalidArgument(
            "TOTP secret cannot be empty".to_string(),
        ));
    }

    let unpadded = match cleaned.iter().position(|&b| b == b'=') {
        Some(idx) => {
            if cleaned[idx..].iter().any(|&b| b != b'=') {
                return Err(BlinkError::InvalidArgument(
                    "invalid Base32 padding in TOTP secret".to_string(),
                ));
            }
            &cleaned[..idx]
        }
        None => &cleaned[..],
    };

    if unpadded.is_empty() {
        return Err(BlinkError::InvalidArgument(
            "TOTP secret cannot be empty".to_string(),
        ));
    }

    if matches!(unpadded.len() % 8, 1 | 3 | 6) {
        return Err(BlinkError::InvalidArgument(
            "invalid Base32 length in TOTP secret".to_string(),
        ));
    }

    let mut out = Vec::with_capacity((unpadded.len() * 5) / 8);
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;

    for &byte in unpadded {
        let val = match byte {
            b'A'..=b'Z' => (byte - b'A') as u32,
            b'2'..=b'7' => (byte - b'2' + 26) as u32,
            _ => {
                return Err(BlinkError::InvalidArgument(
                    "invalid Base32 character in TOTP secret".to_string(),
                ));
            }
        };
        buffer = (buffer << 5) | val;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xff) as u8);
        }
    }

    if out.is_empty() || out.len() > 256 {
        return Err(BlinkError::InvalidArgument(
            "TOTP secret length out of supported range".to_string(),
        ));
    }

    Ok(out)
}

/// Encode raw secret bytes as unpadded uppercase RFC 4648 Base32.
pub fn encode_base32(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity((bytes.len() * 8).div_ceil(5));
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for &b in bytes {
        buffer = (buffer << 8) | b as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(BASE32_ALPHABET[((buffer >> bits) & 0x1f) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(BASE32_ALPHABET[((buffer << (5 - bits)) & 0x1f) as usize] as char);
    }
    out
}

/// Validate TOTP parameters (`digits` in `{6, 8}`, `period` in `5..=300`, non-empty secret).
pub fn validate_totp_params(secret: &[u8], digits: u8, period: u32) -> BlinkResult<()> {
    if secret.is_empty() || secret.len() > 256 {
        return Err(BlinkError::InvalidArgument(
            "TOTP secret length out of supported range".to_string(),
        ));
    }
    if digits != 6 && digits != 8 {
        return Err(BlinkError::InvalidArgument(format!(
            "unsupported TOTP digits: {digits} (expected 6 or 8)"
        )));
    }
    if !(5..=300).contains(&period) {
        return Err(BlinkError::InvalidArgument(format!(
            "unsupported TOTP period: {period} (expected 5..=300 seconds)"
        )));
    }
    Ok(())
}

/// Compute a stable domain-separated fingerprint to detect duplicate TOTP secrets without leaking them.
pub fn totp_secret_fingerprint(
    secret: &[u8],
    algorithm: TotpAlgorithm,
    digits: u8,
    period: u32,
) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"blinkim.totp.secret.fp.v1");
    hasher.update(&[algorithm as u8, digits]);
    hasher.update(&period.to_be_bytes());
    hasher.update(secret);
    *hasher.finalize().as_bytes()
}

fn generate_hotp(secret: &[u8], algorithm: TotpAlgorithm, digits: u8, counter: u64) -> String {
    let ring_alg = match algorithm {
        TotpAlgorithm::Sha1 => hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY,
        TotpAlgorithm::Sha256 => hmac::HMAC_SHA256,
        TotpAlgorithm::Sha512 => hmac::HMAC_SHA512,
    };
    let key = hmac::Key::new(ring_alg, secret);
    let tag = hmac::sign(&key, &counter.to_be_bytes());
    let digest = tag.as_ref();
    let offset = (digest[digest.len() - 1] & 0x0f) as usize;
    let bin_code = ((digest[offset] as u32 & 0x7f) << 24)
        | ((digest[offset + 1] as u32) << 16)
        | ((digest[offset + 2] as u32) << 8)
        | (digest[offset + 3] as u32);
    let modulo = 10u32.pow(digits as u32);
    format!("{:0width$}", bin_code % modulo, width = digits as usize)
}

/// Generate a single RFC 6238 TOTP code at `unix_secs`.
pub fn generate_totp(
    secret: &[u8],
    algorithm: TotpAlgorithm,
    digits: u8,
    period: u32,
    unix_secs: u64,
) -> BlinkResult<String> {
    validate_totp_params(secret, digits, period)?;
    let counter = unix_secs / period as u64;
    Ok(generate_hotp(secret, algorithm, digits, counter))
}

/// Compute `(current_code, next_code, remaining_secs)` for `unix_secs` (`remaining_secs` in `1..=period`).
pub fn totp_window(
    secret: &[u8],
    algorithm: TotpAlgorithm,
    digits: u8,
    period: u32,
    unix_secs: u64,
) -> BlinkResult<(String, String, u32)> {
    validate_totp_params(secret, digits, period)?;
    let period_u64 = period as u64;
    let counter = unix_secs / period_u64;
    let elapsed = (unix_secs % period_u64) as u32;
    let remaining = period - elapsed;
    let current = generate_hotp(secret, algorithm, digits, counter);
    let next = generate_hotp(secret, algorithm, digits, counter.saturating_add(1));
    Ok((current, next, remaining))
}
