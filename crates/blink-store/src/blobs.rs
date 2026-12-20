use crate::schema::ManagedBlobRow;
use crate::BlinkStore;
use blink_core::{current_wall_ms, BlinkError, BlinkResult, BlobRecord, BlobStorageStats};
use rusqlite::{params, OptionalExtension};
use std::collections::HashMap;

impl BlinkStore {
    pub fn upsert_blob(&self, blob: &BlobRecord) -> BlinkResult<()> {
        self.upsert_blob_with_managed(blob, false)
    }

    /// Upsert a blob record specifying whether `local_path` is managed by BlinkIM's cache (eligible for GC).
    pub fn upsert_blob_with_managed(&self, blob: &BlobRecord, is_managed: bool) -> BlinkResult<()> {
        let now_i64 = current_wall_ms() as i64;
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO blobs (blake3_hash, file_name, size_bytes, mime_type, local_path, received_chunks, total_chunks, last_accessed_at, is_managed)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(blake3_hash) DO UPDATE SET
                local_path = COALESCE(excluded.local_path, blobs.local_path),
                received_chunks = CASE WHEN excluded.local_path IS NULL THEN blobs.received_chunks
                                       ELSE excluded.received_chunks END,
                total_chunks = CASE WHEN excluded.local_path IS NULL THEN blobs.total_chunks
                                    ELSE excluded.total_chunks END,
                size_bytes = CASE WHEN excluded.local_path IS NOT NULL
                                       AND excluded.received_chunks >= excluded.total_chunks
                                  THEN excluded.size_bytes ELSE blobs.size_bytes END,
                last_accessed_at = MAX(blobs.last_accessed_at, excluded.last_accessed_at),
                is_managed = CASE
                    WHEN excluded.local_path IS NULL THEN blobs.is_managed
                    WHEN blobs.local_path IS NOT NULL AND blobs.is_managed = 0 AND excluded.local_path = blobs.local_path THEN 0
                    ELSE excluded.is_managed
                END",
            params![
                blob.blake3_hash.as_slice(),
                blob.file_name,
                blob.size_bytes as i64,
                blob.mime_type,
                blob.local_path,
                blob.received_chunks as i64,
                blob.total_chunks as i64,
                now_i64,
                i64::from(is_managed),
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn find_blob(&self, hash: &[u8; 32]) -> BlinkResult<Option<BlobRecord>> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT blake3_hash, file_name, size_bytes, mime_type, local_path, received_chunks, total_chunks
             FROM blobs WHERE blake3_hash = ?1",
            params![hash.as_slice()],
            |r| {
                let h: Vec<u8> = r.get(0)?;
                Ok(BlobRecord {
                    blake3_hash: h.try_into().unwrap_or([0u8; 32]),
                    file_name: r.get(1)?,
                    size_bytes: r.get::<_, i64>(2)? as u64,
                    mime_type: r.get(3)?,
                    local_path: r.get(4)?,
                    received_chunks: r.get::<_, i64>(5)? as u32,
                    total_chunks: r.get::<_, i64>(6)? as u32,
                })
            },
        )
        .optional()
        .map_err(|e| BlinkError::Storage(e.to_string()))
    }

    /// Batch lookup of blob metadata by content hash to avoid N+1 queries on message pages.
    pub fn find_blobs_batch(&self, hashes: &[[u8; 32]]) -> BlinkResult<HashMap<[u8; 32], BlobRecord>> {
        if hashes.is_empty() {
            return Ok(HashMap::new());
        }
        let conn = self.conn.lock();
        let mut out = HashMap::with_capacity(hashes.len());
        for chunk in hashes.chunks(500) {
            let placeholders = vec!["?"; chunk.len()].join(",");
            let sql = format!(
                "SELECT blake3_hash, file_name, size_bytes, mime_type, local_path, received_chunks, total_chunks
                 FROM blobs WHERE blake3_hash IN ({placeholders})"
            );
            let mut stmt = conn
                .prepare(&sql)
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            let slices: Vec<&[u8]> = chunk.iter().map(|h| h.as_slice()).collect();
            let bind: Vec<&dyn rusqlite::ToSql> = slices.iter().map(|s| s as &dyn rusqlite::ToSql).collect();
            let rows = stmt
                .query_map(bind.as_slice(), |r| {
                    let h: Vec<u8> = r.get(0)?;
                    Ok(BlobRecord {
                        blake3_hash: h.try_into().unwrap_or([0u8; 32]),
                        file_name: r.get(1)?,
                        size_bytes: r.get::<_, i64>(2)? as u64,
                        mime_type: r.get(3)?,
                        local_path: r.get(4)?,
                        received_chunks: r.get::<_, i64>(5)? as u32,
                        total_chunks: r.get::<_, i64>(6)? as u32,
                    })
                })
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            for r in rows {
                let rec = r.map_err(|e| BlinkError::Storage(e.to_string()))?;
                out.insert(rec.blake3_hash, rec);
            }
        }
        Ok(out)
    }

    pub fn get_blob_chunk_bitmap(&self, hash: &[u8; 32]) -> BlinkResult<Option<Vec<u8>>> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT chunk_bitmap FROM blobs WHERE blake3_hash = ?1",
            params![hash.as_slice()],
            |r| r.get::<_, Option<Vec<u8>>>(0),
        )
        .optional()
        .map(|opt| opt.flatten())
        .map_err(|e| BlinkError::Storage(e.to_string()))
    }

    pub fn update_blob_chunk_bitmap(&self, hash: &[u8; 32], bitmap: Option<&[u8]>) -> BlinkResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE blobs SET chunk_bitmap = ?1 WHERE blake3_hash = ?2",
            params![bitmap, hash.as_slice()],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn touch_blob_access(&self, hash: &[u8; 32]) -> BlinkResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE blobs SET last_accessed_at = ?1 WHERE blake3_hash = ?2",
            params![current_wall_ms() as i64, hash.as_slice()],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn set_blob_thumb_path(&self, hash: &[u8; 32], thumb_path: Option<&str>) -> BlinkResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE blobs SET thumb_path = ?1 WHERE blake3_hash = ?2",
            params![thumb_path, hash.as_slice()],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    fn row_to_managed_blob(r: &rusqlite::Row<'_>) -> rusqlite::Result<ManagedBlobRow> {
        let h: Vec<u8> = r.get(0)?;
        Ok(ManagedBlobRow {
            blake3_hash: h.try_into().unwrap_or([0u8; 32]),
            size_bytes: r.get::<_, i64>(1)? as u64,
            local_path: r.get(2)?,
            thumb_path: r.get(3)?,
            last_accessed_at: r.get::<_, i64>(4)? as u64,
        })
    }

    /// List managed blobs not referenced by any message or clipboard item whose last access
    /// timestamp is at or before `max_last_accessed_ms`.
    pub fn list_unreferenced_managed_blobs(
        &self,
        max_last_accessed_ms: u64,
    ) -> BlinkResult<Vec<ManagedBlobRow>> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare(
                "SELECT b.blake3_hash, b.size_bytes, b.local_path, b.thumb_path, b.last_accessed_at
                 FROM blobs b
                 WHERE b.is_managed = 1
                   AND b.last_accessed_at <= ?1
                   AND NOT EXISTS (SELECT 1 FROM messages m WHERE m.blob_hash = b.blake3_hash)
                   AND NOT EXISTS (SELECT 1 FROM clipboard_items c WHERE c.blob_hash = b.blake3_hash)
                 ORDER BY b.last_accessed_at ASC",
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map(params![max_last_accessed_ms as i64], Self::row_to_managed_blob)
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| BlinkError::Storage(e.to_string()))
    }

    /// List managed blobs with local or thumbnail files on disk, oldest-accessed first.
    pub fn list_oldest_managed_blobs(&self) -> BlinkResult<Vec<ManagedBlobRow>> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare(
                "SELECT blake3_hash, size_bytes, local_path, thumb_path, last_accessed_at
                 FROM blobs
                 WHERE is_managed = 1 AND (local_path IS NOT NULL OR thumb_path IS NOT NULL)
                 ORDER BY last_accessed_at ASC",
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], Self::row_to_managed_blob)
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| BlinkError::Storage(e.to_string()))
    }

    pub fn clear_blob_local_path(&self, hash: &[u8; 32]) -> BlinkResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE blobs SET local_path = NULL, received_chunks = 0, chunk_bitmap = NULL, thumb_path = NULL
             WHERE blake3_hash = ?1",
            params![hash.as_slice()],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn delete_blobs_batch(&self, hashes: &[[u8; 32]]) -> BlinkResult<usize> {
        if hashes.is_empty() {
            return Ok(0);
        }
        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut deleted = 0usize;
        for chunk in hashes.chunks(500) {
            let placeholders = vec!["?"; chunk.len()].join(",");
            let sql = format!("DELETE FROM blobs WHERE blake3_hash IN ({placeholders})");
            let mut stmt = tx.prepare(&sql).map_err(|e| BlinkError::Storage(e.to_string()))?;
            let slices: Vec<&[u8]> = chunk.iter().map(|h| h.as_slice()).collect();
            let bind: Vec<&dyn rusqlite::ToSql> = slices.iter().map(|s| s as &dyn rusqlite::ToSql).collect();
            deleted += stmt
                .execute(bind.as_slice())
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
        }
        tx.commit().map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(deleted)
    }

    pub fn blob_storage_stats(&self) -> BlinkResult<BlobStorageStats> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT
                COUNT(*),
                COALESCE(SUM(CASE WHEN b.is_managed = 1 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN b.is_managed = 1 AND b.local_path IS NOT NULL THEN b.size_bytes ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN b.is_managed = 0 AND b.local_path IS NOT NULL THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN b.is_managed = 0 AND b.local_path IS NOT NULL THEN b.size_bytes ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN b.is_managed = 1
                    AND NOT EXISTS (SELECT 1 FROM messages m WHERE m.blob_hash = b.blake3_hash)
                    AND NOT EXISTS (SELECT 1 FROM clipboard_items c WHERE c.blob_hash = b.blake3_hash)
                    THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN b.is_managed = 1 AND b.local_path IS NOT NULL
                    AND NOT EXISTS (SELECT 1 FROM messages m WHERE m.blob_hash = b.blake3_hash)
                    AND NOT EXISTS (SELECT 1 FROM clipboard_items c WHERE c.blob_hash = b.blake3_hash)
                    THEN b.size_bytes ELSE 0 END), 0)
             FROM blobs b",
            [],
            |r| {
                Ok(BlobStorageStats {
                    total_blobs: r.get::<_, i64>(0)? as u64,
                    managed_blobs: r.get::<_, i64>(1)? as u64,
                    managed_bytes: r.get::<_, i64>(2)? as u64,
                    external_blobs: r.get::<_, i64>(3)? as u64,
                    external_bytes: r.get::<_, i64>(4)? as u64,
                    orphan_managed_blobs: r.get::<_, i64>(5)? as u64,
                    orphan_managed_bytes: r.get::<_, i64>(6)? as u64,
                })
            },
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))
    }


    pub fn list_blobs(&self, limit: u32) -> BlinkResult<Vec<BlobRecord>> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare(
                "SELECT blake3_hash, file_name, size_bytes, mime_type, local_path, received_chunks, total_chunks
                 FROM blobs ORDER BY rowid DESC LIMIT ?1",
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit as i64], |r| {
                let h: Vec<u8> = r.get(0)?;
                Ok(BlobRecord {
                    blake3_hash: h.try_into().unwrap_or([0u8; 32]),
                    file_name: r.get(1)?,
                    size_bytes: r.get::<_, i64>(2)? as u64,
                    mime_type: r.get(3)?,
                    local_path: r.get(4)?,
                    received_chunks: r.get::<_, i64>(5)? as u32,
                    total_chunks: r.get::<_, i64>(6)? as u32,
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
