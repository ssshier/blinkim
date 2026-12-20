use crate::schema::MAX_CLIPBOARD_ITEMS;
use crate::BlinkStore;
use blink_core::{BlinkError, BlinkResult, ClipboardContentType, ClipboardItemRecord, DeviceId};
use rusqlite::{params, Connection};

impl BlinkStore {
    pub fn insert_clipboard_item(&self, item: &ClipboardItemRecord) -> BlinkResult<()> {
        let sealed_preview = self.seal_bytes(item.preview_text.as_bytes())?;
        let conn = self.conn.lock();
        conn.execute(
            "INSERT OR REPLACE INTO clipboard_items (item_id, blake3_hash, source_device, content_type, preview_blob, blob_hash, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                item.item_id.as_slice(),
                item.blake3_hash.as_slice(),
                item.source_device.as_bytes().as_slice(),
                item.content_type as i64,
                sealed_preview,
                item.blob_hash.map(|b| b.to_vec()),
                item.created_at as i64,
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let _ = Self::prune_clipboard_items_locked(&conn, MAX_CLIPBOARD_ITEMS);
        Ok(())
    }

    /// Retain only the newest `keep_latest` clipboard history entries, returning the number deleted.
    pub fn prune_clipboard_items(&self, keep_latest: usize) -> BlinkResult<usize> {
        let conn = self.conn.lock();
        Self::prune_clipboard_items_locked(&conn, keep_latest)
    }

    fn prune_clipboard_items_locked(conn: &Connection, keep_latest: usize) -> BlinkResult<usize> {
        conn.execute(
            "DELETE FROM clipboard_items
             WHERE rowid IN (
                 SELECT rowid FROM clipboard_items
                 ORDER BY created_at DESC, rowid DESC
                 LIMIT -1 OFFSET ?1
             )",
            params![keep_latest as i64],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))
    }


    pub fn list_clipboard_items(&self, limit: u32) -> BlinkResult<Vec<ClipboardItemRecord>> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare(
                "SELECT item_id, blake3_hash, source_device, content_type, preview_blob, blob_hash, created_at
                 FROM clipboard_items ORDER BY created_at DESC LIMIT ?1",
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit as i64], |r| {
                let iid: Vec<u8> = r.get(0)?;
                let h: Vec<u8> = r.get(1)?;
                let src: Vec<u8> = r.get(2)?;
                let bh: Option<Vec<u8>> = r.get(5)?;
                Ok(ClipboardItemRecord {
                    item_id: iid.try_into().unwrap_or([0u8; 16]),
                    blake3_hash: h.try_into().unwrap_or([0u8; 32]),
                    source_device: DeviceId::from_slice(&src).unwrap_or(DeviceId([0u8; 32])),
                    content_type: ClipboardContentType::from_i64(r.get(3)?),
                    preview_text: self.open_text(&r.get::<_, Vec<u8>>(4)?),
                    blob_hash: bh.and_then(|v| v.try_into().ok()),
                    created_at: r.get::<_, i64>(6)? as u64,
                })
            })
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| BlinkError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

}
