//! `blink-store`: Local SQLite WAL + FTS5 persistence layer and content-addressed Blob store.

mod backup;
mod blobs;
mod clipboard;
mod conversations;
mod crypto_seal;
mod devices;
mod fts;
mod messages;
mod outbox;
mod migrations;
mod schema;
mod self_cluster;
mod totp;

pub use backup::{
    BackupBlobMeta, BackupConversationMember, BackupCoreTables, BackupImportCounts,
    BackupMessageBatch, ExportedBlobEntry,
};
pub use schema::{ManagedBlobRow, MAX_CLIPBOARD_ITEMS, SCHEMA_VERSION};

use blink_core::{BlinkError, BlinkResult, MessageBody};
use chacha20poly1305::aead::KeyInit;
use chacha20poly1305::ChaCha20Poly1305;
use crypto_seal::{open_bytes_with_cipher, open_text_opt_with_cipher, seal_bytes_with_cipher};
use fts::{FtsPendingOp, FtsState, ASYNC_FTS_THRESHOLD};
use migrations::migrate_to_v2;
use parking_lot::{Condvar, Mutex};
use rusqlite::{Connection, OpenFlags};
use schema::{FTS_SCHEMA_SQL, SCHEMA_SQL};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct BlinkStore {
    pub(crate) conn: Mutex<Connection>,
    pub(crate) fts: Arc<(Mutex<FtsState>, Condvar)>,
    pub(crate) storage_cipher: Option<Arc<ChaCha20Poly1305>>,
}

impl BlinkStore {
    pub fn open<P: AsRef<Path>>(path: P) -> BlinkResult<Self> {
        Self::open_internal(path, None)
    }

    /// Open persistent SQLite WAL store with ChaCha20-Poly1305 at-rest encryption for
    /// message bodies & clipboard previews, keeping FTS5 strictly in memory.
    pub fn open_with_key<P: AsRef<Path>>(path: P, key: [u8; 32]) -> BlinkResult<Self> {
        Self::open_internal(path, Some(key))
    }

    fn open_internal<P: AsRef<Path>>(path: P, key: Option<[u8; 32]>) -> BlinkResult<Self> {
        let path_ref = path.as_ref();
        if let Some(parent) = path_ref.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| BlinkError::Storage(format!("create data dir failed: {e}")))?;
            }
        }
        let conn = Connection::open(path_ref)
            .map_err(|e| BlinkError::Storage(format!("sqlite open failed: {e}")))?;
        Self::init_conn(conn, Some(path_ref.to_path_buf()), key)
    }

    pub fn open_in_memory() -> BlinkResult<Self> {
        let conn = Connection::open_in_memory()
            .map_err(|e| BlinkError::Storage(format!("sqlite memory open failed: {e}")))?;
        Self::init_conn(conn, None, None)
    }

    pub fn open_in_memory_with_key(key: [u8; 32]) -> BlinkResult<Self> {
        let conn = Connection::open_in_memory()
            .map_err(|e| BlinkError::Storage(format!("sqlite memory open failed: {e}")))?;
        Self::init_conn(conn, None, Some(key))
    }

    pub fn is_encrypted(&self) -> bool {
        self.storage_cipher.is_some()
    }

    /// Returns `true` once the in-memory FTS5 index has finished hydrating.
    pub fn is_fts_ready(&self) -> bool {
        self.fts.0.lock().ready
    }

    /// Blocks until the background FTS5 hydration completes (returns immediately if already ready).
    pub fn wait_fts_ready(&self) {
        let (lock, cvar) = &*self.fts;
        let mut state = lock.lock();
        while !state.ready {
            cvar.wait(&mut state);
        }
    }

    pub(crate) fn enqueue_or_apply_fts(&self, op: FtsPendingOp) {
        let mut state = self.fts.0.lock();
        if state.ready {
            state.apply_op(op);
        } else {
            state.pending.push(op);
        }
    }

    pub(crate) fn seal_bytes(&self, plain: &[u8]) -> BlinkResult<Vec<u8>> {
        seal_bytes_with_cipher(self.storage_cipher.as_deref(), plain)
    }


    pub(crate) fn open_text(&self, stored: &[u8]) -> String {
        open_text_opt_with_cipher(self.storage_cipher.as_deref(), stored).unwrap_or_default()
    }

    pub(crate) fn decode_body(&self, raw_body: &[u8], deleted_at: Option<u64>) -> MessageBody {
        if let Some(plain) = open_bytes_with_cipher(self.storage_cipher.as_deref(), raw_body) {
            if let Ok(body) = serde_json::from_slice::<MessageBody>(&plain) {
                return body;
            }
        }
        if deleted_at.is_some() {
            MessageBody::Recalled
        } else {
            MessageBody::System {
                action: "decrypt_failed".to_string(),
                detail: "[Message could not be decrypted]".to_string(),
            }
        }
    }


    fn init_conn(
        mut conn: Connection,
        db_path: Option<PathBuf>,
        key: Option<[u8; 32]>,
    ) -> BlinkResult<Self> {
        conn.execute_batch(
            "PRAGMA auto_vacuum = INCREMENTAL;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;
             PRAGMA cache_size = -16000;
             PRAGMA temp_store = MEMORY;
             PRAGMA mmap_size = 67108864;",
        )
        .map_err(|e| BlinkError::Storage(format!("pragma setup failed: {e}")))?;

        let storage_cipher = match key {
            Some(k) => Some(Arc::new(
                ChaCha20Poly1305::new_from_slice(&k)
                    .map_err(|e| BlinkError::Crypto(format!("storage cipher init failed: {e}")))?,
            )),
            None => None,
        };

        let user_version: i32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let existing_tables: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
                [],
                |r| r.get(0),
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;

        if user_version == 0 && existing_tables == 0 {
            conn.execute_batch(SCHEMA_SQL)
                .map_err(|e| BlinkError::Storage(format!("schema init failed: {e}")))?;
            conn.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))
                .map_err(|e| BlinkError::Storage(format!("set user_version failed: {e}")))?;
        } else if user_version < SCHEMA_VERSION {
            migrate_to_v2(&mut conn, storage_cipher.as_deref())?;
        } else {
            conn.execute_batch(SCHEMA_SQL)
                .map_err(|e| BlinkError::Storage(format!("schema ensure failed: {e}")))?;
        }

        let mut fts_conn = Connection::open_in_memory()
            .map_err(|e| BlinkError::Storage(format!("in-memory fts5 open failed: {e}")))?;
        fts_conn
            .execute_batch(FTS_SCHEMA_SQL)
            .map_err(|e| BlinkError::Storage(format!("in-memory fts5 schema failed: {e}")))?;

        let active_msgs: i64 = conn
            .query_row("SELECT COUNT(*) FROM messages WHERE deleted_at IS NULL", [], |r| r.get(0))
            .unwrap_or(0);

        let fts = if let Some(path) = db_path.filter(|_| active_msgs > ASYNC_FTS_THRESHOLD) {
            let shared = Arc::new((
                Mutex::new(FtsState {
                    conn: fts_conn,
                    ready: false,
                    pending: Vec::new(),
                }),
                Condvar::new(),
            ));
            let shared_bg = shared.clone();
            let cipher_bg = storage_cipher.clone();
            std::thread::Builder::new()
                .name("blink-fts-hydrate".into())
                .spawn(move || {
                    let built = (|| -> BlinkResult<Connection> {
                        let ro = Connection::open_with_flags(
                            &path,
                            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
                        )
                        .map_err(|e| BlinkError::Storage(e.to_string()))?;
                        let _ = ro.execute_batch("PRAGMA busy_timeout = 5000;");
                        let mut fresh = Connection::open_in_memory()
                            .map_err(|e| BlinkError::Storage(e.to_string()))?;
                        fresh
                            .execute_batch(FTS_SCHEMA_SQL)
                            .map_err(|e| BlinkError::Storage(e.to_string()))?;
                        Self::hydrate_fts_from_conn(&ro, &mut fresh, cipher_bg.as_deref())?;
                        Ok(fresh)
                    })();
                    let (lock, cvar) = &*shared_bg;
                    let mut state = lock.lock();
                    if let Ok(fresh) = built {
                        state.conn = fresh;
                    }
                    let pending = std::mem::take(&mut state.pending);
                    for op in pending {
                        state.apply_op(op);
                    }
                    state.ready = true;
                    cvar.notify_all();
                })
                .ok();
            shared
        } else {
            Self::hydrate_fts_from_conn(&conn, &mut fts_conn, storage_cipher.as_deref())?;
            Arc::new((
                Mutex::new(FtsState {
                    conn: fts_conn,
                    ready: true,
                    pending: Vec::new(),
                }),
                Condvar::new(),
            ))
        };

        Ok(Self {
            conn: Mutex::new(conn),
            fts,
            storage_cipher,
        })
    }


    pub fn incremental_vacuum(&self, pages: u32) -> BlinkResult<()> {
        let conn = self.conn.lock();
        conn.execute_batch(&format!("PRAGMA incremental_vacuum({pages});"))
            .map_err(|e| BlinkError::Storage(e.to_string()))
    }

}

#[cfg(test)]
mod tests;
