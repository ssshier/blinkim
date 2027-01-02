use blink_clipboard::{prepare_clipboard_payload, PreparedClipboard};
use crate::BlinkClient;
use blink_core::{
    BlinkError, BlinkEvent, BlinkResult, BlobRecord, ClipboardContentType, ConversationId, MessageBody, MessageView,
    CLIPBOARD_PREVIEW_MAX_BYTES, DEFAULT_CHUNK_SIZE,
};
use blink_crypto::FileChunkCipher;

impl BlinkClient {
    pub fn read_clipboard_html(&self) -> Option<String> {
        self.adapters.read_clipboard_html()
    }

    pub fn push_clipboard(&self, conv_id: ConversationId) -> BlinkResult<MessageView> {
        let (content_type, preview_text, raw_bytes, mime_type) = match self.adapters.read_clipboard_text() {
            Ok(text) if !text.trim().is_empty() => {
                let html = self.adapters.read_clipboard_html();
                let resolved = blink_core::resolve_rich_clipboard_text(html.as_deref(), &text);
                (
                    ClipboardContentType::Text,
                    Self::clipboard_text_preview(&resolved),
                    resolved.into_bytes(),
                    "text/plain",
                )
            }
            _ => match self.adapters.read_clipboard_image_png() {
                Ok(png) if !png.is_empty() => (
                    ClipboardContentType::Image,
                    format!("[Image {} KB]", png.len().div_ceil(1024)),
                    png,
                    "image/png",
                ),
                _ => return Err(BlinkError::Clipboard("clipboard is empty".into())),
            },
        };

        let raw_hash = *blake3::hash(&raw_bytes).as_bytes();
        let raw_len = raw_bytes.len() as u64;
        let total_chunks = raw_bytes.len().max(1).div_ceil(DEFAULT_CHUNK_SIZE) as u32;
        if content_type == ClipboardContentType::Image
            || raw_len > blink_core::CLIPBOARD_PREVIEW_MAX_BYTES as u64
        {
            let cached_path = self.cache_clipboard_bytes(&raw_hash, &raw_bytes)?;
            let ext = if content_type == ClipboardContentType::Image { "png" } else { "txt" };
            let file_name = format!("clipboard-{}.{ext}", hex::encode(&raw_hash[..4]));
            self.store.upsert_blob_with_managed(
                &BlobRecord {
                    blake3_hash: raw_hash,
                    file_name,
                    size_bytes: raw_len,
                    mime_type: mime_type.into(),
                    local_path: Some(cached_path.to_string_lossy().to_string()),
                    received_chunks: total_chunks,
                    total_chunks,
                },
                true,
            )?;
        }

        let prepared = prepare_clipboard_payload(
            self.identity.device_id(),
            content_type,
            preview_text,
            raw_bytes,
        );
        match prepared {
            PreparedClipboard::Inline { record, .. } => {
                self.store.insert_clipboard_item(&record)?;
                let _ = self
                    .events_tx
                    .send(BlinkEvent::ClipboardSynced(record.clone()));
                let body = MessageBody::Clipboard {
                    content_type: record.content_type,
                    preview_text: record.preview_text,
                    blake3_hash: record.blake3_hash,
                    blob_hash: record.blob_hash,
                };
                self.send_body(conv_id, body, None)
            }
            PreparedClipboard::DowngradedToFileCard {
                blake3_hash,
                size_bytes,
                suggested_name,
            } => {
                let body = MessageBody::File {
                    file_name: suggested_name,
                    size_bytes,
                    mime_type: mime_type.into(),
                    blake3_hash,
                    total_chunks,
                    file_key: FileChunkCipher::generate_file_key(),
                };
                self.send_body(conv_id, body, None)
            }
        }
    }

        /// Returns the full UTF-8 text from a cached managed clipboard blob if present locally.
    pub fn read_clipboard_full_text(&self, blake3_hash: &[u8; 32]) -> BlinkResult<Option<String>> {
        let Some(blob) = self.store.find_blob(blake3_hash)? else {
            return Ok(None);
        };
        let Some(path) = blob.local_path else {
            return Ok(None);
        };
        if blob.total_chunks > 0 && blob.received_chunks < blob.total_chunks {
            return Ok(None);
        }
        let bytes = std::fs::read(path).map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(String::from_utf8(bytes).ok())
    }

    #[cfg(test)]
    pub(crate) const CLIPBOARD_PREVIEW_MAX_BYTES: usize = CLIPBOARD_PREVIEW_MAX_BYTES;

    pub(crate) fn clipboard_text_preview(text: &str) -> String {
    if text.len() <= CLIPBOARD_PREVIEW_MAX_BYTES {
        return text.to_string();
    }
    let mut end = CLIPBOARD_PREVIEW_MAX_BYTES;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_string()
}
}

#[cfg(test)]
mod tests {
    use crate::{BlinkClient, BlinkConfig, MemoryAdapters};
    use std::sync::Arc;

    #[test]
    fn push_clipboard_converts_rich_html_to_markdown() {
        let adapters = Arc::new(MemoryAdapters::default());
        adapters.set_clipboard_rich(
            "<h2>Checklist</h2><ul><li>Run <code>cargo test</code></li><li><strong>Ship</strong></li></ul>",
            "Checklist\nRun cargo test\nShip",
        );
        let client = BlinkClient::start(
            BlinkConfig {
                data_dir: ":memory:".into(),
                enable_lan_discovery: false,
                ..Default::default()
            },
            adapters,
        )
        .expect("start client");
        let conv_id = client.self_conversation_id();
        let msg = client.push_clipboard(conv_id).expect("push clipboard");
        let text = msg.body.plain_text();
        assert!(text.contains("## Checklist"), "got:\n{text}");
        assert!(text.contains("- Run `cargo test`"), "got:\n{text}");
        assert!(text.contains("- **Ship**"), "got:\n{text}");
        client.shutdown();
    }
}
