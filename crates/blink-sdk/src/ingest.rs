use crate::signing::ack_payload;
use crate::BlinkClient;
use blink_core::{
    current_wall_ms, BlinkEvent, BlobRecord, ClipboardContentType,
    ControlFrame, ConversationId, ConversationSummary, ConversationType, DeliveryState,
    DeviceId, EncryptedMessageEnvelope, HlcTimestamp, MemberRole, MessageBody, MessageId, MessageView,
    TrustLevel, DEFAULT_CHUNK_SIZE,
};
use blink_crypto::{aead_decrypt, DeviceIdentity, GroupKeyProvider};
use parking_lot::Mutex;
use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::Arc;

impl BlinkClient {
    pub(crate) fn map_inbound_conv_id(
        &self,
        wire_conv_id: ConversationId,
        peer_id: DeviceId,
    ) -> ConversationId {
        if wire_conv_id == ConversationId::self_cluster(peer_id.as_bytes()) {
            self.self_conversation_id()
        } else {
            wire_conv_id
        }
    }

    pub(crate) fn retry_pending(self: &Arc<Self>, id: DeviceId, addr: SocketAddr) {
        struct RetryPeerGuard {
            set: Arc<Mutex<HashSet<DeviceId>>>,
            id: DeviceId,
        }
        impl Drop for RetryPeerGuard {
            fn drop(&mut self) {
                self.set.lock().remove(&self.id);
            }
        }

        if !self.retrying_peers.lock().insert(id) {
            return;
        }
        let guard = RetryPeerGuard {
            set: self.retrying_peers.clone(),
            id,
        };
        let weak = Arc::downgrade(self);
        self.spawn_worker(async move {
            let _guard = guard;
            let Some(c) = weak.upgrade() else { return };
            let Ok(Some(peer)) = c.store.get_device(id) else {
                return;
            };
            if c.net.connected_peer(addr) != Some(id) {
                return;
            }
            // Deliver any pending group epoch keys BEFORE replaying group messages so
            // lagging members can decrypt queued messages on the first pass.
            if let Ok(pending_keys) = c.store.pending_group_keys_for(id) {
                let self_id = c.self_device_id();
                for (conv_id, _) in pending_keys {
                    if c.net.connected_peer(addr) != Some(id) {
                        return;
                    }
                    let Ok(Some(conv)) = c.store.get_conversation(conv_id) else {
                        let _ = c.store.ack_group_key_sync(id, conv_id, u64::MAX);
                        continue;
                    };
                    if conv.conv_type != ConversationType::Group {
                        let _ = c.store.ack_group_key_sync(id, conv_id, u64::MAX);
                        continue;
                    }
                    let members = c.store.list_conversation_members(conv_id).unwrap_or_default();
                    if !members.contains(&self_id) || !members.contains(&id) {
                        let _ = c.store.ack_group_key_sync(id, conv_id, u64::MAX);
                        continue;
                    }
                    let Some((epoch, key)) = c.group_keys.current_epoch(conv_id) else {
                        continue;
                    };
                    let epoch_key = blink_crypto::GroupEpochKey {
                        conv_id,
                        epoch,
                        key,
                    };
                    let Some(dist) = c.build_group_key_dist(
                        &peer.x25519_pub,
                        conv_id,
                        &conv.title,
                        &epoch_key,
                        &members,
                    ) else {
                        continue;
                    };
                    if c.net.send_control(addr, &dist).await.is_err() {
                        return;
                    }
                    let _ = c.store.ack_group_key_sync(id, conv_id, epoch);
                }
            }

            let mut cursor = 0;
            loop {
                let Some(c) = weak.upgrade() else { break };
                let Ok(Some(peer)) = c.store.get_device(id) else {
                    break;
                };
                if c.net.connected_peer(addr) != Some(id) {
                    break;
                }
                let Ok(batch) = c.store.pending_for(id, cursor, 64) else {
                    break;
                };
                if batch.is_empty() {
                    break;
                }
                for (row, msg) in batch {
                    cursor = row;
                    if msg.sender_id != c.self_device_id()
                        || matches!(
                            msg.body,
                            MessageBody::Recalled | MessageBody::Clipboard { .. }
                        )
                    {
                        continue;
                    }
                    if msg.conv_id == c.self_conversation_id()
                        && peer.trust_level != TrustLevel::SelfCluster
                    {
                        continue;
                    }
                    let Ok(envelope) = c.encrypt_envelope_for_peer(&msg, &peer.x25519_pub) else {
                        continue;
                    };
                    if c.net.send_message(addr, &envelope).await.is_err() {
                        return;
                    }
                }
            }
        });
    }

    pub(crate) async fn send_delivery_ack(
        &self,
        addr: SocketAddr,
        conv_id: ConversationId,
        msg_id: MessageId,
        new_hlc: HlcTimestamp,
    ) {
        let recipient = self.self_device_id();
        let signature = self
            .identity
            .sign(&ack_payload(recipient, conv_id, msg_id, new_hlc))
            .to_vec();
        let ack = ControlFrame::SignedDeliveryAck {
            recipient,
            conv_id,
            msg_id,
            new_hlc,
            signature,
        };
        let _ = self.net.send_control(addr, &ack).await;
    }

    pub(crate) fn acknowledge_delivery(
        &self,
        peer: DeviceId,
        conv_id: ConversationId,
        msg_id: MessageId,
        new_hlc: HlcTimestamp,
    ) {
        if self
            .store
            .acknowledge(peer, conv_id, msg_id, self.self_device_id())
            .unwrap_or(false)
        {
            let _ = self.clock.receive(new_hlc);
            let _ = self.events_tx.send(BlinkEvent::MessageStateChanged {
                conv_id,
                msg_id,
                state: DeliveryState::Delivered,
            });
        }
    }

    pub(crate) async fn ingest_encrypted_envelope(
        &self,
        envelope: EncryptedMessageEnvelope,
        reply_ack_to: Option<SocketAddr>,
    ) {
        let Some(peer) = self.store.get_device(envelope.sender_id).ok().flatten() else {
            return;
        };
        if DeviceIdentity::verify(&peer.ed25519_pub, &envelope.ciphertext, &envelope.signature)
            .is_err()
        {
            return;
        }
        let existing_direct = if envelope.epoch > 0 {
            self.store.get_conversation(envelope.conv_id).ok().flatten()
        } else {
            None
        };
        if let Some(ref ex) = existing_direct {
            if ex.conv_type == ConversationType::Group {
                let members = self
                    .store
                    .list_conversation_members(envelope.conv_id)
                    .unwrap_or_default();
                if !members.contains(&self.self_device_id())
                    || !members.contains(&envelope.sender_id)
                {
                    return;
                }
            }
        }
        let key = if envelope.epoch > 0 {
            match self.group_keys.key_for_epoch(envelope.conv_id, envelope.epoch) {
                Some(k) => k,
                None => {
                    self.maybe_request_group_key_sync(
                        envelope.conv_id,
                        envelope.sender_id,
                        reply_ack_to,
                    );
                    return;
                }
            }
        } else {
            self.identity.shared_secret(&peer.x25519_pub)
        };
        let Ok(plain) = aead_decrypt(
            &key,
            &envelope.nonce,
            envelope.conv_id.as_bytes(),
            &envelope.ciphertext,
        ) else {
            return;
        };
        let Ok(mut msg) = serde_json::from_slice::<MessageView>(&plain) else {
            return;
        };
        if msg.msg_id != envelope.msg_id
            || msg.conv_id != envelope.conv_id
            || msg.sender_id != envelope.sender_id
            || msg.epoch != envelope.epoch
        {
            return;
        }
        let is_peer_self_cluster =
            envelope.conv_id == ConversationId::self_cluster(envelope.sender_id.as_bytes());
        if envelope.conv_id == self.self_conversation_id()
            || (is_peer_self_cluster && peer.trust_level != TrustLevel::SelfCluster)
        {
            return;
        }
        if envelope.epoch > 0 {
            if let Some((cur_ep, _)) = self.group_keys.current_epoch(envelope.conv_id) {
                if envelope.epoch < cur_ep {
                    self.maybe_push_latest_group_key(
                        envelope.conv_id,
                        envelope.sender_id,
                        reply_ack_to,
                    );
                }
            }
        }
        let merged_hlc = self.clock.receive(msg.hlc_ts);
        // A lost ack must not repeat side effects, unread increments or FTS entries.
        if let Ok(Some(sender)) = self.store.get_message_sender(msg.msg_id) {
            if let Some(addr) = reply_ack_to.filter(|_| sender == msg.sender_id) {
                self.send_delivery_ack(addr, envelope.conv_id, msg.msg_id, merged_hlc)
                    .await;
            }
            return;
        }
        msg.state = DeliveryState::Delivered;

        msg.conv_id = self.map_inbound_conv_id(envelope.conv_id, envelope.sender_id);

        let existing = existing_direct
            .or_else(|| self.store.get_conversation(msg.conv_id).ok().flatten());

        let conv_type = if is_peer_self_cluster {
            ConversationType::SelfCluster
        } else if let Some(ref ex) = existing {
            ex.conv_type
        } else if msg.epoch > 0 {
            ConversationType::Group
        } else {
            ConversationType::Chat
        };
        let title = existing
            .as_ref()
            .map(|c| c.title.clone())
            .unwrap_or_else(|| {
                if is_peer_self_cluster {
                    "我的设备".to_string()
                } else {
                    peer.nickname.clone()
                }
            });
        let pinned = existing
            .as_ref()
            .map(|c| c.pinned)
            .unwrap_or(is_peer_self_cluster);
        let muted = existing.as_ref().map(|c| c.muted).unwrap_or(false);

        let _ = self.store.upsert_conversation(&ConversationSummary {
            conv_id: msg.conv_id,
            conv_type,
            title,
            current_epoch: msg.epoch,
            pinned,
            muted,
            unread_count: 0,
            last_msg_hlc: msg.hlc_ts,
            last_preview: Some(msg.body.plain_text()),
            updated_at: current_wall_ms(),
        });
        // Ensure both participants are registered as members for targeted replies/reactions
        let _ = self.store.add_conversation_member(
            msg.conv_id,
            self.identity.device_id(),
            MemberRole::Member,
            msg.epoch,
        );
        let _ = self.store.add_conversation_member(
            msg.conv_id,
            envelope.sender_id,
            MemberRole::Member,
            msg.epoch,
        );
        if self.store.insert_message(&msg, true).is_err() {
            return;
        }

        match &msg.body {
            MessageBody::Clipboard {
                content_type,
                preview_text,
                blake3_hash,
                blob_hash,
            } => match content_type {
                ClipboardContentType::Text => {
                    if is_peer_self_cluster && self.auto_clipboard_sync() {
                        self.clipboard_guard
                            .record_remote_write(*blake3_hash, msg.sender_id);
                        let _ = self.adapters.write_clipboard_text(preview_text);
                    }
                }
                ClipboardContentType::Image => {
                    let target_hash = blob_hash.unwrap_or(*blake3_hash);
                    let auto_write = is_peer_self_cluster && self.auto_clipboard_sync();
                    let _ = self.request_clipboard_image_download(
                        msg.sender_id,
                        target_hash,
                        auto_write,
                    );
                }
                ClipboardContentType::FileRef => {}
            }
            MessageBody::File { file_name, size_bytes, mime_type, blake3_hash, .. }
            | MessageBody::Image { file_name, size_bytes, mime_type, blake3_hash, .. } => {
                let total_chunks = match &msg.body {
                    MessageBody::File { total_chunks, .. } => *total_chunks,
                    _ => size_bytes.div_ceil(DEFAULT_CHUNK_SIZE as u64).max(1) as u32,
                };
                let _ = self.store.upsert_blob(&BlobRecord {
                    blake3_hash: *blake3_hash,
                    file_name: file_name.clone(),
                    size_bytes: *size_bytes,
                    mime_type: mime_type.clone(),
                    local_path: None,
                    received_chunks: 0,
                    total_chunks,
                });
                if self.config.data_dir != ":memory:"
                    && *size_bytes <= self.config.auto_download_limit
                {
                    let _ = self.download_attachment(&msg, self.downloads_dir());
                }
            }
            _ => {}
        }

        let _ = self
            .events_tx
            .send(BlinkEvent::MessageReceived(msg.clone()));

        if let Some(peer_addr) = reply_ack_to {
            self.send_delivery_ack(peer_addr, envelope.conv_id, msg.msg_id, merged_hlc)
                .await;
        }
    }

}
