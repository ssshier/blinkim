use crate::crypto_seal::{convert_legacy_v1_value, open_bytes_with_cipher, seal_bytes_with_cipher};
use crate::schema::{SCHEMA_SQL, SCHEMA_VERSION};
use blink_core::{BlinkError, BlinkResult, MessageBody};
use chacha20poly1305::ChaCha20Poly1305;
use rusqlite::types::Value;
use rusqlite::{params, Connection, Transaction};
use std::collections::HashMap;

fn table_exists(conn: &Connection, name: &str) -> BlinkResult<bool> {
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                params![name],
                |r| r.get(0),
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(count > 0)
    }

fn table_columns(tx: &Transaction<'_>, table: &str) -> BlinkResult<HashMap<String, (String, i64)>> {
        let mut stmt = tx
            .prepare(&format!("PRAGMA table_info({table})"))
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut rows = stmt.query([]).map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut cols = HashMap::new();
        while let Some(row) = rows.next().map_err(|e| BlinkError::Storage(e.to_string()))? {
            let name: String = row.get(1).map_err(|e| BlinkError::Storage(e.to_string()))?;
            let col_type: String = row.get(2).map_err(|e| BlinkError::Storage(e.to_string()))?;
            let pk: i64 = row.get(5).map_err(|e| BlinkError::Storage(e.to_string()))?;
            cols.insert(name, (col_type.to_ascii_uppercase(), pk));
        }
        Ok(cols)
    }

pub(crate) fn migrate_to_v2(conn: &mut Connection, cipher: Option<&ChaCha20Poly1305>) -> BlinkResult<()> {
        conn.execute_batch("PRAGMA foreign_keys = OFF;")
            .map_err(|e| BlinkError::Storage(format!("disable fk failed: {e}")))?;
        let result = (|| -> BlinkResult<()> {
            let tx = conn
                .transaction()
                .map_err(|e| BlinkError::Storage(e.to_string()))?;

            if table_exists(&tx, "conversations")? {
                let cols = table_columns(&tx, "conversations")?;
                if !cols.contains_key("last_preview") {
                    tx.execute("ALTER TABLE conversations ADD COLUMN last_preview BLOB", [])
                        .map_err(|e| BlinkError::Storage(format!("conversations v2 failed: {e}")))?;
                }
            }

            if table_exists(&tx, "group_keys")? {
                let cols = table_columns(&tx, "group_keys")?;
                let needs_rebuild = cols.get("epoch").map(|c| c.1).unwrap_or(0) == 0
                    || cols
                        .get("sealed_key")
                        .map(|c| c.0 != "BLOB")
                        .unwrap_or(true);
                if needs_rebuild {
                    let rows: Vec<(Vec<u8>, i64, Value)> = {
                        let mut stmt = tx
                            .prepare("SELECT conv_id, epoch, sealed_key FROM group_keys")
                            .map_err(|e| BlinkError::Storage(e.to_string()))?;
                        let iter = stmt
                            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                            .map_err(|e| BlinkError::Storage(e.to_string()))?;
                        iter.collect::<rusqlite::Result<Vec<_>>>()
                            .map_err(|e| BlinkError::Storage(e.to_string()))?
                    };
                    tx.execute_batch(
                        "DROP TABLE group_keys;
                         CREATE TABLE group_keys (
                             conv_id BLOB NOT NULL REFERENCES conversations(conv_id) ON DELETE CASCADE,
                             epoch INTEGER NOT NULL,
                             sealed_key BLOB NOT NULL,
                             PRIMARY KEY (conv_id, epoch)
                         );",
                    )
                    .map_err(|e| BlinkError::Storage(format!("group_keys v2 failed: {e}")))?;
                    let mut ins = tx
                        .prepare("INSERT OR IGNORE INTO group_keys (conv_id, epoch, sealed_key) VALUES (?1, ?2, ?3)")
                        .map_err(|e| BlinkError::Storage(e.to_string()))?;
                    for (cid, epoch, raw) in rows {
                        ins.execute(params![cid, epoch, convert_legacy_v1_value(raw)])
                            .map_err(|e| BlinkError::Storage(e.to_string()))?;
                    }
                }
            }

            let mut latest_previews: HashMap<Vec<u8>, (i64, String)> = HashMap::new();
            if table_exists(&tx, "messages")? {
                let cols = table_columns(&tx, "messages")?;
                if cols.contains_key("body_json") && !cols.contains_key("body_blob") {
                    type MsgRow = (
                        Vec<u8>,
                        Vec<u8>,
                        Vec<u8>,
                        i64,
                        i64,
                        i64,
                        Option<Vec<u8>>,
                        Value,
                        i64,
                        Option<i64>,
                        Option<i64>,
                    );
                    let rows: Vec<MsgRow> = {
                        let mut stmt = tx
                            .prepare(
                                "SELECT msg_id, conv_id, sender_id, hlc_ts, epoch, msg_type,
                                        reply_to_id, body_json, state, edited_at, deleted_at
                                 FROM messages",
                            )
                            .map_err(|e| BlinkError::Storage(e.to_string()))?;
                        let iter = stmt
                            .query_map([], |r| {
                                Ok((
                                    r.get(0)?,
                                    r.get(1)?,
                                    r.get(2)?,
                                    r.get(3)?,
                                    r.get(4)?,
                                    r.get(5)?,
                                    r.get(6)?,
                                    r.get(7)?,
                                    r.get(8)?,
                                    r.get(9)?,
                                    r.get(10)?,
                                ))
                            })
                            .map_err(|e| BlinkError::Storage(e.to_string()))?;
                        iter.collect::<rusqlite::Result<Vec<_>>>()
                            .map_err(|e| BlinkError::Storage(e.to_string()))?
                    };
                    tx.execute_batch(
                        "DROP TABLE messages;
                         CREATE TABLE messages (
                             msg_id          BLOB PRIMARY KEY,
                             conv_id         BLOB NOT NULL,
                             sender_id       BLOB NOT NULL,
                             hlc_ts          INTEGER NOT NULL,
                             epoch           INTEGER NOT NULL DEFAULT 0,
                             msg_type        INTEGER NOT NULL,
                             reply_to_id     BLOB,
                             body_blob       BLOB NOT NULL,
                             blob_hash       BLOB,
                             state           INTEGER NOT NULL DEFAULT 0,
                             edited_at       INTEGER,
                             deleted_at      INTEGER
                         );",
                    )
                    .map_err(|e| BlinkError::Storage(format!("messages v2 failed: {e}")))?;
                    let mut ins = tx
                        .prepare(
                            "INSERT INTO messages (msg_id, conv_id, sender_id, hlc_ts, epoch, msg_type,
                                                   reply_to_id, body_blob, blob_hash, state, edited_at, deleted_at)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                        )
                        .map_err(|e| BlinkError::Storage(e.to_string()))?;
                    for (mid, cid, sid, hlc, epoch, mtype, reply, raw, state, edited, deleted) in rows {
                        let body_blob = convert_legacy_v1_value(raw);
                        let mut blob_hash: Option<[u8; 32]> = None;
                        if let Some(plain) = open_bytes_with_cipher(cipher, &body_blob) {
                            if let Ok(body) = serde_json::from_slice::<MessageBody>(&plain) {
                                if deleted.is_none() {
                                    blob_hash = body.referenced_blob_hash();
                                }
                                let preview = body.plain_text();
                                let entry = latest_previews.entry(cid.clone()).or_insert((i64::MIN, String::new()));
                                if hlc >= entry.0 {
                                    *entry = (hlc, preview);
                                }
                            }
                        }
                        ins.execute(params![
                            mid,
                            cid,
                            sid,
                            hlc,
                            epoch,
                            mtype,
                            reply,
                            body_blob,
                            blob_hash.as_ref().map(|h| h.as_slice()),
                            state,
                            edited,
                            deleted
                        ])
                        .map_err(|e| BlinkError::Storage(e.to_string()))?;
                    }
                }
            }

            if !latest_previews.is_empty() && table_exists(&tx, "conversations")? {
                let mut upd = tx
                    .prepare("UPDATE conversations SET last_preview = ?1 WHERE conv_id = ?2")
                    .map_err(|e| BlinkError::Storage(e.to_string()))?;
                for (cid, (_hlc, preview)) in latest_previews {
                    let sealed = seal_bytes_with_cipher(cipher, preview.as_bytes())?;
                    upd.execute(params![sealed, cid])
                        .map_err(|e| BlinkError::Storage(e.to_string()))?;
                }
            }

            if table_exists(&tx, "message_reactions")? {
                let has_messages = table_exists(&tx, "messages")?;
                let rows: Vec<(Vec<u8>, Vec<u8>, String)> = {
                    let sql = if has_messages {
                        "SELECT r.msg_id, r.device_id, r.emoji FROM message_reactions r
                         WHERE EXISTS (SELECT 1 FROM messages m WHERE m.msg_id = r.msg_id)"
                    } else {
                        "SELECT msg_id, device_id, emoji FROM message_reactions"
                    };
                    let mut stmt = tx.prepare(sql).map_err(|e| BlinkError::Storage(e.to_string()))?;
                    let iter = stmt
                        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                        .map_err(|e| BlinkError::Storage(e.to_string()))?;
                    iter.collect::<rusqlite::Result<Vec<_>>>()
                        .map_err(|e| BlinkError::Storage(e.to_string()))?
                };
                tx.execute_batch(
                    "DROP TABLE message_reactions;
                     CREATE TABLE message_reactions (
                         msg_id          BLOB NOT NULL REFERENCES messages(msg_id) ON DELETE CASCADE,
                         device_id       BLOB NOT NULL,
                         emoji           TEXT NOT NULL,
                         PRIMARY KEY (msg_id, device_id, emoji)
                     );",
                )
                .map_err(|e| BlinkError::Storage(format!("message_reactions v2 failed: {e}")))?;
                let mut ins = tx
                    .prepare("INSERT OR IGNORE INTO message_reactions (msg_id, device_id, emoji) VALUES (?1, ?2, ?3)")
                    .map_err(|e| BlinkError::Storage(e.to_string()))?;
                for (mid, did, emoji) in rows {
                    ins.execute(params![mid, did, emoji])
                        .map_err(|e| BlinkError::Storage(e.to_string()))?;
                }
            }

            if table_exists(&tx, "blobs")? {
                let cols = table_columns(&tx, "blobs")?;
                for (col, ddl) in [
                    ("chunk_bitmap", "ALTER TABLE blobs ADD COLUMN chunk_bitmap BLOB"),
                    ("last_accessed_at", "ALTER TABLE blobs ADD COLUMN last_accessed_at INTEGER NOT NULL DEFAULT 0"),
                    ("is_managed", "ALTER TABLE blobs ADD COLUMN is_managed INTEGER NOT NULL DEFAULT 0"),
                    ("thumb_path", "ALTER TABLE blobs ADD COLUMN thumb_path TEXT"),
                ] {
                    if !cols.contains_key(col) {
                        tx.execute(ddl, [])
                            .map_err(|e| BlinkError::Storage(format!("blobs v2 {col} failed: {e}")))?;
                    }
                }
            }

            if table_exists(&tx, "clipboard_items")? {
                let cols = table_columns(&tx, "clipboard_items")?;
                if cols.contains_key("preview_text") && !cols.contains_key("preview_blob") {
                    type ClipRow = (Vec<u8>, Vec<u8>, Vec<u8>, i64, Value, Option<Vec<u8>>, i64);
                    let rows: Vec<ClipRow> = {
                        let mut stmt = tx
                            .prepare(
                                "SELECT item_id, blake3_hash, source_device, content_type,
                                        preview_text, blob_hash, created_at
                                 FROM clipboard_items",
                            )
                            .map_err(|e| BlinkError::Storage(e.to_string()))?;
                        let iter = stmt
                            .query_map([], |r| {
                                Ok((
                                    r.get(0)?,
                                    r.get(1)?,
                                    r.get(2)?,
                                    r.get(3)?,
                                    r.get(4)?,
                                    r.get(5)?,
                                    r.get(6)?,
                                ))
                            })
                            .map_err(|e| BlinkError::Storage(e.to_string()))?;
                        iter.collect::<rusqlite::Result<Vec<_>>>()
                            .map_err(|e| BlinkError::Storage(e.to_string()))?
                    };
                    tx.execute_batch(
                        "DROP TABLE clipboard_items;
                         CREATE TABLE clipboard_items (
                             item_id         BLOB PRIMARY KEY,
                             blake3_hash     BLOB NOT NULL,
                             source_device   BLOB NOT NULL,
                             content_type    INTEGER NOT NULL,
                             preview_blob    BLOB NOT NULL,
                             blob_hash       BLOB,
                             created_at      INTEGER NOT NULL
                         );",
                    )
                    .map_err(|e| BlinkError::Storage(format!("clipboard_items v2 failed: {e}")))?;
                    let mut ins = tx
                        .prepare(
                            "INSERT INTO clipboard_items (item_id, blake3_hash, source_device, content_type,
                                                          preview_blob, blob_hash, created_at)
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        )
                        .map_err(|e| BlinkError::Storage(e.to_string()))?;
                    for (iid, h, src, ctype, raw, bh, created) in rows {
                        ins.execute(params![iid, h, src, ctype, convert_legacy_v1_value(raw), bh, created])
                            .map_err(|e| BlinkError::Storage(e.to_string()))?;
                    }
                }
            }

            if table_exists(&tx, "totp_entries")? {
                let cols = table_columns(&tx, "totp_entries")?;
                let needs_rebuild = cols
                    .get("sealed_payload")
                    .map(|c| c.0 != "BLOB")
                    .unwrap_or(true);
                if needs_rebuild {
                    type LegacyTotpRow = (Vec<u8>, i64, Vec<u8>, i64, Value);
                    let rows: Vec<LegacyTotpRow> = {
                        let mut stmt = tx
                            .prepare("SELECT entry_id, updated_hlc, updated_by, deleted, sealed_payload FROM totp_entries")
                            .map_err(|e| BlinkError::Storage(e.to_string()))?;
                        let iter = stmt
                            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
                            .map_err(|e| BlinkError::Storage(e.to_string()))?;
                        iter.collect::<rusqlite::Result<Vec<_>>>()
                            .map_err(|e| BlinkError::Storage(e.to_string()))?
                    };
                    tx.execute_batch(
                        "DROP TABLE totp_entries;
                         CREATE TABLE totp_entries (
                             entry_id        BLOB PRIMARY KEY,
                             updated_hlc     INTEGER NOT NULL,
                             updated_by      BLOB NOT NULL,
                             deleted         INTEGER NOT NULL DEFAULT 0,
                             sealed_payload  BLOB NOT NULL
                         );",
                    )
                    .map_err(|e| BlinkError::Storage(format!("totp_entries v2 failed: {e}")))?;
                    let mut ins = tx
                        .prepare(
                            "INSERT INTO totp_entries (entry_id, updated_hlc, updated_by, deleted, sealed_payload)
                             VALUES (?1, ?2, ?3, ?4, ?5)",
                        )
                        .map_err(|e| BlinkError::Storage(e.to_string()))?;
                    for (eid, hlc, by, del, raw) in rows {
                        ins.execute(params![eid, hlc, by, del, convert_legacy_v1_value(raw)])
                            .map_err(|e| BlinkError::Storage(e.to_string()))?;
                    }
                }
            }

            tx.execute_batch(SCHEMA_SQL)
                .map_err(|e| BlinkError::Storage(format!("schema v2 ensure failed: {e}")))?;
            tx.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))
                .map_err(|e| BlinkError::Storage(format!("set user_version failed: {e}")))?;
            tx.commit()
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            Ok(())
        })();
        let _ = conn.execute_batch("PRAGMA foreign_keys = ON;");
        result
    }

