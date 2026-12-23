//! Password-encrypted `.blinkbackup` vault & identity backup codec.
//!
//! Format (v1):
//! - `MAGIC`: 8 bytes (`b"BLINKBK1"`)
//! - `kdf_iters`: 4 bytes big-endian `u32` (PBKDF2-HMAC-SHA256 iterations, default 600,000)
//! - `salt`: 16 bytes random salt
//! - `nonce`: 24 bytes random XChaCha20-Poly1305 nonce
//! - `ciphertext`: variable-length AEAD ciphertext + 16-byte Poly1305 tag
//!   (AAD = `MAGIC || kdf_iters_be || salt`)

use crate::{aead_decrypt, aead_encrypt, StoredIdentitySecret};
use blink_core::{BlinkError, BlinkResult, DeviceId, TotpEntryPayload};
use rand::rngs::OsRng;
use rand::RngCore;
use ring::pbkdf2;
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;

pub const BACKUP_MAGIC: &[u8; 8] = b"BLINKBK1";
const HEADER_LEN: usize = 8 + 4 + 16 + 24;
pub const BACKUP_FORMAT_VERSION: u32 = 1;
pub const DEFAULT_PBKDF2_ITERATIONS: u32 = 600_000;
pub const MIN_PBKDF2_ITERATIONS: u32 = 10_000;
pub(crate) const MAX_PBKDF2_ITERATIONS: u32 = 5_000_000;
pub const MIN_BACKUP_PASSPHRASE_LEN: usize = 6;

/// Decrypted contents of a `.blinkbackup` archive.
#[derive(Clone, Serialize, Deserialize)]
pub struct BlinkBackupPayload {
    pub version: u32,
    pub exported_at_ms: u64,
    pub source_device_id: Option<DeviceId>,
    pub source_nickname: Option<String>,
    pub identity: Option<StoredIdentitySecret>,
    pub totp_entries: Vec<TotpEntryPayload>,
}

impl std::fmt::Debug for BlinkBackupPayload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BlinkBackupPayload")
            .field("version", &self.version)
            .field("exported_at_ms", &self.exported_at_ms)
            .field("source_device_id", &self.source_device_id)
            .field("source_nickname", &self.source_nickname)
            .field("has_identity", &self.identity.is_some())
            .field("totp_count", &self.totp_entries.len())
            .finish()
    }
}

pub(crate) fn derive_backup_key(
    passphrase: &str,
    salt: &[u8; 16],
    iterations: u32,
) -> BlinkResult<[u8; 32]> {
    let iters = NonZeroU32::new(iterations)
        .ok_or_else(|| BlinkError::InvalidArgument("KDF iterations must be non-zero".into()))?;
    let mut key = [0u8; 32];
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        iters,
        salt,
        passphrase.as_bytes(),
        &mut key,
    );
    Ok(key)
}

/// Encrypt a `BlinkBackupPayload` with PBKDF2-HMAC-SHA256 (600,000 iterations) + XChaCha20-Poly1305.
pub fn seal_backup(payload: &BlinkBackupPayload, passphrase: &str) -> BlinkResult<Vec<u8>> {
    seal_backup_with_iterations(payload, passphrase, DEFAULT_PBKDF2_ITERATIONS)
}

/// Encrypt a `BlinkBackupPayload` with an explicit PBKDF2 iteration count (within safe bounds).
pub fn seal_backup_with_iterations(
    payload: &BlinkBackupPayload,
    passphrase: &str,
    iterations: u32,
) -> BlinkResult<Vec<u8>> {
    if passphrase.trim().len() < MIN_BACKUP_PASSPHRASE_LEN {
        return Err(BlinkError::InvalidArgument(format!(
            "backup passphrase must be at least {MIN_BACKUP_PASSPHRASE_LEN} characters"
        )));
    }
    if !(MIN_PBKDF2_ITERATIONS..=MAX_PBKDF2_ITERATIONS).contains(&iterations) {
        return Err(BlinkError::InvalidArgument(format!(
            "unsupported KDF iteration count: {iterations}"
        )));
    }
    let plain = serde_json::to_vec(payload)
        .map_err(|e| BlinkError::Crypto(format!("serialize backup payload failed: {e}")))?;
    let mut salt = [0u8; 16];
    OsRng.fill_bytes(&mut salt);
    let key = derive_backup_key(passphrase, &salt, iterations)?;

    let mut aad = [0u8; 8 + 4 + 16];
    aad[..8].copy_from_slice(BACKUP_MAGIC);
    aad[8..12].copy_from_slice(&iterations.to_be_bytes());
    aad[12..28].copy_from_slice(&salt);

    let (nonce, ciphertext) = aead_encrypt(&key, &aad, &plain)?;
    let mut out = Vec::with_capacity(HEADER_LEN + ciphertext.len());
    out.extend_from_slice(&aad);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

/// Decrypt and authenticate a `.blinkbackup` archive using `passphrase`.
pub fn open_backup(archive: &[u8], passphrase: &str) -> BlinkResult<BlinkBackupPayload> {
    if passphrase.is_empty() {
        return Err(BlinkError::InvalidArgument(
            "backup passphrase cannot be empty".into(),
        ));
    }
    if archive.len() < HEADER_LEN + 16 {
        return Err(BlinkError::InvalidArgument(
            "invalid backup file: truncated header".into(),
        ));
    }
    if &archive[..8] != BACKUP_MAGIC {
        return Err(BlinkError::InvalidArgument(
            "invalid backup file: unrecognized magic header".into(),
        ));
    }
    let iterations = u32::from_be_bytes(archive[8..12].try_into().unwrap());
    if !(MIN_PBKDF2_ITERATIONS..=MAX_PBKDF2_ITERATIONS).contains(&iterations) {
        return Err(BlinkError::InvalidArgument(format!(
            "unsupported backup KDF iterations: {iterations}"
        )));
    }
    let salt: [u8; 16] = archive[12..28].try_into().unwrap();
    let nonce: [u8; 24] = archive[28..52].try_into().unwrap();
    let aad = &archive[..28];
    let ciphertext = &archive[52..];

    let key = derive_backup_key(passphrase, &salt, iterations)?;
    let plain = aead_decrypt(&key, &nonce, aad, ciphertext).map_err(|_| {
        BlinkError::Crypto("invalid backup passphrase or corrupted backup archive".into())
    })?;
    let payload: BlinkBackupPayload = serde_json::from_slice(&plain)
        .map_err(|e| BlinkError::Crypto(format!("corrupted backup payload JSON: {e}")))?;
    if payload.version != BACKUP_FORMAT_VERSION {
        return Err(BlinkError::InvalidArgument(format!(
            "unsupported backup payload version: {}",
            payload.version
        )));
    }
    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DeviceIdentity;
    use blink_core::TotpAlgorithm;

    fn sample_payload() -> BlinkBackupPayload {
        let id = DeviceIdentity::generate();
        BlinkBackupPayload {
            version: BACKUP_FORMAT_VERSION,
            exported_at_ms: 1_700_000_000_000,
            source_device_id: Some(id.device_id()),
            source_nickname: Some("MacBook-Pro".into()),
            identity: Some(id.export_secret()),
            totp_entries: vec![TotpEntryPayload {
                issuer: "GitHub".into(),
                account: "alice@example.com".into(),
                secret: b"12345678901234567890".to_vec(),
                algorithm: TotpAlgorithm::Sha256,
                digits: 6,
                period: 30,
                note: "primary".into(),
                pinned: true,
                sort_order: 1,
                created_at_ms: 1_700_000_000_000,
            }],
        }
    }

    #[test]
    fn backup_roundtrip_hides_plaintext_and_rejects_wrong_passphrase_or_tamper() {
        let payload = sample_payload();
        let archive =
            seal_backup_with_iterations(&payload, "correct-horse-battery", 10_000).unwrap();

        // No plaintext leakage in ciphertext.
        assert!(!archive
            .windows(b"GitHub".len())
            .any(|w| w == b"GitHub"));
        assert!(!archive
            .windows(b"12345678901234567890".len())
            .any(|w| w == b"12345678901234567890"));

        // Correct passphrase restores identity + TOTP entries verbatim.
        let opened = open_backup(&archive, "correct-horse-battery").unwrap();
        assert_eq!(opened.version, BACKUP_FORMAT_VERSION);
        assert_eq!(opened.source_device_id, payload.source_device_id);
        assert_eq!(opened.totp_entries.len(), 1);
        assert_eq!(opened.totp_entries[0].issuer, "GitHub");
        assert_eq!(opened.totp_entries[0].secret, b"12345678901234567890");
        assert_eq!(
            opened.identity.as_ref().unwrap().ed25519_secret,
            payload.identity.as_ref().unwrap().ed25519_secret
        );

        // Wrong passphrase fails authentication.
        assert!(open_backup(&archive, "wrong-passphrase").is_err());

        // Tampering header (AAD) or ciphertext fails authentication.
        let mut tampered_aad = archive.clone();
        tampered_aad[12] ^= 0x01;
        assert!(open_backup(&tampered_aad, "correct-horse-battery").is_err());

        let mut tampered_ct = archive.clone();
        let last = tampered_ct.len() - 1;
        tampered_ct[last] ^= 0x80;
        assert!(open_backup(&tampered_ct, "correct-horse-battery").is_err());

        // Short passphrase & bad magic rejected.
        assert!(seal_backup_with_iterations(&payload, "12345", 10_000).is_err());
        assert!(open_backup(b"NOTBLINK", "correct-horse-battery").is_err());
    }
}
