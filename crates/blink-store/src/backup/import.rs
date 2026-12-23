use crate::backup::import_tables::{
    import_clipboard_tx, import_conversations_tx, import_devices_tx, import_group_keys_tx,
    import_members_tx, import_self_cluster_tx, import_totp_tx,
};
use crate::backup::{
    BackupBlobMeta, BackupCoreTables, BackupImportCounts, BackupMessageBatch,
};
use crate::schema::FTS_SCHEMA_SQL;
use crate::BlinkStore;
use blink_core::{AppRestoreMode, BlinkError, BlinkResult};
use rusqlite::{params, Connection};

impl BlinkStore {
    /// Import core tables in a single SQLite transaction, re-sealing every encrypted
    /// column with this store's storage key.
    pub fn import_backup_core_tables(
        &self,
        tables: &BackupCoreTables,
        mode: AppRestoreMode,
    ) -> BlinkResult<BackupImportCounts> {
        if (!tables.group_keys.is_empty() || !tables.totp_entries.is_empty())
            && !self.is_encrypted()
        {
            return Err(BlinkError::Crypto(
                "restoring group keys or TOTP entries requires encrypted storage".into(),
            ));
        }

        // Pre-seal encrypted payloads outside the SQLite mutex to keep lock hold minimal.
        let sealed_previews: Vec<Option<Vec<u8>>> = tables
            .conversations
            .iter()
            .map(|c| {
                c.last_preview
                    .as_deref()
                    .map(|p| self.seal_bytes(p.as_bytes()))
                    .transpose()
            })
            .collect::<BlinkResult<Vec<_>>>()?;

        let sealed_group_keys: Vec<Vec<u8>> = tables
            .group_keys
            .iter()
            .map(|(cid, epoch, key)| {
                let raw = serde_json::to_vec(&(cid, epoch, key))
                    .map_err(|e| BlinkError::Storage(e.to_string()))?;
                self.seal_bytes(&raw)
            })
            .collect::<BlinkResult<Vec<_>>>()?;

        let sealed_clipboards: Vec<Vec<u8>> = tables
            .clipboard_items
            .iter()
            .map(|item| self.seal_bytes(item.preview_text.as_bytes()))
            .collect::<BlinkResult<Vec<_>>>()?;

        let sealed_totps: Vec<Vec<u8>> = tables
            .totp_entries
            .iter()
            .map(|entry| {
                let raw = serde_json::to_vec(&entry.payload)
                    .map_err(|e| BlinkError::Storage(e.to_string()))?;
                self.seal_bytes(&raw)
            })
            .collect::<BlinkResult<Vec<_>>>()?;

        let mut counts = BackupImportCounts::default();
        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;

        counts.devices_imported = import_devices_tx(&tx, tables, mode)?;
        counts.conversations_imported =
            import_conversations_tx(&tx, tables, &sealed_previews, mode)?;
        import_members_tx(&tx, tables)?;
        counts.group_keys_imported = import_group_keys_tx(&tx, tables, &sealed_group_keys, mode)?;
        counts.clipboard_items_imported =
            import_clipboard_tx(&tx, tables, &sealed_clipboards, mode)?;
        counts.totp_entries_imported = import_totp_tx(&tx, tables, &sealed_totps, mode)?;

        // Never merge a foreign identity's self-cluster roster into the current identity.
        if mode == AppRestoreMode::ReplaceIdentity {
            import_self_cluster_tx(&tx, tables)?;
        }

        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(counts)
    }

    /// Import a batch of messages and their reactions in a single SQLite transaction,
    /// re-sealing `body_blob` with this store's storage key.
    ///
    /// Call `rebuild_fts_index()` once after all batches have been imported.
    pub fn import_backup_message_batch(
        &self,
        batch: &BackupMessageBatch,
        _mode: AppRestoreMode,
    ) -> BlinkResult<u64> {
        if batch.messages.is_empty() {
            return Ok(0);
        }
        let sealed_bodies: Vec<(Vec<u8>, Option<[u8; 32]>)> = batch
            .messages
            .iter()
            .map(|msg| {
                let plain = serde_json::to_vec(&msg.body)
                    .map_err(|e| BlinkError::Storage(e.to_string()))?;
                let sealed = self.seal_bytes(&plain)?;
                let blob_hash = if msg.deleted_at.is_none() {
                    msg.body.referenced_blob_hash()
                } else {
                    None
                };
                Ok((sealed, blob_hash))
            })
            .collect::<BlinkResult<Vec<_>>>()?;

        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut imported = 0u64;
        {
            let mut msg_stmt = tx
                .prepare_cached(
                    "INSERT OR IGNORE INTO messages (
                        msg_id, conv_id, sender_id, hlc_ts, epoch, msg_type, reply_to_id,
                        body_blob, blob_hash, state, edited_at, deleted_at
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                )
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            let mut react_stmt = tx
                .prepare_cached(
                    "INSERT OR IGNORE INTO message_reactions (msg_id, device_id, emoji)
                     VALUES (?1, ?2, ?3)",
                )
                .map_err(|e| BlinkError::Storage(e.to_string()))?;

            for (msg, (sealed_body, blob_hash)) in batch.messages.iter().zip(sealed_bodies.iter()) {
                let reply_bytes = msg.reply_to_id.map(|r| r.0);
                let changed = msg_stmt
                    .execute(params![
                        msg.msg_id.as_bytes().as_slice(),
                        msg.conv_id.as_bytes().as_slice(),
                        msg.sender_id.as_bytes().as_slice(),
                        msg.hlc_ts.as_u64() as i64,
                        msg.epoch as i64,
                        msg.msg_type as i64,
                        reply_bytes.as_ref().map(|r| r.as_slice()),
                        sealed_body,
                        blob_hash.as_ref().map(|h| h.as_slice()),
                        msg.state as i64,
                        msg.edited_at.map(|v| v as i64),
                        msg.deleted_at.map(|v| v as i64),
                    ])
                    .map_err(|e| BlinkError::Storage(e.to_string()))?;
                if changed > 0 {
                    imported += 1;
                }
                for (emoji, reactors) in &msg.reactions {
                    for did in reactors {
                        react_stmt
                            .execute(params![
                                msg.msg_id.as_bytes().as_slice(),
                                did.as_bytes().as_slice(),
                                emoji,
                            ])
                            .map_err(|e| BlinkError::Storage(e.to_string()))?;
                    }
                }
            }
        }
        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(imported)
    }

    /// Import blob metadata rows along with optional newly restored local file paths.
    pub fn import_backup_blob_meta(
        &self,
        entries: &[(BackupBlobMeta, Option<String>)],
        mode: AppRestoreMode,
    ) -> BlinkResult<u64> {
        if entries.is_empty() {
            return Ok(0);
        }
        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut imported = 0u64;
        {
            let sql = match mode {
                AppRestoreMode::ReplaceIdentity => {
                    "INSERT INTO blobs (
                        blake3_hash, file_name, size_bytes, mime_type, local_path,
                        received_chunks, total_chunks, last_accessed_at, is_managed
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                     ON CONFLICT(blake3_hash) DO UPDATE SET
                        file_name = excluded.file_name,
                        size_bytes = excluded.size_bytes,
                        mime_type = excluded.mime_type,
                        local_path = COALESCE(excluded.local_path, blobs.local_path),
                        received_chunks = CASE WHEN excluded.local_path IS NOT NULL THEN 1 ELSE blobs.received_chunks END,
                        total_chunks = 1,
                        last_accessed_at = MAX(blobs.last_accessed_at, excluded.last_accessed_at),
                        is_managed = excluded.is_managed"
                }
                AppRestoreMode::MergeIntoCurrent => {
                    "INSERT INTO blobs (
                        blake3_hash, file_name, size_bytes, mime_type, local_path,
                        received_chunks, total_chunks, last_accessed_at, is_managed
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                     ON CONFLICT(blake3_hash) DO UPDATE SET
                        local_path = COALESCE(blobs.local_path, excluded.local_path),
                        received_chunks = CASE WHEN blobs.local_path IS NULL AND excluded.local_path IS NOT NULL
                                               THEN 1 ELSE blobs.received_chunks END,
                        last_accessed_at = MAX(blobs.last_accessed_at, excluded.last_accessed_at)"
                }
            };
            let mut stmt = tx
                .prepare(sql)
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            for (meta, restored_path) in entries {
                let has_file = restored_path.is_some();
                let is_managed = if has_file { true } else { meta.is_managed };
                let changed = stmt
                    .execute(params![
                        meta.blake3_hash.as_slice(),
                        meta.file_name,
                        meta.size_bytes as i64,
                        meta.mime_type,
                        restored_path,
                        if has_file { 1i64 } else { 0i64 },
                        1i64,
                        meta.last_accessed_at as i64,
                        i64::from(is_managed),
                    ])
                    .map_err(|e| BlinkError::Storage(e.to_string()))?;
                if changed > 0 {
                    imported += 1;
                }
            }
        }
        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(imported)
    }

    /// Rebuild the in-memory FTS5 search index from the current `messages` table.
    ///
    /// Acquires `conn`, builds a fresh in-memory FTS5 connection, releases `conn`,
    /// then swaps into `self.fts` to preserve lock ordering.
    pub fn rebuild_fts_index(&self) -> BlinkResult<()> {
        let mut fresh = Connection::open_in_memory()
            .map_err(|e| BlinkError::Storage(format!("in-memory fts5 open failed: {e}")))?;
        fresh
            .execute_batch(FTS_SCHEMA_SQL)
            .map_err(|e| BlinkError::Storage(format!("in-memory fts5 schema failed: {e}")))?;
        {
            let conn = self.conn.lock();
            Self::hydrate_fts_from_conn(&conn, &mut fresh, self.storage_cipher.as_deref())?;
        }
        let (lock, cvar) = &*self.fts;
        let mut state = lock.lock();
        state.conn = fresh;
        state.pending.clear();
        state.ready = true;
        cvar.notify_all();
        Ok(())
    }

    /// Flush and truncate the SQLite WAL file so the DB file is self-contained on disk.
    pub fn checkpoint_wal_truncate(&self) -> BlinkResult<()> {
        let conn = self.conn.lock();
        conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .map_err(|e| BlinkError::Storage(format!("wal checkpoint failed: {e}")))
    }
}
