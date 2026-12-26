use crate::crypto_seal::{is_sealed_blob, open_bytes_with_cipher, open_text_opt_with_cipher};
use crate::fts::FtsPendingOp;
use crate::BlinkStore;
use blink_core::{
    BlinkError, BlinkResult, ConversationId, ConversationSummary, ConversationType, DeviceId,
    HlcTimestamp, MemberRole, MAX_RETAINED_GROUP_EPOCHS,
};
use chacha20poly1305::ChaCha20Poly1305;
use rusqlite::{params, OptionalExtension};

impl BlinkStore {
    pub fn save_group_key(
        &self,
        id: ConversationId,
        epoch: u64,
        key: &[u8; 32],
    ) -> BlinkResult<()> {
        if !self.is_encrypted() {
            return Err(BlinkError::Crypto(
                "group keys require encrypted storage".into(),
            ));
        }
        let data = serde_json::to_vec(&(id, epoch, key))
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let sealed = self.seal_bytes(&data)?;
        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.execute(
            "INSERT INTO group_keys (conv_id, epoch, sealed_key) VALUES (?1, ?2, ?3)
             ON CONFLICT(conv_id, epoch) DO UPDATE SET sealed_key=excluded.sealed_key",
            params![id.as_bytes().as_slice(), epoch, sealed],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.execute(
            "DELETE FROM group_keys
             WHERE conv_id = ?1
               AND epoch NOT IN (
                   SELECT epoch FROM group_keys
                   WHERE conv_id = ?1
                   ORDER BY epoch DESC
                   LIMIT ?2
               )",
            params![id.as_bytes().as_slice(), MAX_RETAINED_GROUP_EPOCHS as i64],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn delete_group_key(&self, id: ConversationId) -> BlinkResult<()> {
        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.execute(
            "DELETE FROM group_keys WHERE conv_id = ?1",
            params![id.as_bytes().as_slice()],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.execute(
            "DELETE FROM pending_group_keys WHERE conv_id = ?1",
            params![id.as_bytes().as_slice()],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn load_group_keys(&self) -> BlinkResult<Vec<(ConversationId, u64, [u8; 32])>> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare("SELECT conv_id, epoch, sealed_key FROM group_keys ORDER BY conv_id ASC, epoch ASC")
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, Vec<u8>>(0)?,
                    row.get::<_, u64>(1)?,
                    row.get::<_, Vec<u8>>(2)?,
                ))
            })
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut keys = Vec::new();
        for row in rows {
            let (id, epoch, sealed) = row.map_err(|e| BlinkError::Storage(e.to_string()))?;
            if !is_sealed_blob(&sealed) {
                return Err(BlinkError::Crypto("unsealed group key".into()));
            }
            let plain = open_bytes_with_cipher(self.storage_cipher.as_deref(), &sealed)
                .ok_or_else(|| BlinkError::Crypto("cannot decrypt group key".into()))?;
            let record: (ConversationId, u64, [u8; 32]) = serde_json::from_slice(&plain)
                .map_err(|_| BlinkError::Crypto("cannot decrypt group key".into()))?;
            if record.0.as_bytes().as_slice() != id || record.1 != epoch {
                return Err(BlinkError::Crypto("group key metadata mismatch".into()));
            }
            keys.push(record);
        }
        Ok(keys)
    }


    pub fn upsert_conversation(&self, conv: &ConversationSummary) -> BlinkResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO conversations (conv_id, conv_type, title, current_epoch, pinned, muted, unread_count, last_msg_hlc, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(conv_id) DO UPDATE SET
                title = excluded.title,
                current_epoch = MAX(conversations.current_epoch, excluded.current_epoch),
                pinned = CASE WHEN conversations.conv_type = 2 THEN 1 ELSE conversations.pinned END,
                muted = conversations.muted,
                updated_at = excluded.updated_at",
            params![
                conv.conv_id.as_bytes().as_slice(),
                conv.conv_type as i64,
                conv.title,
                conv.current_epoch as i64,
                i64::from(conv.pinned || conv.conv_type == ConversationType::SelfCluster),
                i64::from(conv.muted),
                conv.unread_count as i64,
                conv.last_msg_hlc.as_u64() as i64,
                conv.updated_at as i64,
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn add_conversation_member(
        &self,
        conv_id: ConversationId,
        device_id: DeviceId,
        role: MemberRole,
        joined_epoch: u64,
    ) -> BlinkResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT OR IGNORE INTO conversation_members (conv_id, device_id, role, last_read_hlc, joined_epoch)
             VALUES (?1, ?2, ?3, 0, ?4)",
            params![
                conv_id.as_bytes().as_slice(),
                device_id.as_bytes().as_slice(),
                role as i64,
                joined_epoch as i64,
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn remove_conversation_member(
        &self,
        conv_id: ConversationId,
        device_id: DeviceId,
    ) -> BlinkResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "DELETE FROM conversation_members WHERE conv_id = ?1 AND device_id = ?2",
            params![
                conv_id.as_bytes().as_slice(),
                device_id.as_bytes().as_slice()
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn get_member_role(
        &self,
        conv_id: ConversationId,
        device_id: DeviceId,
    ) -> BlinkResult<Option<i64>> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare("SELECT role FROM conversation_members WHERE conv_id = ?1 AND device_id = ?2")
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut rows = stmt
            .query(params![
                conv_id.as_bytes().as_slice(),
                device_id.as_bytes().as_slice()
            ])
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        if let Some(row) = rows
            .next()
            .map_err(|e| BlinkError::Storage(e.to_string()))?
        {
            Ok(Some(
                row.get(0).map_err(|e| BlinkError::Storage(e.to_string()))?,
            ))
        } else {
            Ok(None)
        }
    }

    pub fn set_conversation_pinned(
        &self,
        conv_id: ConversationId,
        pinned: bool,
    ) -> BlinkResult<bool> {
        let conn = self.conn.lock();
        let changed = conn
            .execute(
                "UPDATE conversations SET pinned = ?1 WHERE conv_id = ?2",
                params![i64::from(pinned), conv_id.as_bytes().as_slice()],
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(changed > 0)
    }

    pub fn delete_conversation(&self, conv_id: ConversationId) -> BlinkResult<()> {
        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let cid = conv_id.as_bytes().as_slice();
        tx.execute(
            "DELETE FROM message_reactions WHERE msg_id IN (SELECT msg_id FROM messages WHERE conv_id = ?1)",
            params![cid],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.execute("DELETE FROM messages WHERE conv_id = ?1", params![cid])
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.execute(
            "DELETE FROM conversation_members WHERE conv_id = ?1",
            params![cid],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.execute("DELETE FROM conversations WHERE conv_id = ?1", params![cid])
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        drop(conn);
        self.enqueue_or_apply_fts(FtsPendingOp::DeleteConv(conv_id.0));
        Ok(())
    }

    fn decode_conversation_summary(
        storage_cipher: Option<&ChaCha20Poly1305>,
        row: &rusqlite::Row<'_>,
    ) -> rusqlite::Result<ConversationSummary> {
        let cid_b: Vec<u8> = row.get(0)?;
        let last_preview_blob: Option<Vec<u8>> = row.get(9)?;
        let preview = last_preview_blob
            .as_deref()
            .and_then(|b| open_text_opt_with_cipher(storage_cipher, b));
        Ok(ConversationSummary {
            conv_id: ConversationId::from_slice(&cid_b).unwrap_or(ConversationId([0u8; 32])),
            conv_type: ConversationType::from_i64(row.get(1)?),
            title: row.get(2)?,
            current_epoch: row.get::<_, i64>(3)? as u64,
            pinned: row.get::<_, i64>(4)? != 0,
            muted: row.get::<_, i64>(5)? != 0,
            unread_count: row.get::<_, i64>(6)? as u32,
            last_msg_hlc: HlcTimestamp(row.get::<_, i64>(7)? as u64),
            last_preview: preview,
            updated_at: row.get::<_, i64>(8)? as u64,
        })
    }

    pub fn get_conversation(
        &self,
        conv_id: ConversationId,
    ) -> BlinkResult<Option<ConversationSummary>> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT c.conv_id, c.conv_type,
                    COALESCE((SELECT d.nickname FROM conversation_members cm
                              JOIN devices d ON d.device_id = cm.device_id
                              WHERE c.conv_type = 0 AND cm.conv_id = c.conv_id AND d.is_self = 0
                              LIMIT 1), c.title),
                    c.current_epoch, c.pinned, c.muted,
                    c.unread_count, c.last_msg_hlc, c.updated_at, c.last_preview
             FROM conversations c
             WHERE c.conv_id = ?1",
            params![conv_id.as_bytes().as_slice()],
            |row| Self::decode_conversation_summary(self.storage_cipher.as_deref(), row),
        )
        .optional()
        .map_err(|e| BlinkError::Storage(e.to_string()))
    }

    pub fn list_conversations(&self) -> BlinkResult<Vec<ConversationSummary>> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare_cached(
                "SELECT c.conv_id, c.conv_type,
                        COALESCE((SELECT d.nickname FROM conversation_members cm
                                  JOIN devices d ON d.device_id = cm.device_id
                                  WHERE c.conv_type = 0 AND cm.conv_id = c.conv_id AND d.is_self = 0
                                  LIMIT 1), c.title),
                        c.current_epoch, c.pinned, c.muted,
                        c.unread_count, c.last_msg_hlc, c.updated_at, c.last_preview
                 FROM conversations c
                 ORDER BY (c.conv_type = 2) DESC, c.pinned DESC, c.last_msg_hlc DESC, c.updated_at DESC",
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| Self::decode_conversation_summary(self.storage_cipher.as_deref(), row))
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| BlinkError::Storage(e.to_string()))?);
        }
        Ok(out)
    }


    pub fn queue_group_key_sync(
        &self,
        conv_id: ConversationId,
        epoch: u64,
        recipients: &[DeviceId],
    ) -> BlinkResult<()> {
        if recipients.is_empty() {
            return Ok(());
        }
        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO pending_group_keys (recipient, conv_id, epoch) VALUES (?1, ?2, ?3)
                     ON CONFLICT(recipient, conv_id) DO UPDATE SET epoch = MAX(pending_group_keys.epoch, excluded.epoch)",
                )
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            for recipient in recipients {
                stmt.execute(params![
                    recipient.as_bytes().as_slice(),
                    conv_id.as_bytes().as_slice(),
                    epoch as i64,
                ])
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            }
        }
        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn ack_group_key_sync(
        &self,
        recipient: DeviceId,
        conv_id: ConversationId,
        epoch: u64,
    ) -> BlinkResult<()> {
        self.conn
            .lock()
            .execute(
                "DELETE FROM pending_group_keys WHERE recipient = ?1 AND conv_id = ?2 AND epoch <= ?3",
                params![
                    recipient.as_bytes().as_slice(),
                    conv_id.as_bytes().as_slice(),
                    epoch as i64,
                ],
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn pending_group_keys_for(&self, peer: DeviceId) -> BlinkResult<Vec<(ConversationId, u64)>> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare(
                "SELECT p.conv_id, p.epoch
                 FROM pending_group_keys p
                 JOIN conversation_members cm ON cm.conv_id = p.conv_id AND cm.device_id = p.recipient
                 WHERE p.recipient = ?1
                 ORDER BY p.epoch ASC",
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map(params![peer.as_bytes().as_slice()], |row| {
                let cid_b: Vec<u8> = row.get(0)?;
                Ok((
                    ConversationId::from_slice(&cid_b).unwrap_or(ConversationId([0u8; 32])),
                    row.get::<_, i64>(1)? as u64,
                ))
            })
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| BlinkError::Storage(e.to_string()))
    }


    pub fn list_conversation_members(&self, conv_id: ConversationId) -> BlinkResult<Vec<DeviceId>> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare("SELECT device_id FROM conversation_members WHERE conv_id = ?1")
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map(params![conv_id.as_bytes().as_slice()], |r| {
                let b: Vec<u8> = r.get(0)?;
                Ok(DeviceId::from_slice(&b).unwrap_or(DeviceId([0u8; 32])))
            })
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| BlinkError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

}
