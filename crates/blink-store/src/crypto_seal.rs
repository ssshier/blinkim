use blink_core::{BlinkError, BlinkResult};
use chacha20poly1305::aead::{Aead, AeadInPlace};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use rand::RngCore;
use rusqlite::types::Value;

pub(crate) const LEGACY_ENC_PREFIX: &str = "enc:v1:";
const SEAL_TAG_PLAIN: u8 = 0x00;
pub(crate) const SEAL_TAG_CHACHA20: u8 = 0x01;
const SEAL_NONCE_LEN: usize = 12;
const SEAL_TAG_LEN: usize = 16;

pub(crate) fn is_sealed_blob(stored: &[u8]) -> bool {
        stored.first() == Some(&SEAL_TAG_CHACHA20) && stored.len() >= 1 + SEAL_NONCE_LEN + SEAL_TAG_LEN
    }

pub(crate) fn seal_bytes_with_cipher(
        cipher: Option<&ChaCha20Poly1305>,
        plain: &[u8],
    ) -> BlinkResult<Vec<u8>> {
        let Some(cipher) = cipher else {
            let mut out = Vec::with_capacity(1 + plain.len());
            out.push(SEAL_TAG_PLAIN);
            out.extend_from_slice(plain);
            return Ok(out);
        };
        let mut nonce_bytes = [0u8; SEAL_NONCE_LEN];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let mut out = Vec::with_capacity(1 + SEAL_NONCE_LEN + plain.len() + SEAL_TAG_LEN);
        out.push(SEAL_TAG_CHACHA20);
        out.extend_from_slice(&nonce_bytes);
        let start = out.len();
        out.extend_from_slice(plain);
        let tag = cipher
            .encrypt_in_place_detached(Nonce::from_slice(&nonce_bytes), b"", &mut out[start..])
            .map_err(|e| BlinkError::Crypto(format!("storage encrypt failed: {e}")))?;
        out.extend_from_slice(&tag);
        Ok(out)
    }


pub(crate) fn open_bytes_with_cipher(cipher: Option<&ChaCha20Poly1305>, stored: &[u8]) -> Option<Vec<u8>> {
        let (&tag, rest) = stored.split_first()?;
        match tag {
            SEAL_TAG_PLAIN => Some(rest.to_vec()),
            SEAL_TAG_CHACHA20 => {
                let cipher = cipher?;
                if rest.len() < SEAL_NONCE_LEN + SEAL_TAG_LEN {
                    return None;
                }
                cipher
                    .decrypt(Nonce::from_slice(&rest[..SEAL_NONCE_LEN]), &rest[SEAL_NONCE_LEN..])
                    .ok()
            }
            _ => None,
        }
    }

pub(crate) fn open_text_opt_with_cipher(cipher: Option<&ChaCha20Poly1305>, stored: &[u8]) -> Option<String> {
        open_bytes_with_cipher(cipher, stored).and_then(|v| String::from_utf8(v).ok())
    }

pub(crate) fn convert_legacy_v1_value(val: Value) -> Vec<u8> {
        match val {
            Value::Blob(b) => {
                if matches!(b.first(), Some(&SEAL_TAG_PLAIN | &SEAL_TAG_CHACHA20)) {
                    b
                } else {
                    let mut out = Vec::with_capacity(1 + b.len());
                    out.push(SEAL_TAG_PLAIN);
                    out.extend_from_slice(&b);
                    out
                }
            }
            Value::Text(s) => {
                if let Some(rest) = s.strip_prefix(LEGACY_ENC_PREFIX) {
                    if let Some((nonce_hex, ct_hex)) = rest.split_once(':') {
                        if let (Ok(nb), Ok(ct)) = (hex::decode(nonce_hex), hex::decode(ct_hex)) {
                            if nb.len() == SEAL_NONCE_LEN {
                                let mut out = Vec::with_capacity(1 + nb.len() + ct.len());
                                out.push(SEAL_TAG_CHACHA20);
                                out.extend_from_slice(&nb);
                                out.extend_from_slice(&ct);
                                return out;
                            }
                        }
                    }
                }
                let mut out = Vec::with_capacity(1 + s.len());
                out.push(SEAL_TAG_PLAIN);
                out.extend_from_slice(s.as_bytes());
                out
            }
            _ => vec![SEAL_TAG_PLAIN],
        }
    }

