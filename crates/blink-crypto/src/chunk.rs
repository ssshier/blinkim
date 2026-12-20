//! Streaming BLAKE3 + XChaCha20-Poly1305 file chunk cipher.

use blink_core::{BlinkError, BlinkResult};
use chacha20poly1305::aead::{AeadInPlace, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::rngs::OsRng;
use rand::RngCore;
use std::io::Read;

/// Streaming BLAKE3 + XChaCha20-Poly1305 file chunk cipher with cached key schedule.
pub struct FileChunkCipher {
    cipher: XChaCha20Poly1305,
    file_hash: [u8; 32],
}

impl FileChunkCipher {
    pub fn generate_file_key() -> [u8; 32] {
        let mut key = [0u8; 32];
        OsRng.fill_bytes(&mut key);
        key
    }

    pub fn new(file_key: [u8; 32], file_hash: [u8; 32]) -> Self {
        Self {
            cipher: XChaCha20Poly1305::new((&file_key).into()),
            file_hash,
        }
    }

    fn chunk_aad(&self, chunk_index: u32) -> [u8; 36] {
        let mut aad = [0u8; 36];
        aad[..32].copy_from_slice(&self.file_hash);
        aad[32..36].copy_from_slice(&chunk_index.to_be_bytes());
        aad
    }

    /// Encrypt `buf` in place (appending the 16-byte Poly1305 tag) and return the 24-byte nonce.
    pub fn encrypt_chunk_in_place(&self, chunk_index: u32, buf: &mut Vec<u8>) -> BlinkResult<[u8; 24]> {
        let aad = self.chunk_aad(chunk_index);
        let mut nonce_bytes = [0u8; 24];
        OsRng.fill_bytes(&mut nonce_bytes);
        self.cipher
            .encrypt_in_place(XNonce::from_slice(&nonce_bytes), &aad, buf)
            .map_err(|e| BlinkError::Crypto(format!("chunk encrypt failed: {e}")))?;
        Ok(nonce_bytes)
    }

    /// Decrypt `buf` in place (stripping and verifying the trailing 16-byte Poly1305 tag).
    pub fn decrypt_chunk_in_place(
        &self,
        chunk_index: u32,
        nonce: &[u8; 24],
        buf: &mut Vec<u8>,
    ) -> BlinkResult<()> {
        let aad = self.chunk_aad(chunk_index);
        self.cipher
            .decrypt_in_place(XNonce::from_slice(nonce), &aad, buf)
            .map_err(|e| BlinkError::Crypto(format!("chunk decrypt failed: {e}")))
    }

    pub fn encrypt_chunk(&self, chunk_index: u32, plaintext: &[u8]) -> BlinkResult<([u8; 24], Vec<u8>)> {
        let mut buf = Vec::with_capacity(plaintext.len() + 16);
        buf.extend_from_slice(plaintext);
        let nonce = self.encrypt_chunk_in_place(chunk_index, &mut buf)?;
        Ok((nonce, buf))
    }

    pub fn decrypt_chunk(
        &self,
        chunk_index: u32,
        nonce: &[u8; 24],
        ciphertext: &[u8],
    ) -> BlinkResult<Vec<u8>> {
        let mut buf = ciphertext.to_vec();
        self.decrypt_chunk_in_place(chunk_index, nonce, &mut buf)?;
        Ok(buf)
    }
}

/// Compute streaming BLAKE3 hash and total chunk count of any reader.
pub fn hash_stream<R: Read>(mut reader: R, chunk_size: usize) -> BlinkResult<([u8; 32], u64, u32)> {
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; chunk_size.max(64 * 1024)];
    let mut total_bytes: u64 = 0;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| BlinkError::Internal(format!("stream read failed: {e}")))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total_bytes += n as u64;
    }
    let chunks = total_bytes.div_ceil(chunk_size as u64).max(1) as u32;
    Ok((*hasher.finalize().as_bytes(), total_bytes, chunks))
}
