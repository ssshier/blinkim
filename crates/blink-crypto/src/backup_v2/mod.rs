//! Streaming chunk-encrypted `.blinkbackup` v2 (`BLINKBK2`) container codec.
//!
//! Layout:
//! - Header (48 bytes, AAD for Manifest AEAD):
//!   `MAGIC(8) || version(4 BE) || flags(4 BE) || kdf_iters(4 BE) || salt(16) || manifest_offset(8 BE) || manifest_ct_len(4 BE)`
//! - Encrypted chunk stream starting at offset 48 (`0..total_chunks`):
//!   `chunk_index(4 BE) || plain_len(4 BE) || is_final(1) || nonce(24) || ciphertext(plain_len + 16)`
//! - Encrypted Manifest footer at `manifest_offset`:
//!   `manifest_nonce(24) || manifest_ciphertext(manifest_ct_len)`

mod reader;
mod writer;
#[cfg(test)]
mod tests;

pub use reader::{inspect_backup_reader, BackupV2Reader};
pub use writer::BackupV2Writer;

use blink_core::{AppBackupSummary, BlinkError, BlinkResult, DeviceId, PlatformOs};
use ring::pbkdf2;
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;

pub const BACKUP_V2_MAGIC: &[u8; 8] = b"BLINKBK2";
pub const BACKUP_V2_FORMAT_VERSION: u32 = 2;
pub const BACKUP_V2_HEADER_LEN: usize = 48;
pub const BACKUP_V2_NONCE_LEN: usize = 24;
pub const BACKUP_V2_TAG_LEN: usize = 16;
pub const MAX_MANIFEST_CT_LEN: usize = 1024 * 1024;
pub const MAX_RECORD_FRAME_LEN: usize = 4 * 1024 * 1024;
pub const DEFAULT_PBKDF2_ITERATIONS: u32 = 600_000;
pub const MIN_PBKDF2_ITERATIONS: u32 = 10_000;
pub(crate) const MAX_PBKDF2_ITERATIONS: u32 = 5_000_000;
pub const MIN_BACKUP_PASSPHRASE_LEN: usize = 8;
pub(crate) const STREAM_KEY_CONTEXT: &str = "blinkim-backup-v2-stream";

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

/// Record frame tags carried inside the decrypted `BLINKBK2` stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BackupRecordTag {
    Identity = 0x01,
    CoreTables = 0x02,
    MessageBatch = 0x03,
    BlobMetaBatch = 0x04,
    BlobFileSlice = 0x05,
    EndOfStream = 0xFF,
}

impl BackupRecordTag {
    pub fn from_u8(val: u8) -> BlinkResult<Self> {
        match val {
            0x01 => Ok(Self::Identity),
            0x02 => Ok(Self::CoreTables),
            0x03 => Ok(Self::MessageBatch),
            0x04 => Ok(Self::BlobMetaBatch),
            0x05 => Ok(Self::BlobFileSlice),
            0xFF => Ok(Self::EndOfStream),
            other => Err(BlinkError::Crypto(format!(
                "unknown backup record tag: 0x{other:02x}"
            ))),
        }
    }
}

/// Encrypted manifest stored in the `BLINKBK2` footer for O(1) archive inspection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppBackupManifest {
    pub version: u32,
    pub exported_at_ms: u64,
    pub source_device_id: Option<DeviceId>,
    pub source_nickname: Option<String>,
    pub source_os: Option<PlatformOs>,
    pub includes_identity: bool,
    pub includes_blobs: bool,
    pub device_count: u32,
    pub conversation_count: u32,
    pub message_count: u32,
    pub totp_count: u32,
    pub clipboard_count: u32,
    pub blob_count: u32,
    pub blob_total_bytes: u64,
    pub chunk_size: u32,
    pub total_chunks: u32,
    pub payload_blake3: [u8; 32],
}

impl AppBackupManifest {
    pub fn to_summary(&self, archive_size_bytes: u64) -> AppBackupSummary {
        AppBackupSummary {
            format_version: self.version,
            exported_at_ms: self.exported_at_ms,
            source_device_id: self.source_device_id,
            source_nickname: self.source_nickname.clone(),
            source_os: self.source_os,
            includes_identity: self.includes_identity,
            includes_blobs: self.includes_blobs,
            device_count: self.device_count,
            conversation_count: self.conversation_count,
            message_count: self.message_count,
            totp_count: self.totp_count,
            clipboard_count: self.clipboard_count,
            blob_count: self.blob_count,
            blob_total_bytes: self.blob_total_bytes,
            archive_size_bytes,
        }
    }
}

pub(crate) fn encode_header(
    kdf_iters: u32,
    salt: &[u8; 16],
    manifest_offset: u64,
    manifest_ct_len: u32,
) -> [u8; BACKUP_V2_HEADER_LEN] {
    let mut hdr = [0u8; BACKUP_V2_HEADER_LEN];
    hdr[0..8].copy_from_slice(BACKUP_V2_MAGIC);
    hdr[8..12].copy_from_slice(&BACKUP_V2_FORMAT_VERSION.to_be_bytes());
    hdr[12..16].copy_from_slice(&0u32.to_be_bytes());
    hdr[16..20].copy_from_slice(&kdf_iters.to_be_bytes());
    hdr[20..36].copy_from_slice(salt);
    hdr[36..44].copy_from_slice(&manifest_offset.to_be_bytes());
    hdr[44..48].copy_from_slice(&manifest_ct_len.to_be_bytes());
    hdr
}

pub(crate) struct ParsedHeader {
    pub raw: [u8; BACKUP_V2_HEADER_LEN],
    pub kdf_iters: u32,
    pub salt: [u8; 16],
    pub manifest_offset: u64,
    pub manifest_ct_len: u32,
}

pub(crate) fn parse_header(raw: [u8; BACKUP_V2_HEADER_LEN]) -> BlinkResult<ParsedHeader> {
    if &raw[0..8] != BACKUP_V2_MAGIC {
        return Err(BlinkError::InvalidArgument(
            "invalid backup file: unrecognized magic header".into(),
        ));
    }
    let version = u32::from_be_bytes(raw[8..12].try_into().unwrap());
    if version != BACKUP_V2_FORMAT_VERSION {
        return Err(BlinkError::InvalidArgument(format!(
            "unsupported backup v2 format version: {version}"
        )));
    }
    let flags = u32::from_be_bytes(raw[12..16].try_into().unwrap());
    if flags != 0 {
        return Err(BlinkError::InvalidArgument(format!(
            "unsupported backup v2 flags: 0x{flags:08x}"
        )));
    }
    let kdf_iters = u32::from_be_bytes(raw[16..20].try_into().unwrap());
    if !(MIN_PBKDF2_ITERATIONS..=MAX_PBKDF2_ITERATIONS).contains(&kdf_iters) {
        return Err(BlinkError::InvalidArgument(format!(
            "unsupported backup KDF iterations: {kdf_iters}"
        )));
    }
    let salt: [u8; 16] = raw[20..36].try_into().unwrap();
    let manifest_offset = u64::from_be_bytes(raw[36..44].try_into().unwrap());
    let manifest_ct_len = u32::from_be_bytes(raw[44..48].try_into().unwrap());
    if manifest_offset < BACKUP_V2_HEADER_LEN as u64 {
        return Err(BlinkError::Crypto("invalid backup manifest offset".into()));
    }
    if (manifest_ct_len as usize) < BACKUP_V2_TAG_LEN
        || (manifest_ct_len as usize) > MAX_MANIFEST_CT_LEN
    {
        return Err(BlinkError::Crypto(format!(
            "invalid backup manifest length: {manifest_ct_len}"
        )));
    }
    Ok(ParsedHeader {
        raw,
        kdf_iters,
        salt,
        manifest_offset,
        manifest_ct_len,
    })
}

pub(crate) fn chunk_aad(
    salt: &[u8; 16],
    chunk_index: u32,
    plain_len: u32,
    is_final: u8,
) -> [u8; 33] {
    let mut aad = [0u8; 33];
    aad[0..8].copy_from_slice(BACKUP_V2_MAGIC);
    aad[8..24].copy_from_slice(salt);
    aad[24..28].copy_from_slice(&chunk_index.to_be_bytes());
    aad[28..32].copy_from_slice(&plain_len.to_be_bytes());
    aad[32] = is_final;
    aad
}

pub(crate) fn map_io(err: std::io::Error) -> BlinkError {
    BlinkError::Storage(format!("backup I/O error: {err}"))
}
