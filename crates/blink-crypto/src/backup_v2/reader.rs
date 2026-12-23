use super::{
    chunk_aad, map_io, parse_header, AppBackupManifest, BackupRecordTag, ParsedHeader,
    BACKUP_V2_FORMAT_VERSION, BACKUP_V2_HEADER_LEN, BACKUP_V2_MAGIC, BACKUP_V2_NONCE_LEN,
    BACKUP_V2_TAG_LEN, MAX_RECORD_FRAME_LEN, MAX_V1_ARCHIVE_LEN, STREAM_KEY_CONTEXT,
};
use crate::backup::{derive_backup_key, open_backup, BACKUP_MAGIC as BACKUP_V1_MAGIC};
use crate::{aead_decrypt, DEFAULT_CHUNK_SIZE};
use blink_core::{AppBackupSummary, BlinkError, BlinkResult};
use std::io::{Read, Seek, SeekFrom};

/// Inspect a `.blinkbackup` v1 (`BLINKBK1`) or v2 (`BLINKBK2`) archive without decoding v2 chunks.
pub fn inspect_backup_reader<R: Read + Seek>(
    reader: &mut R,
    passphrase: &str,
) -> BlinkResult<AppBackupSummary> {
    if passphrase.is_empty() {
        return Err(BlinkError::InvalidArgument(
            "backup passphrase cannot be empty".into(),
        ));
    }
    let archive_size_bytes = reader.seek(SeekFrom::End(0)).map_err(map_io)?;
    reader.seek(SeekFrom::Start(0)).map_err(map_io)?;
    if archive_size_bytes < 8 {
        return Err(BlinkError::InvalidArgument(
            "invalid backup file: truncated header".into(),
        ));
    }
    let mut magic = [0u8; 8];
    reader.read_exact(&mut magic).map_err(map_io)?;

    if &magic == BACKUP_V1_MAGIC {
        if archive_size_bytes > MAX_V1_ARCHIVE_LEN {
            return Err(BlinkError::InvalidArgument(
                "backup v1 archive exceeds maximum size".into(),
            ));
        }
        reader.seek(SeekFrom::Start(0)).map_err(map_io)?;
        let mut raw = Vec::with_capacity(archive_size_bytes as usize);
        reader.read_to_end(&mut raw).map_err(map_io)?;
        let v1 = open_backup(&raw, passphrase)?;
        return Ok(AppBackupSummary {
            format_version: v1.version,
            exported_at_ms: v1.exported_at_ms,
            source_device_id: v1.source_device_id,
            source_nickname: v1.source_nickname,
            source_os: None,
            includes_identity: v1.identity.is_some(),
            includes_blobs: false,
            device_count: 0,
            conversation_count: 0,
            message_count: 0,
            totp_count: v1.totp_entries.len() as u32,
            clipboard_count: 0,
            blob_count: 0,
            blob_total_bytes: 0,
            archive_size_bytes,
        });
    }

    if &magic != BACKUP_V2_MAGIC {
        return Err(BlinkError::InvalidArgument(
            "invalid backup file: unrecognized magic header".into(),
        ));
    }

    reader.seek(SeekFrom::Start(0)).map_err(map_io)?;
    let (_, manifest, _) = read_v2_manifest(reader, passphrase, archive_size_bytes)?;
    Ok(manifest.to_summary(archive_size_bytes))
}

fn read_v2_manifest<R: Read + Seek>(
    reader: &mut R,
    passphrase: &str,
    archive_size_bytes: u64,
) -> BlinkResult<(ParsedHeader, AppBackupManifest, [u8; 32])> {
    if archive_size_bytes < (BACKUP_V2_HEADER_LEN + BACKUP_V2_NONCE_LEN + BACKUP_V2_TAG_LEN) as u64
    {
        return Err(BlinkError::InvalidArgument(
            "invalid backup file: truncated v2 archive".into(),
        ));
    }
    let mut raw_hdr = [0u8; BACKUP_V2_HEADER_LEN];
    reader.read_exact(&mut raw_hdr).map_err(map_io)?;
    let hdr = parse_header(raw_hdr)?;

    let expected_end = hdr
        .manifest_offset
        .checked_add(BACKUP_V2_NONCE_LEN as u64)
        .and_then(|v| v.checked_add(hdr.manifest_ct_len as u64))
        .ok_or_else(|| BlinkError::Crypto("backup manifest offset overflow".into()))?;
    if expected_end != archive_size_bytes {
        return Err(BlinkError::Crypto(
            "invalid backup archive: trailing bytes or truncated footer".into(),
        ));
    }

    reader
        .seek(SeekFrom::Start(hdr.manifest_offset))
        .map_err(map_io)?;
    let mut manifest_nonce = [0u8; BACKUP_V2_NONCE_LEN];
    reader.read_exact(&mut manifest_nonce).map_err(map_io)?;
    let mut manifest_ct = vec![0u8; hdr.manifest_ct_len as usize];
    reader.read_exact(&mut manifest_ct).map_err(map_io)?;

    let master_key = derive_backup_key(passphrase, &hdr.salt, hdr.kdf_iters)?;
    let manifest_plain = aead_decrypt(&master_key, &manifest_nonce, &hdr.raw, &manifest_ct)
        .map_err(|_| {
            BlinkError::Crypto("invalid backup passphrase or corrupted backup archive".into())
        })?;
    let manifest: AppBackupManifest = serde_json::from_slice(&manifest_plain)
        .map_err(|e| BlinkError::Crypto(format!("corrupted backup manifest JSON: {e}")))?;
    if manifest.version != BACKUP_V2_FORMAT_VERSION {
        return Err(BlinkError::InvalidArgument(format!(
            "unsupported backup manifest version: {}",
            manifest.version
        )));
    }
    if manifest.chunk_size == 0 || (manifest.chunk_size as usize) > DEFAULT_CHUNK_SIZE {
        return Err(BlinkError::Crypto(format!(
            "invalid backup manifest chunk_size: {}",
            manifest.chunk_size
        )));
    }
    Ok((hdr, manifest, master_key))
}

/// Streaming reader for `BLINKBK2` archives verifying per-chunk AAD, ordering, and final BLAKE3.
pub struct BackupV2Reader<R: Read + Seek> {
    reader: R,
    stream_key: [u8; 32],
    salt: [u8; 16],
    manifest_offset: u64,
    archive_size_bytes: u64,
    manifest: AppBackupManifest,
    next_chunk_index: u32,
    saw_final: bool,
    finished: bool,
    buf: Vec<u8>,
    buf_pos: usize,
    hasher: blake3::Hasher,
}

impl<R: Read + Seek> BackupV2Reader<R> {
    pub fn open(mut reader: R, passphrase: &str) -> BlinkResult<Self> {
        if passphrase.is_empty() {
            return Err(BlinkError::InvalidArgument(
                "backup passphrase cannot be empty".into(),
            ));
        }
        let archive_size_bytes = reader.seek(SeekFrom::End(0)).map_err(map_io)?;
        reader.seek(SeekFrom::Start(0)).map_err(map_io)?;
        let (hdr, manifest, master_key) =
            read_v2_manifest(&mut reader, passphrase, archive_size_bytes)?;
        let stream_key = blake3::derive_key(STREAM_KEY_CONTEXT, &master_key);

        reader
            .seek(SeekFrom::Start(BACKUP_V2_HEADER_LEN as u64))
            .map_err(map_io)?;

        Ok(Self {
            reader,
            stream_key,
            salt: hdr.salt,
            manifest_offset: hdr.manifest_offset,
            archive_size_bytes,
            manifest,
            next_chunk_index: 0,
            saw_final: false,
            finished: false,
            buf: Vec::new(),
            buf_pos: 0,
            hasher: blake3::Hasher::new(),
        })
    }

    pub fn manifest(&self) -> &AppBackupManifest {
        &self.manifest
    }

    pub fn summary(&self) -> AppBackupSummary {
        self.manifest.to_summary(self.archive_size_bytes)
    }

    /// Read the next typed record frame; returns `Ok(None)` only after full stream verification.
    pub fn read_next_record(&mut self) -> BlinkResult<Option<(BackupRecordTag, Vec<u8>)>> {
        if self.finished {
            return Ok(None);
        }
        let mut frame_hdr = [0u8; 5];
        self.read_plain_exact(&mut frame_hdr)?;
        let tag = BackupRecordTag::from_u8(frame_hdr[0])?;
        let payload_len = u32::from_be_bytes(frame_hdr[1..5].try_into().unwrap()) as usize;
        if payload_len > MAX_RECORD_FRAME_LEN {
            return Err(BlinkError::Crypto(format!(
                "backup record frame exceeds limit: {payload_len}"
            )));
        }

        if tag == BackupRecordTag::EndOfStream {
            if payload_len != 0 {
                return Err(BlinkError::Crypto("non-empty EndOfStream record".into()));
            }
            self.verify_stream_end()?;
            self.finished = true;
            return Ok(None);
        }

        let mut payload = vec![0u8; payload_len];
        self.read_plain_exact(&mut payload)?;
        Ok(Some((tag, payload)))
    }

    fn read_plain_exact(&mut self, mut out: &mut [u8]) -> BlinkResult<()> {
        while !out.is_empty() {
            if self.buf_pos >= self.buf.len() {
                self.read_next_chunk()?;
            }
            let avail = self.buf.len() - self.buf_pos;
            let take = avail.min(out.len());
            out[..take].copy_from_slice(&self.buf[self.buf_pos..self.buf_pos + take]);
            self.buf_pos += take;
            out = &mut out[take..];
        }
        Ok(())
    }

    fn read_next_chunk(&mut self) -> BlinkResult<()> {
        if self.saw_final || self.next_chunk_index >= self.manifest.total_chunks {
            return Err(BlinkError::Crypto("unexpected end of backup stream".into()));
        }
        let pos = self.reader.stream_position().map_err(map_io)?;
        if pos >= self.manifest_offset {
            return Err(BlinkError::Crypto(
                "backup chunk stream reached manifest early".into(),
            ));
        }

        let mut meta = [0u8; 9];
        self.reader
            .read_exact(&mut meta)
            .map_err(|_| BlinkError::Crypto("truncated backup chunk header".into()))?;
        let chunk_index = u32::from_be_bytes(meta[0..4].try_into().unwrap());
        let plain_len = u32::from_be_bytes(meta[4..8].try_into().unwrap());
        let is_final = meta[8];

        if chunk_index != self.next_chunk_index {
            return Err(BlinkError::Crypto(format!(
                "backup chunk index mismatch: expected {}, got {}",
                self.next_chunk_index, chunk_index
            )));
        }
        if plain_len > self.manifest.chunk_size || (is_final != 0 && is_final != 1) {
            return Err(BlinkError::Crypto("invalid backup chunk metadata".into()));
        }
        let expected_final = u8::from(chunk_index + 1 == self.manifest.total_chunks);
        if is_final != expected_final {
            return Err(BlinkError::Crypto(
                "backup chunk final flag mismatch (possible truncation)".into(),
            ));
        }

        let mut nonce = [0u8; BACKUP_V2_NONCE_LEN];
        self.reader
            .read_exact(&mut nonce)
            .map_err(|_| BlinkError::Crypto("truncated backup chunk nonce".into()))?;
        let ct_len = (plain_len as usize) + BACKUP_V2_TAG_LEN;
        let mut ct = vec![0u8; ct_len];
        self.reader
            .read_exact(&mut ct)
            .map_err(|_| BlinkError::Crypto("truncated backup chunk ciphertext".into()))?;

        let aad = chunk_aad(&self.salt, chunk_index, plain_len, is_final);
        let plain = aead_decrypt(&self.stream_key, &nonce, &aad, &ct)
            .map_err(|_| BlinkError::Crypto("backup chunk authentication failed".into()))?;
        if plain.len() != plain_len as usize {
            return Err(BlinkError::Crypto("backup chunk length mismatch".into()));
        }

        self.hasher.update(&plain);
        self.buf = plain;
        self.buf_pos = 0;
        self.next_chunk_index += 1;
        if is_final == 1 {
            self.saw_final = true;
        }
        Ok(())
    }

    fn verify_stream_end(&mut self) -> BlinkResult<()> {
        if self.buf_pos != self.buf.len() {
            return Err(BlinkError::Crypto(
                "unexpected trailing bytes after EndOfStream".into(),
            ));
        }
        if !self.saw_final && self.next_chunk_index + 1 == self.manifest.total_chunks {
            self.read_next_chunk()?;
            if !self.buf.is_empty() {
                return Err(BlinkError::Crypto(
                    "unexpected trailing payload after EndOfStream".into(),
                ));
            }
        }
        if !self.saw_final || self.next_chunk_index != self.manifest.total_chunks {
            return Err(BlinkError::Crypto(
                "backup stream ended before expected total_chunks".into(),
            ));
        }
        let pos = self.reader.stream_position().map_err(map_io)?;
        if pos != self.manifest_offset {
            return Err(BlinkError::Crypto(
                "backup stream did not align with manifest_offset".into(),
            ));
        }
        let actual_hash = *self.hasher.finalize().as_bytes();
        if actual_hash != self.manifest.payload_blake3 {
            return Err(BlinkError::Crypto(
                "backup payload BLAKE3 checksum mismatch".into(),
            ));
        }
        Ok(())
    }
}
