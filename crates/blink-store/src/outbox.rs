use crate::BlinkStore;
use blink_core::{BlinkError, BlinkResult, ConversationId, DeviceId, HlcTimestamp, MessageView};
use rusqlite::params;

impl BlinkStore {
    pub fn has_pending_for(&self, peer: DeviceId) -> BlinkResult<bool> {
        self.conn
            .lock()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pending_deliveries WHERE recipient = ?1)
                     OR EXISTS(SELECT 1 FROM pending_group_keys WHERE recipient = ?1)",
                params![peer.as_bytes().as_slice()],
                |row| row.get(0),
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))
    }


    pub fn pending_for(
        &self,
        peer: DeviceId,
        after: i64,
        limit: u32,
    ) -> BlinkResult<Vec<(i64, MessageView)>> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT m.msg_id, m.conv_id, m.sender_id, m.hlc_ts, m.epoch, m.msg_type, m.reply_to_id,
                    m.body_blob, m.state, m.edited_at, m.deleted_at, p.rowid
             FROM pending_deliveries p JOIN messages m ON m.msg_id = p.msg_id
             JOIN conversation_members cm ON cm.conv_id = m.conv_id AND cm.device_id = p.recipient
             WHERE p.recipient = ?1 AND p.rowid > ?2 AND m.deleted_at IS NULL
             ORDER BY p.rowid LIMIT ?3"
        ).map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map(params![peer.as_bytes().as_slice(), after, limit], |row| {
                Ok((row.get(11)?, self.decode_message(row)?))
            })
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| BlinkError::Storage(e.to_string()))
    }

    pub fn list_messages_after(
        &self,
        conv_id: ConversationId,
        after_hlc: HlcTimestamp,
        limit: u32,
    ) -> BlinkResult<Vec<MessageView>> {
        let conn = self.conn.lock();
        let mut msgs = {
            let mut stmt = conn
                .prepare_cached(
                    "SELECT msg_id, conv_id, sender_id, hlc_ts, epoch, msg_type, reply_to_id, body_blob, state, edited_at, deleted_at
                     FROM messages
                     WHERE conv_id = ?1 AND hlc_ts > ?2
                     ORDER BY hlc_ts ASC
                     LIMIT ?3",
                )
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map(
                    params![
                        conv_id.as_bytes().as_slice(),
                        after_hlc.as_u64() as i64,
                        limit as i64
                    ],
                    |row| self.decode_message(row),
                )
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|e| BlinkError::Storage(e.to_string()))?
        };
        Self::attach_reactions_batch_locked(&conn, &mut msgs)?;
        Ok(msgs)
    }

}
