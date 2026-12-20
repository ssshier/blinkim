use crate::signing::{
    generate_self_upgrade_nonce, self_upgrade_req_bytes, self_upgrade_resp_bytes,
    PendingSelfUpgrade,
};
use crate::BlinkClient;
use blink_core::{
    BlinkError, BlinkEvent, BlinkResult, ControlFrame, DeviceId, DeviceInfo,
    MemberRole, TrustLevel,
};
use std::time::{Duration, Instant};

impl BlinkClient {
    pub(crate) fn verify_verified_sender(
        &self,
        from_device: DeviceId,
        to_device: DeviceId,
    ) -> Option<DeviceInfo> {
        let self_id = self.self_device_id();
        if to_device != self_id || from_device == self_id {
            return None;
        }
        let sender = self.store.get_device(from_device).ok().flatten()?;
        if !matches!(
            sender.trust_level,
            TrustLevel::Verified | TrustLevel::SelfCluster
        ) || sender.ed25519_pub == [0u8; 32]
        {
            return None;
        }
        Some(sender)
    }

    pub(crate) fn begin_self_upgrade(&self, device_id: DeviceId, nonce: [u8; 16], outgoing: bool) -> Instant {
        let started = Instant::now();
        self.pending_self_upgrades.lock().insert(
            device_id,
            PendingSelfUpgrade {
                started,
                nonce,
                outgoing,
            },
        );
        let pending = self.pending_self_upgrades.clone();
        let events = self.events_tx.clone();
        self.runtime.spawn(async move {
            tokio::time::sleep(Duration::from_secs(120)).await;
            let mut pending = pending.lock();
            if pending
                .get(&device_id)
                .is_some_and(|p| p.started == started)
            {
                pending.remove(&device_id);
                let _ = events.send(BlinkEvent::SelfUpgradeDeclined { device_id });
            }
        });
        started
    }

    /// Request upgrading an already-`Verified` peer to `SelfCluster` without a PIN.
    /// Authenticated by pinned Ed25519 signatures over a fresh 16-byte challenge nonce.
    pub fn request_self_upgrade(&self, device_id: DeviceId) -> BlinkResult<()> {
        let self_id = self.self_device_id();
        if device_id == self_id {
            return Err(BlinkError::InvalidArgument(
                "cannot upgrade local self device".into(),
            ));
        }
        let peer = self
            .store
            .get_device(device_id)?
            .ok_or_else(|| BlinkError::NotFound("device not found".into()))?;
        match peer.trust_level {
            TrustLevel::SelfCluster => {
                return Err(BlinkError::Pairing(
                    "device is already in SelfCluster".into(),
                ));
            }
            TrustLevel::Unverified => {
                return Err(BlinkError::Pairing(
                    "device must be paired and verified first".into(),
                ));
            }
            TrustLevel::Verified => {}
        }
        let has_incoming = matches!(
            self.pending_self_upgrades.lock().get(&device_id),
            Some(p) if !p.outgoing
        );
        if has_incoming {
            return self.respond_self_upgrade(device_id, true);
        }
        let addr = self
            .net
            .peer_addr(device_id)
            .ok_or_else(|| BlinkError::Pairing("peer is offline".into()))?;
        let nonce = generate_self_upgrade_nonce();
        let sig_bytes = self_upgrade_req_bytes(self_id, device_id, &nonce);
        let frame = ControlFrame::SelfUpgradeRequest {
            from_device: self_id,
            to_device: device_id,
            nonce,
            signature: self.identity.sign(&sig_bytes).to_vec(),
        };
        let started = self.begin_self_upgrade(device_id, nonce, true);
        let net = self.net.clone();
        let pending = self.pending_self_upgrades.clone();
        let events = self.events_tx.clone();
        self.runtime.spawn(async move {
            if net.send_control(addr, &frame).await.is_err() {
                let mut pending = pending.lock();
                if pending
                    .get(&device_id)
                    .is_some_and(|p| p.started == started)
                {
                    pending.remove(&device_id);
                    let _ = events.send(BlinkEvent::SelfUpgradeDeclined { device_id });
                }
            }
        });
        Ok(())
    }

    /// Accept or decline a pending incoming `SelfCluster` upgrade request.
    /// On accept, elevates locally only after the signed response is sent.
    pub fn respond_self_upgrade(&self, device_id: DeviceId, accept: bool) -> BlinkResult<()> {
        let addr = if accept {
            let peer = self
                .store
                .get_device(device_id)?
                .ok_or_else(|| BlinkError::NotFound("device not found".into()))?;
            if !matches!(
                peer.trust_level,
                TrustLevel::Verified | TrustLevel::SelfCluster
            ) {
                return Err(BlinkError::Pairing(
                    "device must be paired and verified first".into(),
                ));
            }
            Some(
                self.net
                    .peer_addr(device_id)
                    .ok_or_else(|| BlinkError::Pairing("peer is offline".into()))?,
            )
        } else {
            self.net.peer_addr(device_id)
        };
        let pending = {
            let mut map = self.pending_self_upgrades.lock();
            if !matches!(map.get(&device_id), Some(p) if !p.outgoing) {
                return Err(BlinkError::Pairing(
                    "no pending self-upgrade request".into(),
                ));
            }
            map.remove(&device_id).expect("checked above")
        };
        let self_id = self.self_device_id();
        let sig_bytes = self_upgrade_resp_bytes(self_id, device_id, &pending.nonce, accept);
        let frame = ControlFrame::SelfUpgradeResponse {
            from_device: self_id,
            to_device: device_id,
            nonce: pending.nonce,
            accepted: accept,
            signature: self.identity.sign(&sig_bytes).to_vec(),
        };
        if let Some(addr) = addr {
            let net = self.net.clone();
            let weak = self.self_weak.get().cloned();
            let events = self.events_tx.clone();
            self.runtime.spawn(async move {
                let sent = net.send_control(addr, &frame).await.is_ok();
                if accept {
                    let upgraded = sent
                        && weak
                            .and_then(|w| w.upgrade())
                            .is_some_and(|c| c.elevate_device_trust(device_id, true).is_ok());
                    if !upgraded {
                        let _ = events.send(BlinkEvent::SelfUpgradeDeclined { device_id });
                    }
                }
            });
        }
        Ok(())
    }

    /// Cancel a pending local upgrade request; if outgoing, notifies the peer best-effort.
    pub fn cancel_self_upgrade(&self, device_id: DeviceId) {
        let Some(entry) = self.pending_self_upgrades.lock().remove(&device_id) else {
            return;
        };
        if entry.outgoing {
            if let Some(addr) = self.net.peer_addr(device_id) {
                let self_id = self.self_device_id();
                let sig_bytes = self_upgrade_resp_bytes(self_id, device_id, &entry.nonce, false);
                let frame = ControlFrame::SelfUpgradeResponse {
                    from_device: self_id,
                    to_device: device_id,
                    nonce: entry.nonce,
                    accepted: false,
                    signature: self.identity.sign(&sig_bytes).to_vec(),
                };
                let net = self.net.clone();
                self.runtime.spawn(async move {
                    let _ = net.send_control(addr, &frame).await;
                });
            }
        }
    }

    pub(crate) fn elevate_device_trust(&self, device_id: DeviceId, mark_as_self: bool) -> BlinkResult<()> {
        let level = if mark_as_self {
            TrustLevel::SelfCluster
        } else {
            TrustLevel::Verified
        };
        self.store.set_device_trust(device_id, level)?;
        if let Some(dev) = self.discovered.write().get_mut(&device_id) {
            dev.trust_level = level;
        }
        if mark_as_self {
            let _ = self.store.add_conversation_member(
                self.self_conversation_id(),
                device_id,
                MemberRole::Member,
                1,
            );
            let joined_entry = self.record_local_self_cluster_join(device_id);
            self.request_totp_sync(device_id, None, true);
            self.send_self_cluster_roster_to_peer(device_id, None, true, true);
            if let Some(entry) = joined_entry {
                self.broadcast_self_cluster_entries(vec![entry], Some(device_id), None);
            }
        } else {
            self.store
                .remove_conversation_member(self.self_conversation_id(), device_id)?;
            self.open_direct_chat(device_id)?;
        }
        let _ = self.events_tx.send(BlinkEvent::DeviceVerified {
            device_id,
            trust_level: level,
        });
        Ok(())
    }

}
