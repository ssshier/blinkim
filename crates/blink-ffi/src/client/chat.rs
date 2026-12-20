use super::FfiBlinkClient;
use crate::enums::FfiBlinkError;
use crate::mappers::{
    collect_msg_blob_hashes, map_blob, map_blob_gc_report, map_blob_stats, map_clip, map_conv,
    map_msg, map_msg_with_blobs, parse_hash_32,
};
use crate::records::{
    FfiBlobGcReport, FfiBlobRecord, FfiBlobStorageStats, FfiClipboardItemRecord,
    FfiConversationSummary, FfiMessageView, FfiSearchHit,
};
use blink_core::{ConversationId, DeviceId, HlcTimestamp, MessageId};
use std::collections::HashMap;
use std::path::PathBuf;

#[uniffi::export]
impl FfiBlinkClient {
    pub fn open_direct_chat(
        &self,
        peer_device_id: Vec<u8>,
    ) -> Result<FfiConversationSummary, FfiBlinkError> {
        let c = self
            .inner
            .open_direct_chat(DeviceId::from_slice(&peer_device_id)?)?;
        Ok(map_conv(&c))
    }

    pub fn delete_conversation(&self, conv_id: Vec<u8>) -> Result<(), FfiBlinkError> {
        self.inner
            .delete_conversation(ConversationId::from_slice(&conv_id)?)?;
        Ok(())
    }

    pub fn set_conversation_pinned(
        &self,
        conv_id: Vec<u8>,
        pinned: bool,
    ) -> Result<FfiConversationSummary, FfiBlinkError> {
        let c = self
            .inner
            .set_conversation_pinned(ConversationId::from_slice(&conv_id)?, pinned)?;
        Ok(map_conv(&c))
    }

    pub fn request_sync(&self, peer_id: Vec<u8>, conv_id: Vec<u8>) -> Result<(), FfiBlinkError> {
        self.inner.request_sync(
            DeviceId::from_slice(&peer_id)?,
            ConversationId::from_slice(&conv_id)?,
        )?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn request_file_download(
        &self,
        peer_id: Vec<u8>,
        blake3_hash: Vec<u8>,
        file_name: String,
        size_bytes: u64,
        total_chunks: u32,
        file_key: Vec<u8>,
        dest_dir: String,
    ) -> Result<String, FfiBlinkError> {
        let hash = parse_hash_32(blake3_hash, "blake3_hash")?;
        let key = parse_hash_32(file_key, "file_key")?;
        let dest = self.inner.request_file_download(
            DeviceId::from_slice(&peer_id)?,
            hash,
            file_name,
            size_bytes,
            total_chunks,
            key,
            PathBuf::from(dest_dir),
        )?;
        Ok(dest.to_string_lossy().to_string())
    }

    pub fn list_conversations(&self) -> Result<Vec<FfiConversationSummary>, FfiBlinkError> {
        Ok(self
            .inner
            .list_conversations()?
            .iter()
            .map(map_conv)
            .collect())
    }

    pub fn list_conversation_members(
        &self,
        conv_id: Vec<u8>,
    ) -> Result<Vec<Vec<u8>>, FfiBlinkError> {
        Ok(self
            .inner
            .list_conversation_members(ConversationId::from_slice(&conv_id)?)?
            .into_iter()
            .map(|d| d.as_bytes().to_vec())
            .collect())
    }

    pub fn list_messages(
        &self,
        conv_id: Vec<u8>,
        before_hlc: Option<u64>,
        limit: u32,
    ) -> Result<Vec<FfiMessageView>, FfiBlinkError> {
        let msgs = self.inner.list_messages(
            ConversationId::from_slice(&conv_id)?,
            before_hlc.map(HlcTimestamp),
            limit,
        )?;
        let mut hashes = Vec::new();
        for m in &msgs {
            collect_msg_blob_hashes(&m.body, &mut hashes);
        }
        hashes.sort_unstable();
        hashes.dedup();
        let blobs: HashMap<[u8; 32], FfiBlobRecord> = if hashes.is_empty() {
            HashMap::new()
        } else {
            self.inner
                .find_blobs_batch(&hashes)
                .unwrap_or_default()
                .into_iter()
                .map(|(h, b)| (h, map_blob(&b)))
                .collect()
        };
        Ok(msgs
            .iter()
            .map(|m| map_msg_with_blobs(m, &blobs))
            .collect())
    }

    pub fn request_message_download(&self, msg_id: Vec<u8>) -> Result<(), FfiBlinkError> {
        self.inner.request_message_download(
            MessageId::from_slice(&msg_id)?,
            self.inner.downloads_dir(),
        )?;
        Ok(())
    }

    pub fn find_blob(&self, hash: Vec<u8>) -> Result<Option<FfiBlobRecord>, FfiBlinkError> {
        let hash = parse_hash_32(hash, "blake3_hash")?;
        Ok(self.inner.find_blob(&hash)?.as_ref().map(map_blob))
    }

    pub fn read_clipboard_full_text(&self, hash: Vec<u8>) -> Result<Option<String>, FfiBlinkError> {
        let hash = parse_hash_32(hash, "blake3_hash")?;
        Ok(self.inner.read_clipboard_full_text(&hash)?)
    }

    pub fn list_blobs(&self, limit: u32) -> Result<Vec<FfiBlobRecord>, FfiBlinkError> {
        Ok(self.inner.list_blobs(limit)?.iter().map(map_blob).collect())
    }

    pub fn cancel_download(
        &self,
        blake3_hash: Vec<u8>,
        keep_partial: bool,
    ) -> Result<bool, FfiBlinkError> {
        let hash = parse_hash_32(blake3_hash, "blake3_hash")?;
        Ok(self.inner.cancel_download(hash, keep_partial)?)
    }

    pub fn run_blob_gc(
        &self,
        max_managed_bytes: u64,
        min_orphan_age_secs: u64,
    ) -> Result<FfiBlobGcReport, FfiBlinkError> {
        Ok(map_blob_gc_report(
            self.inner
                .run_blob_gc(max_managed_bytes, min_orphan_age_secs)?,
        ))
    }

    pub fn blob_storage_stats(&self) -> Result<FfiBlobStorageStats, FfiBlinkError> {
        Ok(map_blob_stats(self.inner.blob_storage_stats()?))
    }

    pub fn list_clipboard_items(
        &self,
        limit: u32,
    ) -> Result<Vec<FfiClipboardItemRecord>, FfiBlinkError> {
        Ok(self
            .inner
            .list_clipboard_items(limit)?
            .iter()
            .map(map_clip)
            .collect())
    }

    pub fn write_clipboard_text(&self, text: String) -> Result<(), FfiBlinkError> {
        self.inner.write_clipboard_text(&text)?;
        Ok(())
    }

    pub fn suppress_clipboard_sync_text(&self, text: String) {
        self.inner.suppress_clipboard_sync_text(&text);
    }

    pub fn search_messages(
        &self,
        query: String,
        limit: u32,
    ) -> Result<Vec<FfiSearchHit>, FfiBlinkError> {
        Ok(self
            .inner
            .search_messages(&query, limit)?
            .into_iter()
            .map(|h| FfiSearchHit {
                msg_id: h.msg_id.as_bytes().to_vec(),
                conv_id: h.conv_id.as_bytes().to_vec(),
                snippet: h.snippet,
                hlc_ts: h.hlc_ts.as_u64(),
            })
            .collect())
    }

    pub fn send_text(
        &self,
        conv_id: Vec<u8>,
        text: String,
        reply_to: Option<Vec<u8>>,
        mentions: Vec<Vec<u8>>,
    ) -> Result<FfiMessageView, FfiBlinkError> {
        let reply = reply_to.map(|b| MessageId::from_slice(&b)).transpose()?;
        let mut mention_ids = Vec::with_capacity(mentions.len());
        for m in mentions {
            mention_ids.push(DeviceId::from_slice(&m)?);
        }
        let msg = self.inner.send_text(
            ConversationId::from_slice(&conv_id)?,
            text,
            reply,
            mention_ids,
        )?;
        Ok(map_msg(&msg, &self.inner))
    }

    pub fn send_file(
        &self,
        conv_id: Vec<u8>,
        file_path: String,
    ) -> Result<FfiMessageView, FfiBlinkError> {
        let msg = self
            .inner
            .send_file(ConversationId::from_slice(&conv_id)?, &file_path)?;
        Ok(map_msg(&msg, &self.inner))
    }

    pub fn push_clipboard(&self, conv_id: Vec<u8>) -> Result<FfiMessageView, FfiBlinkError> {
        let msg = self
            .inner
            .push_clipboard(ConversationId::from_slice(&conv_id)?)?;
        Ok(map_msg(&msg, &self.inner))
    }

    pub fn mark_read(&self, conv_id: Vec<u8>, up_to_hlc: u64) -> Result<(), FfiBlinkError> {
        self.inner.mark_read(
            ConversationId::from_slice(&conv_id)?,
            HlcTimestamp(up_to_hlc),
        )?;
        Ok(())
    }

    pub fn add_reaction(&self, msg_id: Vec<u8>, emoji: String) -> Result<(), FfiBlinkError> {
        self.inner
            .add_reaction(MessageId::from_slice(&msg_id)?, emoji)?;
        Ok(())
    }

    pub fn recall_message(&self, msg_id: Vec<u8>) -> Result<(), FfiBlinkError> {
        self.inner.recall_message(MessageId::from_slice(&msg_id)?)?;
        Ok(())
    }

    pub fn forward_message(
        &self,
        msg_id: Vec<u8>,
        target_conv_id: Vec<u8>,
    ) -> Result<FfiMessageView, FfiBlinkError> {
        let msg = self.inner.forward_message(
            MessageId::from_slice(&msg_id)?,
            ConversationId::from_slice(&target_conv_id)?,
        )?;
        Ok(map_msg(&msg, &self.inner))
    }

    pub fn send_typing(&self, conv_id: Vec<u8>, is_typing: bool) -> Result<(), FfiBlinkError> {
        self.inner
            .send_typing(ConversationId::from_slice(&conv_id)?, is_typing)?;
        Ok(())
    }
}
