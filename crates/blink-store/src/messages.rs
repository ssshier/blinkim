use crate::fts::FtsPendingOp;
use crate::BlinkStore;
use blink_core::{
    current_wall_ms, BlinkError, BlinkResult, ConversationId, DeliveryState, DeviceId,
    HlcTimestamp, MessageBody, MessageId, MessageView, MsgType,
};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{BTreeMap, HashMap};

impl BlinkStore {
    pub fn insert_message(&self, msg: &MessageView, increment_unread: bool) -> BlinkResult<()> {
        self.persist_message(msg, increment_unread, false)
    }

    pub fn insert_outgoing(&self, msg: &MessageView) -> BlinkResult<()> {
        // A stale clipboard snapshot must never overwrite the current clipboard.
        self.persist_message(msg, false, msg.msg_type != MsgType::Clipboard)
    }

    fn persist_message(
        &self,
        msg: &MessageView,
        increment_unread: bool,
        queue: bool,
    ) -> BlinkResult<()> {
        // Serialize and seal outside the SQLite mutex to keep lock hold time minimal.
        let body_plain = serde_json::to_vec(&msg.body)
            .map_err(|e| BlinkError::Storage(format!("serialize body failed: {e}")))?;
        let body_blob = self.seal_bytes(&body_plain)?;
        let blob_hash = if msg.deleted_at.is_none() {
            msg.body.referenced_blob_hash()
        } else {
            None
        };
        let plain_text = msg.body.plain_text();
        let sealed_preview = self.seal_bytes(plain_text.as_bytes())?;
        let reply_bytes = msg.reply_to_id.map(|r| r.0);
        let hlc_i64 = msg.hlc_ts.as_u64() as i64;
        let now_i64 = current_wall_ms() as i64;

        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let inserted = {
            let mut stmt = tx
                .prepare_cached(
                    "INSERT OR IGNORE INTO messages (msg_id, conv_id, sender_id, hlc_ts, epoch, msg_type, reply_to_id, body_blob, blob_hash, state, edited_at, deleted_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                )
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            stmt.execute(params![
                msg.msg_id.as_bytes().as_slice(),
                msg.conv_id.as_bytes().as_slice(),
                msg.sender_id.as_bytes().as_slice(),
                hlc_i64,
                msg.epoch as i64,
                msg.msg_type as i64,
                reply_bytes.as_ref().map(|r| r.as_slice()),
                body_blob,
                blob_hash.as_ref().map(|h| h.as_slice()),
                msg.state as i64,
                msg.edited_at.map(|v| v as i64),
                msg.deleted_at.map(|v| v as i64),
            ])
            .map_err(|e| BlinkError::Storage(e.to_string()))?
        };

        if inserted == 0 {
            return Ok(());
        }
        // Capture membership at send time, even when discovery has no address yet.
        if queue {
            let mut stmt = tx
                .prepare_cached(
                    "INSERT INTO pending_deliveries (recipient, msg_id)
                     SELECT device_id, ?1 FROM conversation_members WHERE conv_id = ?2 AND device_id <> ?3",
                )
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            stmt.execute(params![
                msg.msg_id.as_bytes().as_slice(),
                msg.conv_id.as_bytes().as_slice(),
                msg.sender_id.as_bytes().as_slice()
            ])
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        }
        let unread_delta = if increment_unread { 1i64 } else { 0i64 };
        {
            let mut stmt = tx
                .prepare_cached(
                    "UPDATE conversations
                     SET last_preview = CASE WHEN ?1 >= last_msg_hlc THEN ?5 ELSE last_preview END,
                         last_msg_hlc = MAX(last_msg_hlc, ?1),
                         unread_count = unread_count + ?2,
                         updated_at = ?3
                     WHERE conv_id = ?4",
                )
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            stmt.execute(params![
                hlc_i64,
                unread_delta,
                now_i64,
                msg.conv_id.as_bytes().as_slice(),
                sealed_preview,
            ])
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        }

        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        drop(conn);
        if msg.deleted_at.is_none() && !matches!(msg.body, MessageBody::Recalled) {
            self.enqueue_or_apply_fts(FtsPendingOp::Insert {
                msg_id: msg.msg_id.0,
                conv_id: msg.conv_id.0,
                plain_text,
            });
        }
        Ok(())
    }

    /// A group is delivered only once every original recipient has acknowledged.
    pub fn acknowledge(
        &self,
        recipient: DeviceId,
        conv: ConversationId,
        msg: MessageId,
        sender: DeviceId,
    ) -> BlinkResult<bool> {
        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.execute(
            "DELETE FROM pending_deliveries WHERE recipient = ?1 AND msg_id = ?2
             AND EXISTS (SELECT 1 FROM messages WHERE msg_id = ?2 AND conv_id = ?3 AND sender_id = ?4)",
            params![recipient.as_bytes().as_slice(), msg.as_bytes().as_slice(), conv.as_bytes().as_slice(), sender.as_bytes().as_slice()],
        ).map_err(|e| BlinkError::Storage(e.to_string()))?;
        let updated = tx.execute(
            "UPDATE messages SET state = ?1 WHERE msg_id = ?2 AND conv_id = ?3 AND sender_id = ?4
             AND state = ?5 AND deleted_at IS NULL
             AND NOT EXISTS (SELECT 1 FROM pending_deliveries WHERE msg_id = ?2)
             AND EXISTS (SELECT 1 FROM conversation_members WHERE conv_id = ?3 AND device_id = ?6)",
            params![DeliveryState::Delivered as i64, msg.as_bytes().as_slice(), conv.as_bytes().as_slice(),
                sender.as_bytes().as_slice(), DeliveryState::Sent as i64, recipient.as_bytes().as_slice()],
        ).map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(updated > 0)
    }

    pub fn update_message_state(&self, msg_id: MessageId, state: DeliveryState) -> BlinkResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE messages SET state = MAX(state, ?1) WHERE msg_id = ?2",
            params![state as i64, msg_id.as_bytes().as_slice()],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    /// Records a remote participant's read cursor without clearing this device's unread count.
    pub fn record_peer_read(
        &self,
        conv_id: ConversationId,
        reader_id: DeviceId,
        up_to_hlc: HlcTimestamp,
    ) -> BlinkResult<()> {
        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.execute(
            "UPDATE conversation_members SET last_read_hlc = MAX(last_read_hlc, ?1)
             WHERE conv_id = ?2 AND device_id = ?3",
            params![
                up_to_hlc.as_u64() as i64,
                conv_id.as_bytes().as_slice(),
                reader_id.as_bytes().as_slice(),
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.execute(
            "UPDATE messages SET state = ?1 WHERE conv_id = ?2 AND hlc_ts <= ?3
             AND state < 3 AND sender_id <> ?4",
            params![
                DeliveryState::Read as i64,
                conv_id.as_bytes().as_slice(),
                up_to_hlc.as_u64() as i64,
                reader_id.as_bytes().as_slice(),
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn mark_conversation_read(
        &self,
        conv_id: ConversationId,
        reader_id: DeviceId,
        up_to_hlc: HlcTimestamp,
    ) -> BlinkResult<()> {
        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.execute(
            "UPDATE conversations SET unread_count = 0 WHERE conv_id = ?1",
            params![conv_id.as_bytes().as_slice()],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.execute(
            "UPDATE conversation_members SET last_read_hlc = MAX(last_read_hlc, ?1)
             WHERE conv_id = ?2 AND device_id = ?3",
            params![
                up_to_hlc.as_u64() as i64,
                conv_id.as_bytes().as_slice(),
                reader_id.as_bytes().as_slice(),
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.execute(
            "UPDATE messages SET state = ?1 WHERE conv_id = ?2 AND hlc_ts <= ?3
             AND state < 3 AND sender_id <> ?4",
            params![
                DeliveryState::Read as i64,
                conv_id.as_bytes().as_slice(),
                up_to_hlc.as_u64() as i64,
                reader_id.as_bytes().as_slice(),
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn get_message_sender(&self, msg_id: MessageId) -> BlinkResult<Option<DeviceId>> {
        let conn = self.conn.lock();
        let sender_bytes: Option<Vec<u8>> = conn
            .query_row(
                "SELECT sender_id FROM messages WHERE msg_id = ?1",
                params![msg_id.as_bytes().as_slice()],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        match sender_bytes {
            Some(b) => Ok(Some(DeviceId::from_slice(&b)?)),
            None => Ok(None),
        }
    }

    pub fn recall_message(&self, msg_id: MessageId) -> BlinkResult<Option<ConversationId>> {
        let recalled_plain = serde_json::to_vec(&MessageBody::Recalled)
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let recalled_blob = self.seal_bytes(&recalled_plain)?;
        let recalled_preview = self.seal_bytes(MessageBody::Recalled.plain_text().as_bytes())?;
        let now_i64 = current_wall_ms() as i64;

        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let meta: Option<(Vec<u8>, i64)> = tx
            .query_row(
                "SELECT conv_id, hlc_ts FROM messages WHERE msg_id = ?1",
                params![msg_id.as_bytes().as_slice()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;

        let Some((cid_b, msg_hlc)) = meta else {
            return Ok(None);
        };
        tx.execute(
            "DELETE FROM pending_deliveries WHERE msg_id = ?1",
            params![msg_id.as_bytes().as_slice()],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.execute(
            "UPDATE messages SET body_blob = ?1, blob_hash = NULL, deleted_at = ?2 WHERE msg_id = ?3",
            params![recalled_blob, now_i64, msg_id.as_bytes().as_slice()],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.execute(
            "UPDATE conversations SET last_preview = ?1 WHERE conv_id = ?2 AND last_msg_hlc <= ?3",
            params![recalled_preview, cid_b.as_slice(), msg_hlc],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        drop(conn);
        self.enqueue_or_apply_fts(FtsPendingOp::DeleteMsg(msg_id.0));
        Ok(Some(ConversationId::from_slice(&cid_b)?))
    }

    pub fn add_reaction(
        &self,
        msg_id: MessageId,
        device_id: DeviceId,
        emoji: &str,
    ) -> BlinkResult<Option<ConversationId>> {
        let conn = self.conn.lock();
        let conv_bytes: Option<Vec<u8>> = conn
            .query_row(
                "SELECT conv_id FROM messages WHERE msg_id = ?1",
                params![msg_id.as_bytes().as_slice()],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let Some(cid_b) = conv_bytes else {
            return Ok(None);
        };
        conn.execute(
            "INSERT OR IGNORE INTO message_reactions (msg_id, device_id, emoji) VALUES (?1, ?2, ?3)",
            params![msg_id.as_bytes().as_slice(), device_id.as_bytes().as_slice(), emoji],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(Some(ConversationId::from_slice(&cid_b)?))
    }

    pub fn list_messages(
        &self,
        conv_id: ConversationId,
        before_hlc: Option<HlcTimestamp>,
        limit: u32,
    ) -> BlinkResult<Vec<MessageView>> {
        let conn = self.conn.lock();
        let max_hlc = before_hlc.map(|h| h.as_u64() as i64).unwrap_or(i64::MAX);
        let mut msgs = {
            let mut stmt = conn
                .prepare_cached(
                    "SELECT msg_id, conv_id, sender_id, hlc_ts, epoch, msg_type, reply_to_id, body_blob, state, edited_at, deleted_at
                     FROM messages
                     WHERE conv_id = ?1 AND hlc_ts < ?2
                     ORDER BY hlc_ts DESC
                     LIMIT ?3",
                )
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map(
                    params![conv_id.as_bytes().as_slice(), max_hlc, limit as i64],
                    |row| self.decode_message(row),
                )
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|e| BlinkError::Storage(e.to_string()))?
        };
        Self::attach_reactions_batch_locked(&conn, &mut msgs)?;
        msgs.reverse(); // return chronological order
        Ok(msgs)
    }

    pub(crate) fn attach_reactions_batch_locked(conn: &Connection, msgs: &mut [MessageView]) -> BlinkResult<()> {
        if msgs.is_empty() {
            return Ok(());
        }
        let mut by_msg: HashMap<MessageId, BTreeMap<String, Vec<DeviceId>>> = HashMap::new();
        for chunk in msgs.chunks(500) {
            let placeholders = vec!["?"; chunk.len()].join(",");
            let sql = format!(
                "SELECT msg_id, emoji, device_id FROM message_reactions WHERE msg_id IN ({placeholders})"
            );
            let mut stmt = conn
                .prepare(&sql)
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            let slices: Vec<&[u8]> = chunk
                .iter()
                .map(|m| m.msg_id.as_bytes().as_slice())
                .collect();
            let bind: Vec<&dyn rusqlite::ToSql> = slices
                .iter()
                .map(|s| s as &dyn rusqlite::ToSql)
                .collect();
            let rows = stmt
                .query_map(bind.as_slice(), |r| {
                    let mid_b: Vec<u8> = r.get(0)?;
                    let emoji: String = r.get(1)?;
                    let did_b: Vec<u8> = r.get(2)?;
                    Ok((
                        MessageId::from_slice(&mid_b).unwrap_or_default(),
                        emoji,
                        DeviceId::from_slice(&did_b).unwrap_or(DeviceId([0u8; 32])),
                    ))
                })
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            for r in rows {
                let (mid, emoji, did) = r.map_err(|e| BlinkError::Storage(e.to_string()))?;
                by_msg.entry(mid).or_default().entry(emoji).or_default().push(did);
            }
        }
        if !by_msg.is_empty() {
            for m in msgs.iter_mut() {
                if let Some(reactions) = by_msg.remove(&m.msg_id) {
                    m.reactions = reactions;
                }
            }
        }
        Ok(())
    }

    pub(crate) fn decode_message(&self, row: &rusqlite::Row<'_>) -> rusqlite::Result<MessageView> {
        let mid_b: Vec<u8> = row.get(0)?;
        let cid_b: Vec<u8> = row.get(1)?;
        let sid_b: Vec<u8> = row.get(2)?;
        let reply_b: Option<Vec<u8>> = row.get(6)?;
        let raw_body: Vec<u8> = row.get(7)?;
        let deleted_at = row.get::<_, Option<i64>>(10)?.map(|v| v as u64);
        let body = self.decode_body(&raw_body, deleted_at);
        Ok(MessageView {
            msg_id: MessageId::from_slice(&mid_b).unwrap_or_default(),
            conv_id: ConversationId::from_slice(&cid_b).unwrap_or(ConversationId([0u8; 32])),
            sender_id: DeviceId::from_slice(&sid_b).unwrap_or(DeviceId([0u8; 32])),
            hlc_ts: HlcTimestamp(row.get::<_, i64>(3)? as u64),
            epoch: row.get::<_, i64>(4)? as u64,
            msg_type: MsgType::from_i64(row.get(5)?),
            reply_to_id: reply_b.and_then(|b| MessageId::from_slice(&b).ok()),
            body,
            state: DeliveryState::from_i64(row.get(8)?),
            edited_at: row.get::<_, Option<i64>>(9)?.map(|v| v as u64),
            deleted_at,
            reactions: BTreeMap::new(),
        })
    }

    pub fn get_message(&self, id: MessageId) -> BlinkResult<Option<MessageView>> {
        self.conn
            .lock()
            .query_row(
                "SELECT msg_id, conv_id, sender_id, hlc_ts, epoch, msg_type, reply_to_id,
                        body_blob, state, edited_at, deleted_at
                 FROM messages WHERE msg_id = ?1 AND deleted_at IS NULL",
                params![id.as_bytes().as_slice()],
                |row| self.decode_message(row),
            )
            .optional()
            .map_err(|e| BlinkError::Storage(e.to_string()))
    }

}
