use crate::signing::{
    ack_payload, device_ui_changed, group_key_signing_bytes, group_key_sync_req_signing_bytes,
    group_member_left_signing_bytes, group_member_removed_signing_bytes,
    heartbeat_signing_bytes, reaction_signing_bytes, recall_signing_bytes,
};
use crate::BlinkClient;
use blink_core::{
    current_wall_ms, BlinkEvent, ControlFrame, ConversationSummary, ConversationType,
    DeviceId, DeviceInfo, MemberRole, MessageBody, TrustLevel,
};
use blink_crypto::{DeviceIdentity, GroupKeyManager, GroupKeyProvider};
use std::net::SocketAddr;
use std::sync::Arc;

impl BlinkClient {
    pub(super) async fn handle_chat_control_frame(
        self: &Arc<Self>,
        peer_addr: SocketAddr,
        frame: ControlFrame,
    ) {
        match frame {
                ControlFrame::Heartbeat {
                    device_id,
                    nickname,
                    ed25519_pub,
                    x25519_pub,
                    os,
                    listen_port,
                    signature,
                } => {
                    // Verify DeviceId binding and Ed25519 signature
                    if DeviceId::from_ed25519_pub(&ed25519_pub) != device_id {
                        return;
                    }
                    let sig_payload =
                        heartbeat_signing_bytes(&device_id, &ed25519_pub, &x25519_pub, listen_port);
                    if DeviceIdentity::verify(&ed25519_pub, &sig_payload, &signature).is_err() {
                        return;
                    }

                    let addr = SocketAddr::new(peer_addr.ip(), listen_port);
                    self.net.register_peer_addr(device_id, addr);

                    let needs_reply = self.net.register_heartbeat(device_id, peer_addr);

                    let preserved_trust = self
                        .store
                        .get_device(device_id)
                        .ok()
                        .flatten()
                        .map(|d| d.trust_level)
                        .unwrap_or(TrustLevel::Unverified);

                    let dev = DeviceInfo {
                        device_id,
                        nickname,
                        ed25519_pub,
                        x25519_pub,
                        trust_level: preserved_trust,
                        is_self: false,
                        os,
                        last_ip: Some(peer_addr.ip().to_string()),
                        port: listen_port,
                        last_seen_at: current_wall_ms(),
                        online: true,
                    };
                    let previous = self.discovered.write().insert(device_id, dev.clone());
                    self.persist_device_if_needed(previous.as_ref(), &dev);
                    let was_offline = previous.as_ref().is_none_or(|p| !p.online);
                    if device_ui_changed(previous.as_ref(), &dev) {
                        let _ = self.events_tx.send(BlinkEvent::DeviceDiscovered(dev));
                    }

                    if self.net.connected_peer(peer_addr) == Some(device_id) {
                        self.retry_pending(device_id, peer_addr);
                    }
                    // Discovery can be one-way. Respond over the incoming QUIC connection.
                    if needs_reply {
                        let hb = self.build_heartbeat();
                        let _ = self.net.send_control(peer_addr, &hb).await;
                    }
                    if preserved_trust == TrustLevel::SelfCluster && (was_offline || needs_reply) {
                        self.request_totp_sync(device_id, Some(peer_addr), false);
                        self.send_self_cluster_roster_to_peer(device_id, Some(peer_addr), true, false);
                    }
                }
                ControlFrame::SignedDeliveryAck {
                    recipient,
                    conv_id,
                    msg_id,
                    new_hlc,
                    signature,
                } => {
                    let Ok(Some(peer)) = self.store.get_device(recipient) else {
                        return;
                    };
                    let bytes = ack_payload(recipient, conv_id, msg_id, new_hlc);
                    if DeviceIdentity::verify(&peer.ed25519_pub, &bytes, &signature).is_ok() {
                        self.acknowledge_delivery(recipient, conv_id, msg_id, new_hlc);
                    }
                }
                ControlFrame::DeliveryAck {
                    conv_id,
                    msg_id,
                    new_hlc,
                } => {
                    // Legacy peers did not carry their identity in the ack.
                    if let Some(peer) = self.net.connected_peer(peer_addr) {
                        self.acknowledge_delivery(peer, conv_id, msg_id, new_hlc);
                    }
                }
                ControlFrame::ReadReceipt {
                    conv_id,
                    reader_id,
                    up_to_hlc,
                } => {
                    let local_conv_id = self.map_inbound_conv_id(conv_id, reader_id);
                    if reader_id == self.self_device_id() {
                        let _ = self
                            .store
                            .mark_conversation_read(local_conv_id, reader_id, up_to_hlc);
                    } else {
                        let _ = self
                            .store
                            .record_peer_read(local_conv_id, reader_id, up_to_hlc);
                    }
                }
                ControlFrame::SyncHello {
                    from_device,
                    conv_id,
                    latest_hlc,
                } => {
                    let local_conv_id = self.map_inbound_conv_id(conv_id, from_device);
                    if !self
                        .store
                        .list_conversation_members(local_conv_id)
                        .unwrap_or_default()
                        .contains(&from_device)
                    {
                        return;
                    }
                    if local_conv_id == self.self_conversation_id()
                        && !self
                            .store
                            .get_device(from_device)
                            .ok()
                            .flatten()
                            .is_some_and(|peer| peer.trust_level == TrustLevel::SelfCluster)
                    {
                        return;
                    }
                    let Ok(missing) =
                        self.store
                            .list_messages_after(local_conv_id, latest_hlc, 200)
                    else {
                        return;
                    };
                    let Some(peer) = self.store.get_device(from_device).ok().flatten() else {
                        return;
                    };
                    let mut frames = Vec::with_capacity(missing.len());
                    for m in &missing {
                        if m.sender_id != self.self_device_id()
                            || m.deleted_at.is_some()
                            || matches!(m.body, MessageBody::Clipboard { .. })
                        {
                            continue;
                        }
                        if let Ok(env) = self.encrypt_envelope_for_peer(m, &peer.x25519_pub) {
                            frames.push(env);
                        }
                    }
                    if !frames.is_empty() {
                        let target = self.net.peer_addr(from_device).unwrap_or(peer_addr);
                        let resp = ControlFrame::MissingEvents { conv_id, frames };
                        let _ = self.net.send_control(target, &resp).await;
                    }
                }
                ControlFrame::MissingEvents { frames, .. } => {
                    for env in frames {
                        self.ingest_encrypted_envelope(env, None).await;
                    }
                }
                ControlFrame::GroupKeyDist {
                    sender_id,
                    conv_id,
                    title,
                    epoch,
                    members,
                    nonce,
                    wrapped_key,
                    signature,
                } => {
                    let self_id = self.identity.device_id();
                    if epoch == 0
                        || sender_id == self_id
                        || conv_id == self.self_conversation_id()
                    {
                        return;
                    }
                    let Some(sender) = self.store.get_device(sender_id).ok().flatten() else {
                        return;
                    };
                    if sender.ed25519_pub == [0u8; 32] {
                        return;
                    }
                    let sig_payload =
                        group_key_signing_bytes(&sender_id, &conv_id, epoch, &nonce, &wrapped_key);
                    if DeviceIdentity::verify(&sender.ed25519_pub, &sig_payload, &signature)
                        .is_err()
                    {
                        return;
                    }
                    let existing = self.store.get_conversation(conv_id).ok().flatten();
                    if let Some(ref cur) = existing {
                        if cur.conv_type != ConversationType::Group {
                            return;
                        }
                        let cur_members = self
                            .store
                            .list_conversation_members(conv_id)
                            .unwrap_or_default();
                        if !cur_members.contains(&sender_id) {
                            return;
                        }
                        if epoch < cur.current_epoch {
                            return;
                        }
                        if epoch == cur.current_epoch
                            && self.group_keys.key_for_epoch(conv_id, epoch).is_some()
                        {
                            return;
                        }
                    }
                    let Ok(record) = GroupKeyManager::unwrap_from_sender(
                        &self.identity,
                        &sender.x25519_pub,
                        conv_id,
                        epoch,
                        &nonce,
                        &wrapped_key,
                    ) else {
                        return;
                    };
                    let was_epoch_upgrade = existing
                        .as_ref()
                        .is_some_and(|cur| epoch > cur.current_epoch);
                    let mut summary = ConversationSummary {
                        conv_id,
                        conv_type: ConversationType::Group,
                        title,
                        current_epoch: epoch,
                        pinned: existing.as_ref().map(|c| c.pinned).unwrap_or(false),
                        muted: existing.as_ref().map(|c| c.muted).unwrap_or(false),
                        unread_count: existing.as_ref().map(|c| c.unread_count).unwrap_or(0),
                        last_msg_hlc: existing
                            .as_ref()
                            .map(|c| c.last_msg_hlc)
                            .unwrap_or_default(),
                        last_preview: existing.and_then(|c| c.last_preview),
                        updated_at: current_wall_ms(),
                    };
                    if self.store.upsert_conversation(&summary).is_err() {
                        return;
                    }
                    let included = members.contains(&self_id);
                    if !included {
                        self.group_keys.remove_conversation(conv_id);
                        let _ = self.store.delete_group_key(conv_id);
                    } else {
                        if self
                            .store
                            .save_group_key(conv_id, epoch, &record.key)
                            .is_err()
                        {
                            return;
                        }
                        self.group_keys.install_epoch_key(record);
                    }
                    let prev_members = self
                        .store
                        .list_conversation_members(conv_id)
                        .unwrap_or_default();
                    for old in prev_members {
                        if !members.contains(&old) {
                            let _ = self.store.remove_conversation_member(conv_id, old);
                        }
                    }
                    for m in members {
                        let role = if m == sender_id {
                            MemberRole::Owner
                        } else {
                            MemberRole::Member
                        };
                        let _ = self.store.add_conversation_member(conv_id, m, role, epoch);
                    }
                    summary.current_epoch = epoch;
                    let _ = self
                        .events_tx
                        .send(BlinkEvent::ConversationUpdated(summary));
                    if was_epoch_upgrade && included {
                        let _ = self.request_sync(sender_id, conv_id);
                    }
                }
                ControlFrame::MessageRecall {
                    conv_id,
                    msg_id,
                    sender_id,
                    signature,
                } => {
                    let Some(sender) = self.store.get_device(sender_id).ok().flatten() else {
                        return;
                    };
                    let sig_payload = recall_signing_bytes(&conv_id, &msg_id, &sender_id);
                    if DeviceIdentity::verify(&sender.ed25519_pub, &sig_payload, &signature)
                        .is_err()
                    {
                        return;
                    }
                    // Only the original message sender may recall a message
                    let Ok(Some(orig_sender)) = self.store.get_message_sender(msg_id) else {
                        return;
                    };
                    if orig_sender != sender_id {
                        return;
                    }
                    let local_conv_id = self.map_inbound_conv_id(conv_id, sender_id);
                    let _ = self.store.recall_message(msg_id);
                    let _ = self.events_tx.send(BlinkEvent::MessageRecalled {
                        conv_id: local_conv_id,
                        msg_id,
                    });
                }
                ControlFrame::ReactionAdd {
                    conv_id,
                    msg_id,
                    emoji,
                    sender_id,
                    signature,
                } => {
                    let Some(sender) = self.store.get_device(sender_id).ok().flatten() else {
                        return;
                    };
                    let sig_payload = reaction_signing_bytes(&conv_id, &msg_id, &emoji, &sender_id);
                    if DeviceIdentity::verify(&sender.ed25519_pub, &sig_payload, &signature)
                        .is_err()
                    {
                        return;
                    }
                    let local_conv_id = self.map_inbound_conv_id(conv_id, sender_id);
                    let _ = self.store.add_reaction(msg_id, sender_id, &emoji);
                    let _ = self.events_tx.send(BlinkEvent::ReactionUpdated {
                        conv_id: local_conv_id,
                        msg_id,
                        emoji,
                        sender_id,
                    });
                }
                ControlFrame::Typing {
                    conv_id,
                    sender_id,
                    is_typing,
                } => {
                    if sender_id == self.identity.device_id() {
                        return;
                    }
                    if self.store.get_device(sender_id).ok().flatten().is_none() {
                        return;
                    }
                    let local_conv_id = self.map_inbound_conv_id(conv_id, sender_id);
                    let _ = self.events_tx.send(BlinkEvent::TypingIndicator {
                        conv_id: local_conv_id,
                        sender_id,
                        is_typing,
                    });
                }
                ControlFrame::GroupMemberLeft {
                    conv_id,
                    sender_id,
                    signature,
                } => {
                    let Some(sender) = self.store.get_device(sender_id).ok().flatten() else {
                        return;
                    };
                    let sig_payload = group_member_left_signing_bytes(&conv_id, &sender_id);
                    if DeviceIdentity::verify(&sender.ed25519_pub, &sig_payload, &signature)
                        .is_err()
                    {
                        return;
                    }
                    let members = self
                        .store
                        .list_conversation_members(conv_id)
                        .unwrap_or_default();
                    if !members.contains(&sender_id) {
                        return;
                    }
                    let _ = self.store.remove_conversation_member(conv_id, sender_id);
                    let is_owner = self
                        .store
                        .get_member_role(conv_id, self.identity.device_id())
                        .ok()
                        .flatten()
                        == Some(MemberRole::Owner as i64);
                    if is_owner {
                        let _ = self.rotate_group_key(conv_id);
                    } else if let Some(summary) = self
                        .store
                        .list_conversations()
                        .ok()
                        .and_then(|list| list.into_iter().find(|c| c.conv_id == conv_id))
                    {
                        let _ = self.events_tx.send(BlinkEvent::ConversationUpdated(summary));
                    }
                }
                ControlFrame::GroupMemberRemoved {
                    conv_id,
                    sender_id,
                    target_id,
                    signature,
                } => {
                    let Some(sender) = self.store.get_device(sender_id).ok().flatten() else {
                        return;
                    };
                    let sig_payload =
                        group_member_removed_signing_bytes(&conv_id, &sender_id, &target_id);
                    if DeviceIdentity::verify(&sender.ed25519_pub, &sig_payload, &signature)
                        .is_err()
                    {
                        return;
                    }
                    let members = self
                        .store
                        .list_conversation_members(conv_id)
                        .unwrap_or_default();
                    if !members.contains(&sender_id) {
                        return;
                    }
                    let _ = self.store.remove_conversation_member(conv_id, target_id);
                    if target_id == self.identity.device_id() {
                        self.group_keys.remove_conversation(conv_id);
                        let _ = self.store.delete_group_key(conv_id);
                    }
                    if let Some(summary) = self
                        .store
                        .list_conversations()
                        .ok()
                        .and_then(|list| list.into_iter().find(|c| c.conv_id == conv_id))
                    {
                        let _ = self.events_tx.send(BlinkEvent::ConversationUpdated(summary));
                    }
                }
                ControlFrame::GroupKeySyncRequest {
                    conv_id,
                    sender_id,
                    have_epoch,
                    signature,
                } => {
                    let self_id = self.self_device_id();
                    if conv_id == self.self_conversation_id() || sender_id == self_id {
                        return;
                    }
                    let Some(sender) = self.store.get_device(sender_id).ok().flatten() else {
                        return;
                    };
                    if sender.ed25519_pub == [0u8; 32] {
                        return;
                    }
                    let sig_payload =
                        group_key_sync_req_signing_bytes(&conv_id, &sender_id, have_epoch);
                    if DeviceIdentity::verify(&sender.ed25519_pub, &sig_payload, &signature)
                        .is_err()
                    {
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
                    let Some((cur_epoch, _)) = self.group_keys.current_epoch(conv_id) else {
                        return;
                    };
                    if cur_epoch <= have_epoch {
                        return;
                    }
                    self.maybe_push_latest_group_key(conv_id, sender_id, Some(peer_addr));
                }
            _ => {}
        }
    }
}
