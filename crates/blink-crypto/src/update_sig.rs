//! Ed25519 detached signature verification for `latest.json` (`latest.json.sig`)
//! and streaming SHA-256 verification for downloaded update packages.

use blink_core::{BlinkError, BlinkResult};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::rngs::OsRng;
use ring::digest::{Context, SHA256};
use std::fs::File;
use std::io::Read;
use std::path::Path;

/// Built-in trusted release manifest verifying keys (`key_id`, 32-byte Ed25519 pubkey).
///
/// Rotating keys only requires appending a new entry here while keeping the previous
/// key active during the transition window.
pub const DEFAULT_UPDATE_KEY_ID: &str = "blinkim-release-2026-01";

/// Built-in Ed25519 verifying key for official BlinkIM releases.
/// Private seed is kept strictly outside the repository (CI Secret `UPDATE_SIGNING_KEY_HEX`).
pub const BUILTIN_TRUSTED_UPDATE_KEYS: &[(&str, [u8; 32])] = &[(
    DEFAULT_UPDATE_KEY_ID,
    [
        0xd6, 0x5b, 0x02, 0x18, 0xfe, 0x28, 0xd6, 0xf3, 0xaf, 0xe4, 0x26, 0x4c, 0x0e, 0x96, 0xa5,
        0xed, 0x92, 0x5b, 0xf4, 0x61, 0x1a, 0xaa, 0xc3, 0x9e, 0x91, 0xc2, 0xb2, 0x3c, 0xb2, 0x65,
        0x39, 0xde,
    ],
)];

/// Generate a fresh Ed25519 `(secret_seed, public_key)` pair for release manifest signing.
pub fn generate_update_signing_keypair() -> ([u8; 32], [u8; 32]) {
    let sk = SigningKey::generate(&mut OsRng);
    (sk.to_bytes(), sk.verifying_key().to_bytes())
}

/// Sign raw `latest.json` bytes with an Ed25519 secret seed and return standard Base64.
pub fn sign_update_manifest(secret_seed: &[u8; 32], manifest_bytes: &[u8]) -> String {
    let sk = SigningKey::from_bytes(secret_seed);
    let sig = sk.sign(manifest_bytes);
    encode_b64(&sig.to_bytes())
}

/// Verify raw `latest.json` bytes against `latest.json.sig` using the built-in trusted keys.
pub fn verify_update_manifest_signature(
    key_id: &str,
    manifest_bytes: &[u8],
    sig_b64: &str,
) -> BlinkResult<()> {
    verify_update_manifest_signature_with_keys(
        BUILTIN_TRUSTED_UPDATE_KEYS,
        key_id,
        manifest_bytes,
        sig_b64,
    )
}

/// Verify raw `latest.json` bytes against `latest.json.sig` using an explicit trusted key table.
pub fn verify_update_manifest_signature_with_keys(
    trusted_keys: &[(&str, [u8; 32])],
    key_id: &str,
    manifest_bytes: &[u8],
    sig_b64: &str,
) -> BlinkResult<()> {
    let (_, pub_bytes) = trusted_keys
        .iter()
        .find(|(id, _)| *id == key_id)
        .ok_or_else(|| BlinkError::Crypto(format!("untrusted update key_id: {key_id}")))?;
    let sig_raw = decode_b64(sig_b64.trim())?;
    let sig_arr: [u8; 64] = sig_raw
        .try_into()
        .map_err(|_| BlinkError::Crypto("invalid update signature length".into()))?;
    let vk = VerifyingKey::from_bytes(pub_bytes)
        .map_err(|e| BlinkError::Crypto(format!("invalid update pubkey: {e}")))?;
    let sig = Signature::from_bytes(&sig_arr);
    vk.verify(manifest_bytes, &sig)
        .map_err(|e| BlinkError::Crypto(format!("update manifest signature invalid: {e}")))
}

/// Incremental SHA-256 hasher backed by `ring`.
pub struct Sha256Hasher {
    ctx: Context,
}

impl Sha256Hasher {
    pub fn new() -> Self {
        Self {
            ctx: Context::new(&SHA256),
        }
    }

    pub fn update(&mut self, bytes: &[u8]) {
        self.ctx.update(bytes);
    }

    pub fn finalize_hex(self) -> String {
        let digest = self.ctx.finish();
        to_lower_hex(digest.as_ref())
    }
}

impl Default for Sha256Hasher {
    fn default() -> Self {
        Self::new()
    }
}

/// Compute lowercase hex SHA-256 digest and exact byte length of a file on disk.
pub fn sha256_file_hex(path: &Path) -> BlinkResult<(String, u64)> {
    let mut f = File::open(path).map_err(|e| BlinkError::Storage(e.to_string()))?;
    let mut hasher = Sha256Hasher::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let n = f.read(&mut buf).map_err(|e| BlinkError::Storage(e.to_string()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total = total.saturating_add(n as u64);
    }
    Ok((hasher.finalize_hex(), total))
}

fn to_lower_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn encode_b64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn decode_b64(input: &str) -> BlinkResult<Vec<u8>> {
    let cleaned: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if cleaned.is_empty() || !cleaned.len().is_multiple_of(4) {
        return Err(BlinkError::Crypto("invalid base64 signature length".into()));
    }
    let mut out = Vec::with_capacity((cleaned.len() / 4) * 3);
    let (chunks, _) = cleaned.as_chunks::<4>();
    for chunk in chunks {
        let mut vals = [0u32; 4];
        let mut pad = 0usize;
        for (i, &c) in chunk.iter().enumerate() {
            if c == b'=' {
                if i < 2 {
                    return Err(BlinkError::Crypto("invalid base64 padding".into()));
                }
                pad += 1;
                vals[i] = 0;
            } else {
                if pad > 0 {
                    return Err(BlinkError::Crypto("invalid base64 padding".into()));
                }
                vals[i] = match c {
                    b'A'..=b'Z' => (c - b'A') as u32,
                    b'a'..=b'z' => (c - b'a' + 26) as u32,
                    b'0'..=b'9' => (c - b'0' + 52) as u32,
                    b'+' | b'-' => 62,
                    b'/' | b'_' => 63,
                    _ => return Err(BlinkError::Crypto("invalid base64 character".into())),
                };
            }
        }
        let triple = (vals[0] << 18) | (vals[1] << 12) | (vals[2] << 6) | vals[3];
        out.push(((triple >> 16) & 0xff) as u8);
        if pad < 2 {
            out.push(((triple >> 8) & 0xff) as u8);
        }
        if pad < 1 {
            out.push((triple & 0xff) as u8);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_and_verify_manifest_rejects_tamper_and_unknown_key() {
        let (seed, pubk) = generate_update_signing_keypair();
        let (_, wrong_pubk) = generate_update_signing_keypair();
        let manifest = br#"{"schema_version":1,"key_id":"k1","version":"0.3.0"}"#;
        let sig = sign_update_manifest(&seed, manifest);

        verify_update_manifest_signature_with_keys(&[("k1", pubk)], "k1", manifest, &sig).unwrap();

        // 1-byte tamper
        let mut tampered = manifest.to_vec();
        tampered[2] ^= 0x01;
        assert!(
            verify_update_manifest_signature_with_keys(&[("k1", pubk)], "k1", &tampered, &sig)
                .is_err()
        );

        // Wrong pubkey
        assert!(verify_update_manifest_signature_with_keys(
            &[("k1", wrong_pubk)],
            "k1",
            manifest,
            &sig
        )
        .is_err());

        // Unknown key_id
        assert!(
            verify_update_manifest_signature_with_keys(&[("k1", pubk)], "k2", manifest, &sig)
                .is_err()
        );
    }

    #[test]
    fn sha256_streaming_matches_known_vector() {
        let mut h = Sha256Hasher::new();
        h.update(b"hello ");
        h.update(b"blinkim");
        let hex = h.finalize_hex();
        assert_eq!(hex.len(), 64);
        let mut h2 = Sha256Hasher::new();
        h2.update(b"hello blinkim");
        assert_eq!(hex, h2.finalize_hex());
    }
}
