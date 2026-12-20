use super::{
    totp_sync_signing_bytes, TOTP_REQ_DOMAIN, TOTP_SYNC_BATCH_SIZE, TOTP_SYNC_COOLDOWN,
    TOTP_SYNC_DOMAIN,
};
use crate::BlinkClient;
use blink_core::{
    BlinkEvent, ControlFrame, DeviceId, DeviceInfo, TotpEntry, TotpVersionDigest, TrustLevel,
};
use blink_crypto::totp::validate_totp_params;
use blink_crypto::{aead_decrypt, aead_encrypt, DeviceIdentity};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

impl BlinkClient {
    fn should_trigger_totp_sync(&self, peer_id: DeviceId, force: bool) -> bool {
        let now = Instant::now();
        let mut map = self.totp_sync_cooldown.lock();
        if !force
            && map
                .get(&peer_id)
                .is_some_and(|last| now.duration_since(*last) < TOTP_SYNC_COOLDOWN)
        {
            return false;
        }
        map.insert(peer_id, now);
        if map.len() > 128 {
            map.retain(|_, ts| now.duration_since(*ts) < Duration::from_secs(300));
        }
        true
    }

    pub(crate) fn resolve_peer_socket_addr(&self, peer: &DeviceInfo) -> Option<SocketAddr> {
        if let Some(addr) = self.net.peer_addr(peer.device_id) {
            return Some(addr);
        }
        let ip_str = peer.last_ip.as_deref()?;
        if peer.port == 0 {
            return None;
        }
        ip_str.parse().ok().map(|ip| SocketAddr::new(ip, peer.port))
    }

    pub(crate) fn send_totp_entries_to_peer(
        &self,
        peer: &DeviceInfo,
        addr: SocketAddr,
        entries: &[TotpEntry],
    ) {
        if entries.is_empty() {
            return;
        }
        let self_id = self.self_device_id();
        let key = self.identity.shared_secret(&peer.x25519_pub);
        for chunk in entries.chunks(TOTP_SYNC_BATCH_SIZE) {
            let Ok(plaintext) = serde_json::to_vec(chunk) else {
                continue;
            };
            let Ok((nonce, ciphertext)) = aead_encrypt(&key, TOTP_SYNC_DOMAIN, &plaintext) else {
                continue;
            };
            let sig_bytes = totp_sync_signing_bytes(
                TOTP_SYNC_DOMAIN,
                &self_id,
                &peer.device_id,
                &nonce,
                &ciphertext,
            );
            let signature = self.identity.sign(&sig_bytes).to_vec();
            let frame = ControlFrame::TotpVaultSync {
                sender_id: self_id,
                recipient_id: peer.device_id,
                nonce,
                ciphertext,
                signature,
            };
            let net = self.net.clone();
            self.runtime.spawn(async move {
                let _ = net.send_control(addr, &frame).await;
            });
        }
    }

    pub(crate) fn broadcast_totp_entries(&self, entries: Vec<TotpEntry>) {
        if entries.is_empty() {
            return;
        }
        for peer in self.self_cluster_peers() {
            if let Some(addr) = self.resolve_peer_socket_addr(&peer) {
                self.send_totp_entries_to_peer(&peer, addr, &entries);
            }
        }
    }

    pub(crate) fn request_totp_sync(
        &self,
        peer_id: DeviceId,
        fallback_addr: Option<SocketAddr>,
        force: bool,
    ) {
        let self_id = self.self_device_id();
        if peer_id == self_id {
            return;
        }
        let Some(peer) = self.store.get_device(peer_id).ok().flatten() else {
            return;
        };
        if peer.trust_level != TrustLevel::SelfCluster
            || peer.ed25519_pub == [0u8; 32]
            || peer.x25519_pub == [0u8; 32]
        {
            return;
        }
        let Some(addr) = self.resolve_peer_socket_addr(&peer).or(fallback_addr) else {
            return;
        };
        if !self.should_trigger_totp_sync(peer_id, force) {
            return;
        }
        let versions: Vec<TotpVersionDigest> = self
            .totp_cache
            .read()
            .values()
            .map(|e| TotpVersionDigest {
                entry_id: e.id,
                updated_hlc: e.updated_at,
                updated_by: e.updated_by,
            })
            .collect();
        let Ok(plaintext) = serde_json::to_vec(&versions) else {
            return;
        };
        let key = self.identity.shared_secret(&peer.x25519_pub);
        let Ok((nonce, ciphertext)) = aead_encrypt(&key, TOTP_REQ_DOMAIN, &plaintext) else {
            return;
        };
        let sig_bytes =
            totp_sync_signing_bytes(TOTP_REQ_DOMAIN, &self_id, &peer_id, &nonce, &ciphertext);
        let signature = self.identity.sign(&sig_bytes).to_vec();
        let frame = ControlFrame::TotpVaultSyncReq {
            sender_id: self_id,
            recipient_id: peer_id,
            nonce,
            ciphertext,
            signature,
        };
        let net = self.net.clone();
        self.runtime.spawn(async move {
            let _ = net.send_control(addr, &frame).await;
        });
    }

    /// Trigger an immediate TOTP vault version exchange with all trusted `SelfCluster` peers.
    pub fn sync_totp_vault_now(&self) {
        for peer in self.self_cluster_peers() {
            self.request_totp_sync(peer.device_id, None, true);
        }
    }

    pub(crate) fn verify_self_cluster_sender(&self, sender_id: DeviceId, recipient_id: DeviceId) -> Option<DeviceInfo> {
        let self_id = self.self_device_id();
        if recipient_id != self_id || sender_id == self_id {
            return None;
        }
        let sender = self.store.get_device(sender_id).ok().flatten()?;
        if sender.trust_level != TrustLevel::SelfCluster
            || sender.ed25519_pub == [0u8; 32]
            || sender.x25519_pub == [0u8; 32]
        {
            return None;
        }
        Some(sender)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn handle_totp_sync_req(
        &self,
        peer_addr: SocketAddr,
        sender_id: DeviceId,
        recipient_id: DeviceId,
        nonce: [u8; 24],
        ciphertext: Vec<u8>,
        signature: Vec<u8>,
    ) {
        let Some(sender) = self.verify_self_cluster_sender(sender_id, recipient_id) else {
            return;
        };
        let sig_bytes = totp_sync_signing_bytes(
            TOTP_REQ_DOMAIN,
            &sender_id,
            &recipient_id,
            &nonce,
            &ciphertext,
        );
        if DeviceIdentity::verify(&sender.ed25519_pub, &sig_bytes, &signature).is_err() {
            return;
        }
        let key = self.identity.shared_secret(&sender.x25519_pub);
        let Ok(plain) = aead_decrypt(&key, &nonce, TOTP_REQ_DOMAIN, &ciphertext) else {
            return;
        };
        let Ok(remote_versions) = serde_json::from_slice::<Vec<TotpVersionDigest>>(&plain) else {
            return;
        };
        let remote_map: HashMap<[u8; 16], (u64, DeviceId)> = remote_versions
            .into_iter()
            .map(|d| (d.entry_id, (d.updated_hlc.as_u64(), d.updated_by)))
            .collect();
        let (to_send, remote_has_newer) = {
            let cache = self.totp_cache.read();
            let to_send: Vec<TotpEntry> = cache
                .values()
                .filter(|entry| {
                    let local_key = (entry.updated_at.as_u64(), entry.updated_by);
                    remote_map
                        .get(&entry.id)
                        .is_none_or(|remote_key| local_key > *remote_key)
                })
                .cloned()
                .collect();
            let remote_has_newer = remote_map.iter().any(|(id, remote_key)| {
                cache.get(id).is_none_or(|entry| {
                    *remote_key > (entry.updated_at.as_u64(), entry.updated_by)
                })
            });
            (to_send, remote_has_newer)
        };
        if !to_send.is_empty() {
            self.send_totp_entries_to_peer(&sender, peer_addr, &to_send);
        }
        if remote_has_newer {
            self.request_totp_sync(sender_id, Some(peer_addr), false);
        }
    }

    pub(crate) fn handle_totp_sync_batch(
        &self,
        sender_id: DeviceId,
        recipient_id: DeviceId,
        nonce: [u8; 24],
        ciphertext: Vec<u8>,
        signature: Vec<u8>,
    ) {
        let Some(sender) = self.verify_self_cluster_sender(sender_id, recipient_id) else {
            return;
        };
        let sig_bytes = totp_sync_signing_bytes(
            TOTP_SYNC_DOMAIN,
            &sender_id,
            &recipient_id,
            &nonce,
            &ciphertext,
        );
        if DeviceIdentity::verify(&sender.ed25519_pub, &sig_bytes, &signature).is_err() {
            return;
        }
        let key = self.identity.shared_secret(&sender.x25519_pub);
        let Ok(plain) = aead_decrypt(&key, &nonce, TOTP_SYNC_DOMAIN, &ciphertext) else {
            return;
        };
        let Ok(entries) = serde_json::from_slice::<Vec<TotpEntry>>(&plain) else {
            return;
        };
        let mut changed = false;
        for entry in entries {
            if !entry.deleted
                && validate_totp_params(
                    &entry.payload.secret,
                    entry.payload.digits,
                    entry.payload.period,
                )
                .is_err()
            {
                continue;
            }
            self.clock.receive(entry.updated_at);
            if self.store.upsert_totp_entry(&entry).unwrap_or(false) {
                self.insert_totp_cache_lww(entry);
                changed = true;
            }
        }
        if changed {
            let _ = self.events_tx.send(BlinkEvent::TotpVaultUpdated);
        }
    }
}
