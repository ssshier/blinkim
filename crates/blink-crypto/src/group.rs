//! Group Epoch key rotation and per-member key wrapping.

use blink_core::{BlinkError, BlinkResult, ConversationId, MAX_RETAINED_GROUP_EPOCHS};
use parking_lot::RwLock;
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::{aead_decrypt, aead_encrypt, DeviceIdentity};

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
        Ok(GroupEpochKey {
            conv_id,
            epoch,
            key,
        })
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
