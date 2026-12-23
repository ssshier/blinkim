use crate::backup::{
    BackupBlobMeta, BackupConversationMember, BackupCoreTables, BackupMessageBatch,
    ExportedBlobEntry,
};
use crate::crypto_seal::open_text_opt_with_cipher;
use crate::BlinkStore;
use blink_core::{
    BlinkError, BlinkResult, ConversationId, ConversationSummary, ConversationType, DeviceId,
    HlcTimestamp, MemberRole, MessageView,
};
use rusqlite::params;

impl BlinkStore {
    /// Export all core tables as a logical, plaintext snapshot ready for `BLINKBK2` framing.
    ///
    /// Note: `pending_deliveries` and `pending_group_keys` are transient outbox queues
    /// and are intentionally excluded.
    pub fn export_backup_core_tables(&self) -> BlinkResult<BackupCoreTables> {
        let devices = self.list_devices()?;
        let group_keys = self.load_group_keys()?;
        let totp_entries = if self.is_encrypted() {
            self.list_totp_entries(true)?
        } else {
            Vec::new()
        };
        let self_cluster_roster = self.list_self_cluster_roster()?;
        let clipboard_items = self.list_clipboard_items(u32::MAX)?;

        let conn = self.conn.lock();

        let local_device_names = {
            let mut stmt = conn
                .prepare("SELECT device_id, name FROM local_device_names ORDER BY device_id ASC")
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| {
                    let did_b: Vec<u8> = r.get(0)?;
                    let name: String = r.get(1)?;
                    Ok((did_b, name))
                })
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            let mut out = Vec::new();
            for row in rows {
                let (did_b, name) = row.map_err(|e| BlinkError::Storage(e.to_string()))?;
                let did = DeviceId::from_slice(&did_b)
                    .map_err(|_| BlinkError::Storage("invalid local_device_names id".into()))?;
                out.push((did, name));
            }
            out
        };

        let conversations = {
            let mut stmt = conn
                .prepare(
                    "SELECT conv_id, conv_type, title, current_epoch, pinned, muted,
                            unread_count, last_msg_hlc, updated_at, last_preview
                     FROM conversations
                     ORDER BY conv_id ASC",
                )
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| {
                    let cid_b: Vec<u8> = r.get(0)?;
                    let preview_blob: Option<Vec<u8>> = r.get(9)?;
                    let last_preview = preview_blob.as_deref().and_then(|b| {
                        open_text_opt_with_cipher(self.storage_cipher.as_deref(), b)
                    });
                    Ok(ConversationSummary {
                        conv_id: ConversationId::from_slice(&cid_b)
                            .unwrap_or(ConversationId([0u8; 32])),
                        conv_type: ConversationType::from_i64(r.get(1)?),
                        title: r.get(2)?,
                        current_epoch: r.get::<_, i64>(3)? as u64,
                        pinned: r.get::<_, i64>(4)? != 0,
                        muted: r.get::<_, i64>(5)? != 0,
                        unread_count: r.get::<_, i64>(6)? as u32,
                        last_msg_hlc: HlcTimestamp(r.get::<_, i64>(7)? as u64),
                        last_preview,
                        updated_at: r.get::<_, i64>(8)? as u64,
                    })
                })
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row.map_err(|e| BlinkError::Storage(e.to_string()))?);
            }
            out
        };

        let conversation_members = {
            let mut stmt = conn
                .prepare(
                    "SELECT conv_id, device_id, role, last_read_hlc, joined_epoch
                     FROM conversation_members
                     ORDER BY conv_id ASC, device_id ASC",
                )
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| {
                    let cid_b: Vec<u8> = r.get(0)?;
                    let did_b: Vec<u8> = r.get(1)?;
                    Ok(BackupConversationMember {
                        conv_id: ConversationId::from_slice(&cid_b)
                            .unwrap_or(ConversationId([0u8; 32])),
                        device_id: DeviceId::from_slice(&did_b).unwrap_or(DeviceId([0u8; 32])),
                        role: MemberRole::from_i64(r.get(2)?),
                        last_read_hlc: HlcTimestamp(r.get::<_, i64>(3)? as u64),
                        joined_epoch: r.get::<_, i64>(4)? as u64,
                    })
                })
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row.map_err(|e| BlinkError::Storage(e.to_string()))?);
            }
            out
        };

        Ok(BackupCoreTables {
            devices,
            local_device_names,
            conversations,
            conversation_members,
            group_keys,
            clipboard_items,
            totp_entries,
            self_cluster_roster,
        })
    }

    /// Export a page of messages using deterministic `rowid` keyset pagination.
    ///
    /// Pass `after_rowid = 0` for the first page. Returns `(batch, next_cursor)` where
    /// `next_cursor` is `Some(last_rowid)` while more pages may exist, or `None` once done.
    pub fn export_backup_messages_page(
        &self,
        after_rowid: i64,
        limit: u32,
    ) -> BlinkResult<(BackupMessageBatch, Option<i64>)> {
        if limit == 0 {
            return Ok((BackupMessageBatch::default(), None));
        }
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare_cached(
                "SELECT msg_id, conv_id, sender_id, hlc_ts, epoch, msg_type, reply_to_id,
                        body_blob, state, edited_at, deleted_at, rowid
                 FROM messages
                 WHERE rowid > ?1
                 ORDER BY rowid ASC
                 LIMIT ?2",
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map(params![after_rowid, i64::from(limit)], |row| {
                let msg = self.decode_message(row)?;
                let rowid: i64 = row.get(11)?;
                Ok((msg, rowid))
            })
            .map_err(|e| BlinkError::Storage(e.to_string()))?;

        let mut messages: Vec<MessageView> = Vec::new();
        let mut last_rowid = after_rowid;
        for row in rows {
            let (msg, rowid) = row.map_err(|e| BlinkError::Storage(e.to_string()))?;
            messages.push(msg);
            last_rowid = rowid;
        }
        Self::attach_reactions_batch_locked(&conn, &mut messages)?;
        let next_cursor = if messages.len() == limit as usize {
            Some(last_rowid)
        } else {
            None
        };
        Ok((BackupMessageBatch { messages }, next_cursor))
    }

    /// Export all tracked blob metadata along with current local disk paths for streaming.
    pub fn export_backup_blobs(&self) -> BlinkResult<Vec<ExportedBlobEntry>> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare(
                "SELECT blake3_hash, file_name, size_bytes, mime_type, local_path,
                        last_accessed_at, is_managed
                 FROM blobs
                 ORDER BY rowid ASC",
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| {
                let h: Vec<u8> = r.get(0)?;
                let meta = BackupBlobMeta {
                    blake3_hash: h.try_into().unwrap_or([0u8; 32]),
                    file_name: r.get(1)?,
                    size_bytes: r.get::<_, i64>(2)? as u64,
                    mime_type: r.get(3)?,
                    last_accessed_at: r.get::<_, i64>(5)? as u64,
                    is_managed: r.get::<_, i64>(6)? != 0,
                    included_in_backup: false,
                };
                let local_path: Option<String> = r.get(4)?;
                Ok(ExportedBlobEntry { meta, local_path })
            })
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| BlinkError::Storage(e.to_string()))?);
        }
        Ok(out)
    }
}
