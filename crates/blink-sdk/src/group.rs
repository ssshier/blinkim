use crate::signing::{
    group_key_signing_bytes, group_key_sync_req_signing_bytes, group_member_left_signing_bytes,
    group_member_removed_signing_bytes,
};
use crate::{BlinkClient, KEY_SYNC_COOLDOWN};
use blink_core::{
    current_wall_ms, BlinkError, BlinkEvent, BlinkResult, ControlFrame, ConversationId,
    ConversationSummary, ConversationType, DeviceId, HlcTimestamp, MemberRole,
};
use blink_crypto::{GroupKeyManager, GroupKeyProvider};
use std::net::SocketAddr;
use std::time::{Duration, Instant};

impl BlinkClient {
    pub fn open_direct_chat(&self, peer_device_id: DeviceId) -> BlinkResult<ConversationSummary> {
        let conv_id = ConversationId::direct_chat(self.identity.device_id(), peer_device_id);
        let title = self
            .store
            .get_device(peer_device_id)?
            .map(|d| d.nickname)
            .unwrap_or_else(|| peer_device_id.short_fingerprint());
        let summary = ConversationSummary {
            conv_id,
            conv_type: ConversationType::Chat,
            title,
            current_epoch: 0,
            pinned: false,
            muted: false,
            unread_count: 0,
            last_msg_hlc: HlcTimestamp::default(),
            last_preview: None,
            updated_at: current_wall_ms(),
        };
        self.store.upsert_conversation(&summary)?;
        self.store.add_conversation_member(
            conv_id,
            self.identity.device_id(),
            MemberRole::Owner,
            0,
        )?;
        self.store
            .add_conversation_member(conv_id, peer_device_id, MemberRole::Member, 0)?;
        let _ = self
            .events_tx
            .send(BlinkEvent::ConversationUpdated(summary.clone()));
        Ok(summary)
    }

    /// Create an encrypted Group conversation, rotate Epoch 1 key, and distribute it
    /// to every online member over their 1v1 E2EE channel.
    pub fn create_group(
        &self,
        title: String,
        member_ids: Vec<DeviceId>,
    ) -> BlinkResult<ConversationSummary> {
        let conv_id = ConversationId::new_group();
        let epoch_key = self.group_keys.rotate_epoch(conv_id);
        let mut all_members = vec![self.identity.device_id()];
        for m in &member_ids {
            if !all_members.contains(m) {
                all_members.push(*m);
            }
        }
        let summary = ConversationSummary {
            conv_id,
            conv_type: ConversationType::Group,
            title: title.clone(),
            current_epoch: epoch_key.epoch,
            pinned: false,
            muted: false,
            unread_count: 0,
            last_msg_hlc: HlcTimestamp::default(),
            last_preview: None,
            updated_at: current_wall_ms(),
        };
        self.store.upsert_conversation(&summary)?;
        self.store
            .save_group_key(conv_id, epoch_key.epoch, &epoch_key.key)?;
        self.store.add_conversation_member(
            conv_id,
            self.identity.device_id(),
            MemberRole::Owner,
            epoch_key.epoch,
        )?;
        for m in &member_ids {
            self.store
                .add_conversation_member(conv_id, *m, MemberRole::Member, epoch_key.epoch)?;
        }

        // Distribute signed & wrapped Epoch key to each member over 1v1 E2EE (and queue offline peers)
        self.distribute_group_key(conv_id, &title, &epoch_key, &all_members);

        let _ = self
            .events_tx
            .send(BlinkEvent::ConversationUpdated(summary.clone()));
        Ok(summary)
    }

    /// Invite additional devices into an existing Group conversation, rotating the Epoch key
    /// and distributing the new key + full member list over each member's 1v1 E2EE channel.
    pub fn invite_to_group(
        &self,
        conv_id: ConversationId,
        new_members: Vec<DeviceId>,
    ) -> BlinkResult<Vec<DeviceId>> {
        let existing_conv = self
            .store
            .get_conversation(conv_id)?
            .ok_or_else(|| BlinkError::NotFound("group conversation not found".into()))?;
        if existing_conv.conv_type != ConversationType::Group {
            return Err(BlinkError::InvalidArgument(
                "only group conversations support inviting members".into(),
            ));
        }

        let mut all_members = self.store.list_conversation_members(conv_id)?;
        let self_id = self.identity.device_id();
        if !all_members.contains(&self_id) {
            all_members.push(self_id);
        }
        for m in new_members {
            if !all_members.contains(&m) {
                all_members.push(m);
            }
        }

        let epoch_key = self.group_keys.rotate_epoch(conv_id);
        let updated_summary = ConversationSummary {
            current_epoch: epoch_key.epoch,
            updated_at: current_wall_ms(),
            ..existing_conv
        };
        self.store.upsert_conversation(&updated_summary)?;
        self.store
            .save_group_key(conv_id, epoch_key.epoch, &epoch_key.key)?;
        for m in &all_members {
            let role = if *m == self_id {
                MemberRole::Owner
            } else {
                MemberRole::Member
            };
            self.store
                .add_conversation_member(conv_id, *m, role, epoch_key.epoch)?;
        }

        // Distribute new rotated Epoch key to all peer members (and queue offline peers)
        self.distribute_group_key(conv_id, &updated_summary.title, &epoch_key, &all_members);

        let _ = self
            .events_tx
            .send(BlinkEvent::ConversationUpdated(updated_summary));
        Ok(all_members)
    }

    pub(crate) fn build_group_key_dist(
        &self,
        peer_x25519_pub: &[u8; 32],
        conv_id: ConversationId,
        title: &str,
        epoch_key: &blink_crypto::GroupEpochKey,
        all_members: &[DeviceId],
    ) -> Option<ControlFrame> {
        let self_id = self.identity.device_id();
        let (nonce, wrapped_key) =
            GroupKeyManager::wrap_for_member(&self.identity, peer_x25519_pub, epoch_key).ok()?;
        let sig_payload = group_key_signing_bytes(
            &self_id,
            &conv_id,
            epoch_key.epoch,
            &nonce,
            &wrapped_key,
        );
        let signature = self.identity.sign(&sig_payload).to_vec();
        Some(ControlFrame::GroupKeyDist {
            sender_id: self_id,
            conv_id,
            title: title.to_string(),
            epoch: epoch_key.epoch,
            members: all_members.to_vec(),
            nonce,
            wrapped_key,
            signature,
        })
    }

    pub(crate) fn distribute_group_key(
        &self,
        conv_id: ConversationId,
        title: &str,
        epoch_key: &blink_crypto::GroupEpochKey,
        all_members: &[DeviceId],
    ) {
        let self_id = self.identity.device_id();
        let recipients: Vec<DeviceId> = all_members
            .iter()
            .copied()
            .filter(|m| *m != self_id)
            .collect();
        let _ = self
            .store
            .queue_group_key_sync(conv_id, epoch_key.epoch, &recipients);
        for m in recipients {
            let Some(peer) = self.store.get_device(m).ok().flatten() else {
                continue;
            };
            if peer.ed25519_pub == [0u8; 32] {
                continue;
            }
            let Some(addr) = self.net.peer_addr(m) else {
                continue;
            };
            let Some(dist) =
                self.build_group_key_dist(&peer.x25519_pub, conv_id, title, epoch_key, all_members)
            else {
                continue;
            };
            let net = self.net.clone();
            let store = self.store.clone();
            let epoch = epoch_key.epoch;
            self.runtime.spawn(async move {
                if net.send_control(addr, &dist).await.is_ok() {
                    let _ = store.ack_group_key_sync(m, conv_id, epoch);
                }
            });
        }
    }

    pub(crate) fn should_trigger_key_sync(&self, conv_id: ConversationId, peer_id: DeviceId) -> bool {
        let now = Instant::now();
        let mut map = self.key_sync_cooldown.lock();
        if map
            .get(&(conv_id, peer_id))
            .is_some_and(|last| now.duration_since(*last) < KEY_SYNC_COOLDOWN)
        {
            return false;
        }
        map.insert((conv_id, peer_id), now);
        if map.len() > 128 {
            map.retain(|_, ts| now.duration_since(*ts) < Duration::from_secs(60));
        }
        true
    }

    pub(crate) fn maybe_request_group_key_sync(
        &self,
        conv_id: ConversationId,
        sender_id: DeviceId,
        fallback_addr: Option<SocketAddr>,
    ) {
        let self_id = self.self_device_id();
        if conv_id == self.self_conversation_id() || sender_id == self_id {
            return;
        }
        let Ok(Some(conv)) = self.store.get_conversation(conv_id) else {
            return;
        };
        if conv.conv_type != ConversationType::Group {
            return;
        }
        let members = self
            .store
            .list_conversation_members(conv_id)
            .unwrap_or_default();
        if !members.contains(&self_id) || !members.contains(&sender_id) {
            return;
        }
        let Some(addr) = self.net.peer_addr(sender_id).or(fallback_addr) else {
            return;
        };
        if !self.should_trigger_key_sync(conv_id, sender_id) {
            return;
        }
        let have_epoch = self
            .group_keys
            .current_epoch(conv_id)
            .map(|(e, _)| e)
            .unwrap_or(0);
        let sig_payload = group_key_sync_req_signing_bytes(&conv_id, &self_id, have_epoch);
        let signature = self.identity.sign(&sig_payload).to_vec();
        let req = ControlFrame::GroupKeySyncRequest {
            conv_id,
            sender_id: self_id,
            have_epoch,
            signature,
        };
        let net = self.net.clone();
        self.runtime.spawn(async move {
            let _ = net.send_control(addr, &req).await;
        });
    }

    pub(crate) fn maybe_push_latest_group_key(
        &self,
        conv_id: ConversationId,
        peer_id: DeviceId,
        fallback_addr: Option<SocketAddr>,
    ) {
        let self_id = self.self_device_id();
        if conv_id == self.self_conversation_id() || peer_id == self_id {
            return;
        }
        let Ok(Some(conv)) = self.store.get_conversation(conv_id) else {
            return;
        };
        if conv.conv_type != ConversationType::Group {
            return;
        }
        let members = self
            .store
            .list_conversation_members(conv_id)
            .unwrap_or_default();
        if !members.contains(&self_id) || !members.contains(&peer_id) {
            return;
        }
        let Some((epoch, key)) = self.group_keys.current_epoch(conv_id) else {
            return;
        };
        let Some(peer) = self.store.get_device(peer_id).ok().flatten() else {
            return;
        };
        if peer.ed25519_pub == [0u8; 32] {
            return;
        }
        let Some(addr) = self.net.peer_addr(peer_id).or(fallback_addr) else {
            return;
        };
        if !self.should_trigger_key_sync(conv_id, peer_id) {
            return;
        }
        let epoch_key = blink_crypto::GroupEpochKey {
            conv_id,
            epoch,
            key,
        };
        let Some(dist) =
            self.build_group_key_dist(&peer.x25519_pub, conv_id, &conv.title, &epoch_key, &members)
        else {
            return;
        };
        let net = self.net.clone();
        let store = self.store.clone();
        self.runtime.spawn(async move {
            if net.send_control(addr, &dist).await.is_ok() {
                let _ = store.ack_group_key_sync(peer_id, conv_id, epoch);
            }
        });
    }

    /// Rotate the Epoch key for a Group conversation and distribute it to online members.
    pub fn rotate_group_key(&self, conv_id: ConversationId) -> BlinkResult<u64> {
        let existing = self
            .store
            .list_conversations()?
            .into_iter()
            .find(|c| c.conv_id == conv_id)
            .ok_or_else(|| BlinkError::NotFound("group conversation not found".into()))?;
        if existing.conv_type != ConversationType::Group {
            return Err(BlinkError::InvalidArgument(
                "only group conversations support key rotation".into(),
            ));
        }
        let members = self.store.list_conversation_members(conv_id)?;
        let epoch_key = self.group_keys.rotate_epoch(conv_id);
        let updated = ConversationSummary {
            current_epoch: epoch_key.epoch,
            updated_at: current_wall_ms(),
            ..existing
        };
        self.store.upsert_conversation(&updated)?;
        self.store
            .save_group_key(conv_id, epoch_key.epoch, &epoch_key.key)?;
        self.distribute_group_key(conv_id, &updated.title, &epoch_key, &members);
        let _ = self
            .events_tx
            .send(BlinkEvent::ConversationUpdated(updated));
        Ok(epoch_key.epoch)
    }

    /// Remove a member from a Group conversation, rotate the Epoch key, and notify remaining members and the removed peer.
    pub fn remove_group_member(
        &self,
        conv_id: ConversationId,
        target_id: DeviceId,
    ) -> BlinkResult<Vec<DeviceId>> {
        let self_id = self.identity.device_id();
        if target_id == self_id {
            return Err(BlinkError::InvalidArgument(
                "use leave_group to remove yourself from a group".into(),
            ));
        }
        let existing = self
            .store
            .list_conversations()?
            .into_iter()
            .find(|c| c.conv_id == conv_id)
            .ok_or_else(|| BlinkError::NotFound("group conversation not found".into()))?;
        if existing.conv_type != ConversationType::Group {
            return Err(BlinkError::InvalidArgument(
                "only group conversations support removing members".into(),
            ));
        }
        let mut members = self.store.list_conversation_members(conv_id)?;
        if !members.contains(&target_id) {
            return Err(BlinkError::NotFound("member not found in group".into()));
        }
        self.store.remove_conversation_member(conv_id, target_id)?;
        members.retain(|m| *m != target_id);
        if !members.contains(&self_id) {
            members.push(self_id);
        }

        let epoch_key = self.group_keys.rotate_epoch(conv_id);
        let updated = ConversationSummary {
            current_epoch: epoch_key.epoch,
            updated_at: current_wall_ms(),
            ..existing
        };
        self.store.upsert_conversation(&updated)?;
        self.store
            .save_group_key(conv_id, epoch_key.epoch, &epoch_key.key)?;
        self.distribute_group_key(conv_id, &updated.title, &epoch_key, &members);

        if let Some(addr) = self.net.peer_addr(target_id) {
            let sig_payload = group_member_removed_signing_bytes(&conv_id, &self_id, &target_id);
            let signature = self.identity.sign(&sig_payload).to_vec();
            let frame = ControlFrame::GroupMemberRemoved {
                conv_id,
                sender_id: self_id,
                target_id,
                signature,
            };
            let net = self.net.clone();
            self.runtime.spawn(async move {
                let _ = net.send_control(addr, &frame).await;
            });
        }

        let _ = self
            .events_tx
            .send(BlinkEvent::ConversationUpdated(updated));
        Ok(members)
    }

    /// Leave a Group conversation, notify online peers, and delete the local group state.
    pub fn leave_group(&self, conv_id: ConversationId) -> BlinkResult<()> {
        let existing = self
            .store
            .list_conversations()?
            .into_iter()
            .find(|c| c.conv_id == conv_id)
            .ok_or_else(|| BlinkError::NotFound("group conversation not found".into()))?;
        if existing.conv_type != ConversationType::Group {
            return Err(BlinkError::InvalidArgument(
                "only group conversations can be left".into(),
            ));
        }
        let self_id = self.identity.device_id();
        let sig_payload = group_member_left_signing_bytes(&conv_id, &self_id);
        let signature = self.identity.sign(&sig_payload).to_vec();
        let frame = ControlFrame::GroupMemberLeft {
            conv_id,
            sender_id: self_id,
            signature,
        };
        self.send_control_to_conversation(conv_id, frame);
        self.group_keys.remove_conversation(conv_id);
        let _ = self.store.delete_group_key(conv_id);
        self.store.delete_conversation(conv_id)?;
        let _ = self
            .events_tx
            .send(BlinkEvent::ConversationDeleted(conv_id));
        Ok(())
    }

}
