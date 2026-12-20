use crate::signing::{reaction_signing_bytes, recall_signing_bytes};
use crate::BlinkClient;
use blink_core::{
    BlinkError, BlinkEvent, BlinkResult, BlobRecord, ClipboardContentType, ControlFrame,
    ConversationId, DeliveryState, DeviceId, DeviceInfo,
    EncryptedMessageEnvelope, HlcTimestamp, MessageBody, MessageId, MessageView, TrustLevel,
    DEFAULT_CHUNK_SIZE,
};
use blink_crypto::{aead_encrypt, hash_stream, FileChunkCipher, GroupKeyProvider};
use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::path::PathBuf;

impl BlinkClient {
    pub fn request_sync(&self, peer_id: DeviceId, conv_id: ConversationId) -> BlinkResult<()> {
        let Some(addr) = self.net.peer_addr(peer_id) else {
            return Err(BlinkError::Network("peer address unknown".into()));
        };
        let latest_hlc = self
            .store
            .list_messages(conv_id, None, 1)?
            .last()
            .map(|m| m.hlc_ts)
            .unwrap_or_default();
        let hello = ControlFrame::SyncHello {
            from_device: self.identity.device_id(),
            conv_id,
            latest_hlc,
        };
        let net = self.net.clone();
        self.runtime.spawn(async move {
            let _ = net.send_control(addr, &hello).await;
        });
        Ok(())
    }

    /// Resolve the sender and file key from the stored message, including after restart.
    pub fn request_message_download(
        &self,
        id: MessageId,
        dest_dir: PathBuf,
    ) -> BlinkResult<PathBuf> {
        let msg = self
            .store
            .get_message(id)?
            .ok_or_else(|| BlinkError::NotFound("attachment message".into()))?;
        self.download_attachment(&msg, dest_dir)
    }

    pub(crate) fn download_attachment(&self, msg: &MessageView, dest_dir: PathBuf) -> BlinkResult<PathBuf> {
        match &msg.body {
            MessageBody::File {
                file_name,
                size_bytes,
                blake3_hash,
                file_key,
                ..
            }
            | MessageBody::Image {
                file_name,
                size_bytes,
                blake3_hash,
                file_key,
                ..
            } => {
                let chunks = match &msg.body {
                    MessageBody::File { total_chunks, .. } => *total_chunks,
                    _ => size_bytes.div_ceil(DEFAULT_CHUNK_SIZE as u64).max(1) as u32,
                };
                self.request_file_download(
                    msg.sender_id,
                    *blake3_hash,
                    file_name.clone(),
                    *size_bytes,
                    chunks,
                    *file_key,
                    dest_dir,
                )
            }
            _ => Err(BlinkError::InvalidArgument("not a file attachment".into())),
        }
    }

    pub fn send_text(
        &self,
        conv_id: ConversationId,
        text: String,
        reply_to: Option<MessageId>,
        mentions: Vec<DeviceId>,
    ) -> BlinkResult<MessageView> {
        let body = MessageBody::Text { text, mentions };
        self.send_body(conv_id, body, reply_to)
    }

    pub fn send_file(&self, conv_id: ConversationId, file_path: &str) -> BlinkResult<MessageView> {
        let path = PathBuf::from(file_path);
        let file = File::open(&path)
            .map_err(|e| BlinkError::InvalidArgument(format!("cannot open file: {e}")))?;
        let (hash, size_bytes, total_chunks) = hash_stream(file, DEFAULT_CHUNK_SIZE)?;
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("file.bin")
            .to_string();
        let file_key = FileChunkCipher::generate_file_key();

        let (managed_path, is_managed) = self.cache_local_blob(&path, &hash);
        self.store.upsert_blob_with_managed(
            &BlobRecord {
                blake3_hash: hash,
                file_name: file_name.clone(),
                size_bytes,
                mime_type: "application/octet-stream".into(),
                local_path: Some(managed_path.to_string_lossy().to_string()),
                received_chunks: total_chunks,
                total_chunks,
            },
            is_managed,
        )?;

        let body = MessageBody::File {
            file_name,
            size_bytes,
            mime_type: "application/octet-stream".into(),
            blake3_hash: hash,
            total_chunks,
            file_key,
        };
        self.send_body(conv_id, body, None)
    }


    pub(crate) fn target_peers_for_conversation(&self, conv_id: ConversationId) -> Vec<DeviceInfo> {
        let self_id = self.identity.device_id();
        let mut member_ids: HashSet<DeviceId> = self
            .store
            .list_conversation_members(conv_id)
            .unwrap_or_default()
            .into_iter()
            .collect();

        if conv_id == self.self_conversation_id() {
            for dev in self.discovered.read().values() {
                if dev.trust_level == TrustLevel::SelfCluster {
                    member_ids.insert(dev.device_id);
                }
            }
        }

        member_ids.remove(&self_id);
        let discovered_map = self.discovered.read();
        let mut targets = Vec::with_capacity(member_ids.len());
        for mid in member_ids {
            if let Some(dev) = discovered_map.get(&mid).cloned() {
                if dev.ed25519_pub != [0u8; 32] {
                    targets.push(dev);
                    continue;
                }
            }
            if let Ok(Some(dev)) = self.store.get_device(mid) {
                if dev.ed25519_pub != [0u8; 32] {
                    targets.push(dev);
                }
            }
        }
        if conv_id == self.self_conversation_id() {
            targets.retain(|dev| dev.trust_level == TrustLevel::SelfCluster);
        }
        targets
    }

    pub(crate) fn encrypt_envelope_for_peer(
        &self,
        msg: &MessageView,
        peer_x25519_pub: &[u8; 32],
    ) -> BlinkResult<EncryptedMessageEnvelope> {
        let plaintext = serde_json::to_vec(msg)
            .map_err(|e| BlinkError::Internal(format!("serialize msg failed: {e}")))?;
        let key = if msg.epoch > 0 {
            self.group_keys
                .key_for_epoch(msg.conv_id, msg.epoch)
                .ok_or_else(|| BlinkError::Crypto("missing group epoch key".into()))?
        } else {
            self.identity.shared_secret(peer_x25519_pub)
        };
        let (nonce, ciphertext) = aead_encrypt(&key, msg.conv_id.as_bytes(), &plaintext)?;
        let sig = self.identity.sign(&ciphertext).to_vec();
        Ok(EncryptedMessageEnvelope {
            msg_id: msg.msg_id,
            conv_id: msg.conv_id,
            sender_id: self.identity.device_id(),
            hlc_ts: msg.hlc_ts,
            epoch: msg.epoch,
            nonce,
            ciphertext,
            signature: sig,
        })
    }

    pub(crate) fn send_body(
        &self,
        conv_id: ConversationId,
        body: MessageBody,
        reply_to_id: Option<MessageId>,
    ) -> BlinkResult<MessageView> {
        let hlc_ts = self.clock.now();
        let epoch = self
            .group_keys
            .current_epoch(conv_id)
            .map(|(e, _)| e)
            .unwrap_or(0);
        let msg = MessageView {
            msg_id: MessageId::new(),
            conv_id,
            sender_id: self.identity.device_id(),
            hlc_ts,
            epoch,
            msg_type: body.msg_type(),
            reply_to_id,
            body,
            state: DeliveryState::Sent,
            edited_at: None,
            deleted_at: None,
            reactions: BTreeMap::new(),
        };

        self.store.insert_outgoing(&msg)?;
        let _ = self
            .events_tx
            .send(BlinkEvent::MessageReceived(msg.clone()));

        let peers = self.target_peers_for_conversation(conv_id);
        let mut shared_group_envelope: Option<EncryptedMessageEnvelope> = None;
        for peer in peers {
            let Some(addr) = self.net.peer_addr(peer.device_id) else {
                continue;
            };
            let envelope = if msg.epoch > 0 {
                if let Some(env) = &shared_group_envelope {
                    env.clone()
                } else {
                    let Ok(env) = self.encrypt_envelope_for_peer(&msg, &[0u8; 32]) else {
                        break;
                    };
                    shared_group_envelope = Some(env.clone());
                    env
                }
            } else {
                let Ok(env) = self.encrypt_envelope_for_peer(&msg, &peer.x25519_pub) else {
                    continue;
                };
                env
            };
            let net = self.net.clone();
            self.runtime.spawn(async move {
                let _ = net.send_message(addr, &envelope).await;
            });
        }

        Ok(msg)
    }

    pub fn mark_read(&self, conv_id: ConversationId, up_to_hlc: HlcTimestamp) -> BlinkResult<()> {
        self.store
            .mark_conversation_read(conv_id, self.identity.device_id(), up_to_hlc)
    }

    pub fn add_reaction(&self, msg_id: MessageId, emoji: String) -> BlinkResult<()> {
        if let Some(conv_id) = self
            .store
            .add_reaction(msg_id, self.identity.device_id(), &emoji)?
        {
            let _ = self.events_tx.send(BlinkEvent::ReactionUpdated {
                conv_id,
                msg_id,
                emoji: emoji.clone(),
                sender_id: self.identity.device_id(),
            });
            let sig_payload =
                reaction_signing_bytes(&conv_id, &msg_id, &emoji, &self.identity.device_id());
            let signature = self.identity.sign(&sig_payload).to_vec();
            let frame = ControlFrame::ReactionAdd {
                conv_id,
                msg_id,
                emoji,
                sender_id: self.identity.device_id(),
                signature,
            };
            self.send_control_to_conversation(conv_id, frame);
        }
        Ok(())
    }

    pub fn recall_message(&self, msg_id: MessageId) -> BlinkResult<()> {
        if let Some(orig_sender) = self.store.get_message_sender(msg_id)? {
            if orig_sender != self.identity.device_id() {
                return Err(BlinkError::PermissionDenied(
                    "only the original sender can recall a message".into(),
                ));
            }
        }
        if let Some(conv_id) = self.store.recall_message(msg_id)? {
            let _ = self
                .events_tx
                .send(BlinkEvent::MessageRecalled { conv_id, msg_id });
            let sig_payload = recall_signing_bytes(&conv_id, &msg_id, &self.identity.device_id());
            let signature = self.identity.sign(&sig_payload).to_vec();
            let frame = ControlFrame::MessageRecall {
                conv_id,
                msg_id,
                sender_id: self.identity.device_id(),
                signature,
            };
            self.send_control_to_conversation(conv_id, frame);
        }
        Ok(())
    }

    /// Forward an existing message (text, downloaded file/image, or clipboard item) to another conversation.
    pub fn forward_message(
        &self,
        msg_id: MessageId,
        target_conv_id: ConversationId,
    ) -> BlinkResult<MessageView> {
        let msg = self
            .store
            .get_message(msg_id)?
            .ok_or_else(|| BlinkError::NotFound("message not found".into()))?;
        match msg.body {
            MessageBody::Text { text, .. } => self.send_text(target_conv_id, text, None, vec![]),
            MessageBody::Image { blake3_hash, .. } | MessageBody::File { blake3_hash, .. } => {
                let path = self
                    .store
                    .find_blob(&blake3_hash)?
                    .and_then(|b| b.local_path)
                    .filter(|p| std::path::Path::new(p).is_file())
                    .ok_or_else(|| {
                        BlinkError::NotFound(
                            "file must be downloaded locally before forwarding".into(),
                        )
                    })?;
                self.send_file(target_conv_id, &path)
            }
            MessageBody::Clipboard {
                content_type,
                preview_text,
                blake3_hash,
                blob_hash,
            } => {
                if content_type == ClipboardContentType::Image {
                    let hash = blob_hash.unwrap_or(blake3_hash);
                    if let Some(path) = self
                        .store
                        .find_blob(&hash)?
                        .and_then(|b| b.local_path)
                        .filter(|p| std::path::Path::new(p).is_file())
                    {
                        return self.send_file(target_conv_id, &path);
                    }
                }
                if preview_text.is_empty() {
                    return Err(BlinkError::InvalidArgument(
                        "cannot forward empty clipboard item".into(),
                    ));
                }
                self.send_text(target_conv_id, preview_text, None, vec![])
            }
            MessageBody::Recalled | MessageBody::System { .. } => Err(BlinkError::InvalidArgument(
                "recalled or system messages cannot be forwarded".into(),
            )),
        }
    }

    /// Broadcast a transient typing indicator to online members of a conversation.
    pub fn send_typing(&self, conv_id: ConversationId, is_typing: bool) -> BlinkResult<()> {
        if conv_id == self.self_conversation_id() {
            return Ok(());
        }
        let frame = ControlFrame::Typing {
            conv_id,
            sender_id: self.identity.device_id(),
            is_typing,
        };
        self.send_control_to_conversation(conv_id, frame);
        Ok(())
    }

    pub(crate) fn send_control_to_conversation(&self, conv_id: ConversationId, frame: ControlFrame) {
        for peer in self.target_peers_for_conversation(conv_id) {
            if let Some(addr) = self.net.peer_addr(peer.device_id) {
                let net = self.net.clone();
                let f = frame.clone();
                self.runtime.spawn(async move {
                    let _ = net.send_control(addr, &f).await;
                });
            }
        }
    }

}
