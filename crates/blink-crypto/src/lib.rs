//! `blink-crypto`: Device identity (Ed25519 + X25519), SPAKE2 6-digit pairing,
//! 1v1 symmetric-key ratchet over XChaCha20-Poly1305, Group Epoch key rotation,
//! and BLAKE3-bound streaming file chunk encryption.

use blink_core::{
    BlinkError, BlinkResult, ConversationId, DeviceId, MAX_RETAINED_GROUP_EPOCHS,
};
use chacha20poly1305::aead::{Aead, AeadInPlace, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use parking_lot::RwLock;
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use spake2::{Ed25519Group, Identity, Password, Spake2};
use std::collections::HashMap;
use std::io::Read;
use x25519_dalek::{PublicKey as X25519PublicKey, StaticSecret};

pub mod backup;
pub mod totp;

pub use blink_core::DEFAULT_CHUNK_SIZE;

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

/// Group Epoch key record (forward & post-compromise security on membership changes).
#[derive(Clone, Serialize, Deserialize)]
pub struct GroupEpochKey {
    pub conv_id: ConversationId,
    pub epoch: u64,
    pub key: [u8; 32],
}

/// Reserved extension point for RFC 9420 (`openmls`) TreeKEM upgrade for large groups (>50 devices).
pub trait GroupKeyProvider: Send + Sync {
    fn current_epoch(&self, conv_id: ConversationId) -> Option<(u64, [u8; 32])>;
    fn key_for_epoch(&self, conv_id: ConversationId, epoch: u64) -> Option<[u8; 32]>;
    fn rotate_epoch(&self, conv_id: ConversationId) -> GroupEpochKey;
    fn install_epoch_key(&self, record: GroupEpochKey);
}

/// Default Epoch-rotating Group Key Manager.
#[derive(Default)]
pub struct GroupKeyManager {
    keys: RwLock<HashMap<(ConversationId, u64), [u8; 32]>>,
    latest_epoch: RwLock<HashMap<ConversationId, u64>>,
}

impl GroupKeyManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Wrap a group epoch key for a specific member via their 1v1 E2EE shared key.
    pub fn wrap_for_member(
        identity: &DeviceIdentity,
        member_x25519_pub: &[u8; 32],
        record: &GroupEpochKey,
    ) -> BlinkResult<([u8; 24], Vec<u8>)> {
        let shared = identity.shared_secret(member_x25519_pub);
        let mut aad = Vec::with_capacity(40);
        aad.extend_from_slice(record.conv_id.as_bytes());
        aad.extend_from_slice(&record.epoch.to_be_bytes());
        aead_encrypt(&shared, &aad, &record.key)
    }

    /// Unwrap a distributed group epoch key from an admin/owner.
    pub fn unwrap_from_sender(
        identity: &DeviceIdentity,
        sender_x25519_pub: &[u8; 32],
        conv_id: ConversationId,
        epoch: u64,
        nonce: &[u8; 24],
        wrapped: &[u8],
    ) -> BlinkResult<GroupEpochKey> {
        let shared = identity.shared_secret(sender_x25519_pub);
        let mut aad = Vec::with_capacity(40);
        aad.extend_from_slice(conv_id.as_bytes());
        aad.extend_from_slice(&epoch.to_be_bytes());
        let plain = aead_decrypt(&shared, nonce, &aad, wrapped)?;
        let key: [u8; 32] = plain
            .try_into()
            .map_err(|_| BlinkError::Crypto("invalid unwrapped group key length".into()))?;
        Ok(GroupEpochKey { conv_id, epoch, key })
    }

    /// Remove all cached epoch keys for a conversation (e.g. after leaving or being removed).
    pub fn remove_conversation(&self, conv_id: ConversationId) {
        self.latest_epoch.write().remove(&conv_id);
        self.keys.write().retain(|(cid, _), _| *cid != conv_id);
    }

    fn prune_epochs_locked(
        keys: &mut HashMap<(ConversationId, u64), [u8; 32]>,
        conv_id: ConversationId,
        latest_epoch: u64,
    ) {
        let min_keep =
            latest_epoch.saturating_sub((MAX_RETAINED_GROUP_EPOCHS as u64).saturating_sub(1));
        keys.retain(|(cid, ep), _| *cid != conv_id || *ep >= min_keep);
    }
}

impl GroupKeyProvider for GroupKeyManager {
    fn current_epoch(&self, conv_id: ConversationId) -> Option<(u64, [u8; 32])> {
        let ep = *self.latest_epoch.read().get(&conv_id)?;
        let key = *self.keys.read().get(&(conv_id, ep))?;
        Some((ep, key))
    }

    fn key_for_epoch(&self, conv_id: ConversationId, epoch: u64) -> Option<[u8; 32]> {
        self.keys.read().get(&(conv_id, epoch)).copied()
    }

    fn rotate_epoch(&self, conv_id: ConversationId) -> GroupEpochKey {
        let mut latest = self.latest_epoch.write();
        let next_epoch = latest.get(&conv_id).map(|e| e + 1).unwrap_or(1);
        let mut key = [0u8; 32];
        OsRng.fill_bytes(&mut key);
        latest.insert(conv_id, next_epoch);
        let mut keys = self.keys.write();
        keys.insert((conv_id, next_epoch), key);
        Self::prune_epochs_locked(&mut keys, conv_id, next_epoch);
        GroupEpochKey {
            conv_id,
            epoch: next_epoch,
            key,
        }
    }

    fn install_epoch_key(&self, record: GroupEpochKey) {
        let mut latest = self.latest_epoch.write();
        let cur = latest.get(&record.conv_id).copied().unwrap_or(0);
        let top = if record.epoch >= cur {
            latest.insert(record.conv_id, record.epoch);
            record.epoch
        } else {
            cur
        };
        let min_keep = top.saturating_sub((MAX_RETAINED_GROUP_EPOCHS as u64).saturating_sub(1));
        if record.epoch < min_keep {
            return;
        }
        let mut keys = self.keys.write();
        keys.insert((record.conv_id, record.epoch), record.key);
        Self::prune_epochs_locked(&mut keys, record.conv_id, top);
    }
}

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
    let chunks = ((total_bytes + chunk_size as u64 - 1) / chunk_size as u64).max(1) as u32;
    Ok((*hasher.finalize().as_bytes(), total_bytes, chunks))
}

#[cfg(test)]
mod tests {
    use super::*;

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
