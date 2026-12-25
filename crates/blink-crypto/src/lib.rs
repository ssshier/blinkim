//! `blink-crypto`: Device identity (Ed25519 + X25519), SPAKE2 6-digit pairing,
//! 1v1 symmetric-key ratchet over XChaCha20-Poly1305, Group Epoch key rotation,
//! and BLAKE3-bound streaming file chunk encryption.

use blink_core::{BlinkError, BlinkResult, DeviceId};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use spake2::{Ed25519Group, Identity, Password, Spake2};
use x25519_dalek::{PublicKey as X25519PublicKey, StaticSecret};

pub mod backup_v2;
pub mod chunk;
pub mod group;
pub mod totp;
pub mod update_sig;

pub use blink_core::DEFAULT_CHUNK_SIZE;
pub use chunk::{hash_stream, FileChunkCipher};
pub use group::{GroupEpochKey, GroupKeyManager, GroupKeyProvider};

/// Serializable key bundle stored inside the OS credential manager / Keystore.
#[derive(Clone, Serialize, Deserialize)]
pub struct StoredIdentitySecret {
    pub ed25519_secret: [u8; 32],
    pub x25519_secret: [u8; 32],
}

/// Long-term local device identity (Device-as-Identity).
pub struct DeviceIdentity {
    signing_key: SigningKey,
    x25519_secret: StaticSecret,
    device_id: DeviceId,
}

impl DeviceIdentity {
    pub fn generate() -> Self {
        let signing_key = SigningKey::generate(&mut OsRng);
        let x25519_secret = StaticSecret::random_from_rng(OsRng);
        let ed_pub = signing_key.verifying_key().to_bytes();
        let device_id = DeviceId::from_ed25519_pub(&ed_pub);
        Self {
            signing_key,
            x25519_secret,
            device_id,
        }
    }

    pub fn from_stored(secret: &StoredIdentitySecret) -> Self {
        let signing_key = SigningKey::from_bytes(&secret.ed25519_secret);
        let x25519_secret = StaticSecret::from(secret.x25519_secret);
        let ed_pub = signing_key.verifying_key().to_bytes();
        let device_id = DeviceId::from_ed25519_pub(&ed_pub);
        Self {
            signing_key,
            x25519_secret,
            device_id,
        }
    }

    pub fn export_secret(&self) -> StoredIdentitySecret {
        StoredIdentitySecret {
            ed25519_secret: self.signing_key.to_bytes(),
            x25519_secret: self.x25519_secret.to_bytes(),
        }
    }

    pub fn device_id(&self) -> DeviceId {
        self.device_id
    }

    pub fn ed25519_public(&self) -> [u8; 32] {
        self.signing_key.verifying_key().to_bytes()
    }

    pub fn x25519_public(&self) -> [u8; 32] {
        X25519PublicKey::from(&self.x25519_secret).to_bytes()
    }

    pub fn sign(&self, payload: &[u8]) -> [u8; 64] {
        self.signing_key.sign(payload).to_bytes()
    }

    pub fn verify(ed25519_pub: &[u8; 32], payload: &[u8], sig_bytes: &[u8]) -> BlinkResult<()> {
        let vk = VerifyingKey::from_bytes(ed25519_pub)
            .map_err(|e| BlinkError::Crypto(format!("invalid ed25519 pubkey: {e}")))?;
        let sig_arr: [u8; 64] = sig_bytes
            .try_into()
            .map_err(|_| BlinkError::Crypto("invalid signature length".into()))?;
        let sig = Signature::from_bytes(&sig_arr);
        vk.verify(payload, &sig)
            .map_err(|e| BlinkError::Crypto(format!("signature verification failed: {e}")))
    }

    /// Derive a 256-bit shared secret with a peer via X25519 + BLAKE3 KDF.
    pub fn shared_secret(&self, peer_x25519_pub: &[u8; 32]) -> [u8; 32] {
        let peer_pub = X25519PublicKey::from(*peer_x25519_pub);
        let shared = self.x25519_secret.diffie_hellman(&peer_pub);
        blake3::derive_key("blinkim.x25519.shared.v1", shared.as_bytes())
    }
}

/// Generate a 6-digit one-time SPAKE2 pairing PIN.
pub fn generate_pairing_pin() -> String {
    let mut buf = [0u8; 4];
    OsRng.fill_bytes(&mut buf);
    let val = u32::from_be_bytes(buf) % 1_000_000;
    format!("{val:06}")
}

/// SPAKE2 PAKE session for TOFU -> Verified device trust elevation.
pub struct Spake2PairingSession {
    state: Spake2<Ed25519Group>,
    outbound_msg: Vec<u8>,
}

impl Spake2PairingSession {
    pub fn start_initiator(pin: &str, local_id: DeviceId, remote_id: DeviceId) -> Self {
        let (state, outbound_msg) = Spake2::<Ed25519Group>::start_a(
            &Password::new(pin.as_bytes()),
            &Identity::new(local_id.as_bytes()),
            &Identity::new(remote_id.as_bytes()),
        );
        Self { state, outbound_msg }
    }

    pub fn start_responder(pin: &str, initiator_id: DeviceId, local_id: DeviceId) -> Self {
        let (state, outbound_msg) = Spake2::<Ed25519Group>::start_b(
            &Password::new(pin.as_bytes()),
            &Identity::new(initiator_id.as_bytes()),
            &Identity::new(local_id.as_bytes()),
        );
        Self { state, outbound_msg }
    }

    pub fn outbound_message(&self) -> &[u8] {
        &self.outbound_msg
    }

    /// Finish SPAKE2 handshake and return a 32-byte mutual authentication key.
    pub fn finish(self, peer_outbound_msg: &[u8]) -> BlinkResult<[u8; 32]> {
        let raw = self
            .state
            .finish(peer_outbound_msg)
            .map_err(|e| BlinkError::Pairing(format!("SPAKE2 finish failed: {e:?}")))?;
        Ok(blake3::derive_key("blinkim.spake2.confirm.v1", &raw))
    }
}

/// Per-message symmetric-key ratchet (forward secrecy for 1v1 Chat).
pub struct SymmetricRatchet {
    chain_key: [u8; 32],
    step: u64,
}

impl SymmetricRatchet {
    pub fn from_root(root_key: [u8; 32]) -> Self {
        Self {
            chain_key: blake3::derive_key("blinkim.ratchet.init.v1", &root_key),
            step: 0,
        }
    }

    /// Advance the ratchet chain and derive an ephemeral message key.
    pub fn next_message_key(&mut self) -> (u64, [u8; 32]) {
        let msg_key = blake3::derive_key("blinkim.ratchet.msg.v1", &self.chain_key);
        self.chain_key = blake3::derive_key("blinkim.ratchet.chain.v1", &self.chain_key);
        let current_step = self.step;
        self.step += 1;
        (current_step, msg_key)
    }

    pub fn step(&self) -> u64 {
        self.step
    }
}

/// Encrypt bytes with XChaCha20-Poly1305 and random 24-byte nonce.
pub fn aead_encrypt(key: &[u8; 32], aad: &[u8], plaintext: &[u8]) -> BlinkResult<([u8; 24], Vec<u8>)> {
    let cipher = XChaCha20Poly1305::new(key.into());
    let mut nonce_bytes = [0u8; 24];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = XNonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, Payload { msg: plaintext, aad })
        .map_err(|e| BlinkError::Crypto(format!("aead encrypt failed: {e}")))?;
    Ok((nonce_bytes, ciphertext))
}

/// Decrypt bytes with XChaCha20-Poly1305 and AAD verification.
pub fn aead_decrypt(
    key: &[u8; 32],
    nonce_bytes: &[u8; 24],
    aad: &[u8],
    ciphertext: &[u8],
) -> BlinkResult<Vec<u8>> {
    let cipher = XChaCha20Poly1305::new(key.into());
    let nonce = XNonce::from_slice(nonce_bytes);
    cipher
        .decrypt(nonce, Payload { msg: ciphertext, aad })
        .map_err(|e| BlinkError::Crypto(format!("aead decrypt failed: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use blink_core::ConversationId;

    #[test]
    fn identity_sign_verify_and_dh() {
        let alice = DeviceIdentity::generate();
        let bob = DeviceIdentity::generate();
        let msg = b"hello blinkim";
        let sig = alice.sign(msg);
        DeviceIdentity::verify(&alice.ed25519_public(), msg, &sig).unwrap();
        assert!(DeviceIdentity::verify(&bob.ed25519_public(), msg, &sig).is_err());
        assert_eq!(
            alice.shared_secret(&bob.x25519_public()),
            bob.shared_secret(&alice.x25519_public())
        );
    }

    #[test]
    fn spake2_pairing_matches_on_same_pin() {
        let alice = DeviceIdentity::generate();
        let bob = DeviceIdentity::generate();
        let pin = generate_pairing_pin();
        assert_eq!(pin.len(), 6);

        let init = Spake2PairingSession::start_initiator(&pin, alice.device_id(), bob.device_id());
        let resp = Spake2PairingSession::start_responder(&pin, alice.device_id(), bob.device_id());
        let m_a = init.outbound_message().to_vec();
        let m_b = resp.outbound_message().to_vec();

        let k_a = init.finish(&m_b).unwrap();
        let k_b = resp.finish(&m_a).unwrap();
        assert_eq!(k_a, k_b);
    }

    #[test]
    fn symmetric_ratchet_and_file_chunks() {
        let root = [42u8; 32];
        let mut r1 = SymmetricRatchet::from_root(root);
        let mut r2 = SymmetricRatchet::from_root(root);
        let (s1, k1) = r1.next_message_key();
        let (s2, k2) = r2.next_message_key();
        assert_eq!((s1, k1), (s2, k2));

        let (nonce, ct) = aead_encrypt(&k1, b"conv1", b"secret payload").unwrap();
        let pt = aead_decrypt(&k2, &nonce, b"conv1", &ct).unwrap();
        assert_eq!(pt, b"secret payload");
        assert!(aead_decrypt(&k2, &nonce, b"wrong-aad", &ct).is_err());

        let file_key = FileChunkCipher::generate_file_key();
        let hash = *blake3::hash(b"chunk-0-data").as_bytes();
        let fc = FileChunkCipher::new(file_key, hash);
        let (cn, cct) = fc.encrypt_chunk(0, b"chunk-0-data").unwrap();
        assert_eq!(fc.decrypt_chunk(0, &cn, &cct).unwrap(), b"chunk-0-data");
        assert!(fc.decrypt_chunk(1, &cn, &cct).is_err());

        // In-place roundtrip & tamper rejection
        let mut buf = b"in-place-chunk-payload".to_vec();
        let nonce_ip = fc.encrypt_chunk_in_place(7, &mut buf).unwrap();
        assert_eq!(buf.len(), b"in-place-chunk-payload".len() + 16);
        let mut tampered = buf.clone();
        tampered[0] ^= 0xFF;
        assert!(fc.decrypt_chunk_in_place(7, &nonce_ip, &mut tampered).is_err());
        assert!(fc.decrypt_chunk_in_place(8, &nonce_ip, &mut buf.clone()).is_err());
        fc.decrypt_chunk_in_place(7, &nonce_ip, &mut buf).unwrap();
        assert_eq!(buf, b"in-place-chunk-payload");
    }

    #[test]
    fn group_epoch_rotation_and_wrap() {
        let owner = DeviceIdentity::generate();
        let member = DeviceIdentity::generate();
        let mgr = GroupKeyManager::new();
        let conv = ConversationId::new_group();
        let ep1 = mgr.rotate_epoch(conv);
        assert_eq!(ep1.epoch, 1);

        let (nonce, wrapped) = GroupKeyManager::wrap_for_member(&owner, &member.x25519_public(), &ep1).unwrap();
        let unwrapped = GroupKeyManager::unwrap_from_sender(
            &member,
            &owner.x25519_public(),
            conv,
            ep1.epoch,
            &nonce,
            &wrapped,
        )
        .unwrap();
        assert_eq!(unwrapped.key, ep1.key);

        let ep2 = mgr.rotate_epoch(conv);
        assert_eq!(ep2.epoch, 2);
        assert_ne!(ep1.key, ep2.key);
    }
}
