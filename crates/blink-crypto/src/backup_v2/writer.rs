use super::{
    chunk_aad, encode_header, map_io, AppBackupManifest, BackupRecordTag, BACKUP_V2_FORMAT_VERSION,
    BACKUP_V2_HEADER_LEN, BACKUP_V2_TAG_LEN, MAX_MANIFEST_CT_LEN, MAX_RECORD_FRAME_LEN,
    STREAM_KEY_CONTEXT,
};
use crate::backup::{
    derive_backup_key, DEFAULT_PBKDF2_ITERATIONS, MAX_PBKDF2_ITERATIONS, MIN_BACKUP_PASSPHRASE_LEN,
    MIN_PBKDF2_ITERATIONS,
};
use crate::{aead_encrypt, DEFAULT_CHUNK_SIZE};
use blink_core::{AppBackupSummary, BlinkError, BlinkResult};
use rand::rngs::OsRng;
use rand::RngCore;
use std::io::{Seek, SeekFrom, Write};

/// Single-pass streaming writer for `BLINKBK2` archives (`O(chunk_size)` memory).
pub struct BackupV2Writer<W: Write + Seek> {
    writer: W,
    master_key: [u8; 32],
    stream_key: [u8; 32],
    salt: [u8; 16],
    kdf_iters: u32,
    chunk_size: usize,
    next_chunk_index: u32,
    buf: Vec<u8>,
    hasher: blake3::Hasher,
}

impl<W: Write + Seek> BackupV2Writer<W> {
    pub fn new(writer: W, passphrase: &str) -> BlinkResult<Self> {
        Self::with_options(writer, passphrase, DEFAULT_PBKDF2_ITERATIONS, DEFAULT_CHUNK_SIZE)
    }

    pub fn with_options(
        mut writer: W,
        passphrase: &str,
        kdf_iters: u32,
        chunk_size: usize,
    ) -> BlinkResult<Self> {
        if passphrase.trim().chars().count() < MIN_BACKUP_PASSPHRASE_LEN {
            return Err(BlinkError::InvalidArgument(format!(
                "backup passphrase must be at least {MIN_BACKUP_PASSPHRASE_LEN} characters"
            )));
        }
        if !(MIN_PBKDF2_ITERATIONS..=MAX_PBKDF2_ITERATIONS).contains(&kdf_iters) {
            return Err(BlinkError::InvalidArgument(format!(
                "unsupported KDF iteration count: {kdf_iters}"
            )));
        }
        if chunk_size == 0 || chunk_size > DEFAULT_CHUNK_SIZE {
            return Err(BlinkError::InvalidArgument(format!(
                "invalid backup chunk size: {chunk_size}"
            )));
        }
        let mut salt = [0u8; 16];
        OsRng.fill_bytes(&mut salt);
        let master_key = derive_backup_key(passphrase, &salt, kdf_iters)?;
        let stream_key = blake3::derive_key(STREAM_KEY_CONTEXT, &master_key);

        writer.seek(SeekFrom::Start(0)).map_err(map_io)?;
        writer
            .write_all(&[0u8; BACKUP_V2_HEADER_LEN])
            .map_err(map_io)?;

        Ok(Self {
            writer,
            master_key,
            stream_key,
            salt,
            kdf_iters,
            chunk_size,
            next_chunk_index: 0,
            buf: Vec::with_capacity(chunk_size),
            hasher: blake3::Hasher::new(),
        })
    }

    /// Append a typed record frame into the encrypted stream.
    pub fn write_record(&mut self, tag: BackupRecordTag, payload: &[u8]) -> BlinkResult<()> {
        if tag == BackupRecordTag::EndOfStream {
            return Err(BlinkError::InvalidArgument(
                "EndOfStream is written automatically by finish()".into(),
            ));
        }
        if payload.len() > MAX_RECORD_FRAME_LEN {
            return Err(BlinkError::InvalidArgument(format!(
                "backup record exceeds max frame size ({} > {})",
                payload.len(),
                MAX_RECORD_FRAME_LEN
            )));
        }
        let mut frame_hdr = [0u8; 5];
        frame_hdr[0] = tag as u8;
        frame_hdr[1..5].copy_from_slice(&(payload.len() as u32).to_be_bytes());
        self.write_plain_bytes(&frame_hdr)?;
        self.write_plain_bytes(payload)
    }

    fn write_plain_bytes(&mut self, mut data: &[u8]) -> BlinkResult<()> {
        self.hasher.update(data);
        while !data.is_empty() {
            let space = self.chunk_size - self.buf.len();
            let take = space.min(data.len());
            self.buf.extend_from_slice(&data[..take]);
            data = &data[take..];
            if self.buf.len() == self.chunk_size {
                self.flush_chunk(false)?;
            }
        }
        Ok(())
    }

    fn flush_chunk(&mut self, is_final: bool) -> BlinkResult<()> {
        let plain_len = self.buf.len() as u32;
        let final_flag = u8::from(is_final);
        let aad = chunk_aad(&self.salt, self.next_chunk_index, plain_len, final_flag);
        let (nonce, ct) = aead_encrypt(&self.stream_key, &aad, &self.buf)?;

        self.writer
            .write_all(&self.next_chunk_index.to_be_bytes())
            .map_err(map_io)?;
        self.writer
            .write_all(&plain_len.to_be_bytes())
            .map_err(map_io)?;
        self.writer.write_all(&[final_flag]).map_err(map_io)?;
        self.writer.write_all(&nonce).map_err(map_io)?;
        self.writer.write_all(&ct).map_err(map_io)?;

        self.buf.clear();
        self.next_chunk_index = self
            .next_chunk_index
            .checked_add(1)
            .ok_or_else(|| BlinkError::Crypto("backup chunk index overflow".into()))?;
        Ok(())
    }

    /// Finalize the stream, write the encrypted manifest footer, and backfill the 48-byte header.
    pub fn finish(
        mut self,
        mut manifest: AppBackupManifest,
    ) -> BlinkResult<(W, AppBackupSummary)> {
        let eos = [BackupRecordTag::EndOfStream as u8, 0, 0, 0, 0];
        self.write_plain_bytes(&eos)?;
        self.flush_chunk(true)?;

        let manifest_offset = self.writer.stream_position().map_err(map_io)?;
        manifest.version = BACKUP_V2_FORMAT_VERSION;
        manifest.chunk_size = self.chunk_size as u32;
        manifest.total_chunks = self.next_chunk_index;
        manifest.payload_blake3 = *self.hasher.finalize().as_bytes();

        let manifest_plain = serde_json::to_vec(&manifest)
            .map_err(|e| BlinkError::Crypto(format!("serialize backup manifest failed: {e}")))?;
        let manifest_ct_len = manifest_plain.len() + BACKUP_V2_TAG_LEN;
        if manifest_ct_len > MAX_MANIFEST_CT_LEN {
            return Err(BlinkError::Crypto(format!(
                "backup manifest exceeds max size: {manifest_ct_len}"
            )));
        }

        let header = encode_header(
            self.kdf_iters,
            &self.salt,
            manifest_offset,
            manifest_ct_len as u32,
        );
        let (manifest_nonce, manifest_ct) =
            aead_encrypt(&self.master_key, &header, &manifest_plain)?;

        self.writer.write_all(&manifest_nonce).map_err(map_io)?;
        self.writer.write_all(&manifest_ct).map_err(map_io)?;
        let archive_size_bytes = self.writer.stream_position().map_err(map_io)?;

        self.writer.seek(SeekFrom::Start(0)).map_err(map_io)?;
        self.writer.write_all(&header).map_err(map_io)?;
        self.writer.flush().map_err(map_io)?;

        let summary = manifest.to_summary(archive_size_bytes);
        Ok((self.writer, summary))
    }
}
