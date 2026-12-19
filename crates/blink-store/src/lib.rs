//! `blink-store`: Local SQLite WAL + FTS5 persistence layer and content-addressed Blob store.

use blink_core::{
    current_wall_ms, BlinkError, BlinkResult, BlobRecord, BlobStorageStats, ClipboardContentType,
    ClipboardItemRecord, ConversationId, ConversationSummary, ConversationType, DeliveryState,
    DeviceId, DeviceInfo, HlcTimestamp, MemberRole, MessageBody, MessageId, MessageView, MsgType,
    PlatformOs, SearchHit, SelfClusterRosterEntry, TotpEntry, TotpEntryPayload, TotpVersionDigest,
    TrustLevel, MAX_RETAINED_GROUP_EPOCHS,
};
use chacha20poly1305::aead::{Aead, AeadInPlace, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use parking_lot::{Condvar, Mutex};
use rand::RngCore;
use rusqlite::types::Value;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, Transaction};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const SCHEMA_VERSION: i32 = 2;
const LEGACY_ENC_PREFIX: &str = "enc:v1:";
const SEAL_TAG_PLAIN: u8 = 0x00;
const SEAL_TAG_CHACHA20: u8 = 0x01;
const SEAL_NONCE_LEN: usize = 12;
const SEAL_TAG_LEN: usize = 16;
const ASYNC_FTS_THRESHOLD: i64 = 5_000;
/// Maximum number of clipboard history rows retained locally.
pub const MAX_CLIPBOARD_ITEMS: usize = 500;

/// Metadata for a managed blob candidate returned to GC routines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManagedBlobRow {
    pub blake3_hash: [u8; 32],
    pub size_bytes: u64,
    pub local_path: Option<String>,
    pub thumb_path: Option<String>,
    pub last_accessed_at: u64,
}

const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS devices (
    device_id       BLOB PRIMARY KEY,
    nickname        TEXT NOT NULL,
    ed25519_pub     BLOB NOT NULL,
    x25519_pub      BLOB NOT NULL,
    trust_level     INTEGER NOT NULL DEFAULT 0,
    is_self         INTEGER NOT NULL DEFAULT 0,
    os_name         TEXT NOT NULL DEFAULT 'unknown',
    last_ip         TEXT,
    port            INTEGER NOT NULL DEFAULT 0,
    last_seen_at    INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS local_device_names (
    device_id BLOB PRIMARY KEY REFERENCES devices(device_id) ON DELETE CASCADE,
    name TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS conversations (
    conv_id         BLOB PRIMARY KEY,
    conv_type       INTEGER NOT NULL,
    title           TEXT NOT NULL,
    current_epoch   INTEGER NOT NULL DEFAULT 0,
    pinned          INTEGER NOT NULL DEFAULT 0,
    muted           INTEGER NOT NULL DEFAULT 0,
    unread_count    INTEGER NOT NULL DEFAULT 0,
    last_msg_hlc    INTEGER NOT NULL DEFAULT 0,
    last_preview    BLOB,
    updated_at      INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_conversations_sort ON conversations(pinned DESC, last_msg_hlc DESC, updated_at DESC);

CREATE TABLE IF NOT EXISTS group_keys (
    conv_id BLOB NOT NULL REFERENCES conversations(conv_id) ON DELETE CASCADE,
    epoch INTEGER NOT NULL,
    sealed_key BLOB NOT NULL,
    PRIMARY KEY (conv_id, epoch)
);

CREATE TABLE IF NOT EXISTS pending_group_keys (
    recipient BLOB NOT NULL,
    conv_id BLOB NOT NULL REFERENCES conversations(conv_id) ON DELETE CASCADE,
    epoch INTEGER NOT NULL,
    PRIMARY KEY (recipient, conv_id)
);
CREATE INDEX IF NOT EXISTS pending_group_keys_by_recipient ON pending_group_keys(recipient);

CREATE TABLE IF NOT EXISTS conversation_members (
    conv_id         BLOB NOT NULL,
    device_id       BLOB NOT NULL,
    role            INTEGER NOT NULL DEFAULT 0,
    last_read_hlc   INTEGER NOT NULL DEFAULT 0,
    joined_epoch    INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (conv_id, device_id)
);
CREATE INDEX IF NOT EXISTS idx_conversation_members_device ON conversation_members(device_id);

CREATE TABLE IF NOT EXISTS messages (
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
);
CREATE INDEX IF NOT EXISTS idx_messages_conv_hlc ON messages(conv_id, hlc_ts DESC);
CREATE INDEX IF NOT EXISTS idx_messages_conv_unread_hlc ON messages(conv_id, hlc_ts) WHERE state < 3;
CREATE INDEX IF NOT EXISTS idx_messages_blob_hash ON messages(blob_hash) WHERE blob_hash IS NOT NULL;

CREATE TABLE IF NOT EXISTS pending_deliveries (
    recipient BLOB NOT NULL,
    msg_id BLOB NOT NULL REFERENCES messages(msg_id) ON DELETE CASCADE,
    PRIMARY KEY (recipient, msg_id)
);
CREATE INDEX IF NOT EXISTS pending_by_message ON pending_deliveries(msg_id);
CREATE TRIGGER IF NOT EXISTS cancel_removed_member AFTER DELETE ON conversation_members
BEGIN
    DELETE FROM pending_deliveries WHERE recipient = OLD.device_id AND msg_id IN
        (SELECT msg_id FROM messages WHERE conv_id = OLD.conv_id);
END;
CREATE TRIGGER IF NOT EXISTS cancel_removed_member_key AFTER DELETE ON conversation_members
BEGIN
    DELETE FROM pending_group_keys WHERE recipient = OLD.device_id AND conv_id = OLD.conv_id;
END;

CREATE TABLE IF NOT EXISTS message_reactions (
    msg_id          BLOB NOT NULL REFERENCES messages(msg_id) ON DELETE CASCADE,
    device_id       BLOB NOT NULL,
    emoji           TEXT NOT NULL,
    PRIMARY KEY (msg_id, device_id, emoji)
);

CREATE TABLE IF NOT EXISTS blobs (
    blake3_hash      BLOB PRIMARY KEY,
    file_name        TEXT NOT NULL,
    size_bytes       INTEGER NOT NULL,
    mime_type        TEXT NOT NULL,
    local_path       TEXT,
    received_chunks  INTEGER NOT NULL DEFAULT 0,
    total_chunks     INTEGER NOT NULL DEFAULT 1,
    chunk_bitmap     BLOB,
    last_accessed_at INTEGER NOT NULL DEFAULT 0,
    is_managed       INTEGER NOT NULL DEFAULT 0,
    thumb_path       TEXT
);

CREATE TABLE IF NOT EXISTS clipboard_items (
    item_id         BLOB PRIMARY KEY,
    blake3_hash     BLOB NOT NULL,
    source_device   BLOB NOT NULL,
    content_type    INTEGER NOT NULL,
    preview_blob    BLOB NOT NULL,
    blob_hash       BLOB,
    created_at      INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_clipboard_created_at ON clipboard_items(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_clipboard_blob_hash ON clipboard_items(blob_hash) WHERE blob_hash IS NOT NULL;

CREATE TABLE IF NOT EXISTS totp_entries (
    entry_id        BLOB PRIMARY KEY,
    updated_hlc     INTEGER NOT NULL,
    updated_by      BLOB NOT NULL,
    deleted         INTEGER NOT NULL DEFAULT 0,
    sealed_payload  BLOB NOT NULL
);

CREATE TABLE IF NOT EXISTS self_cluster_roster (
    device_id       BLOB PRIMARY KEY,
    nickname        TEXT NOT NULL,
    ed25519_pub     BLOB NOT NULL,
    x25519_pub      BLOB NOT NULL,
    os_name         TEXT NOT NULL DEFAULT 'unknown',
    last_ip         TEXT,
    port            INTEGER NOT NULL DEFAULT 0,
    updated_hlc     INTEGER NOT NULL,
    revoked         INTEGER NOT NULL DEFAULT 0,
    actor_device_id BLOB NOT NULL
);

DROP TABLE IF EXISTS messages_fts;
"#;

const FTS_SCHEMA_SQL: &str = r#"
CREATE VIRTUAL TABLE IF NOT EXISTS messages_fts USING fts5(
    msg_id UNINDEXED,
    conv_id UNINDEXED,
    plain_text,
    cjk_tokens,
    tokenize = 'unicode61'
);
"#;

#[inline]
fn is_cjk_char(c: char) -> bool {
    matches!(
        c as u32,
        0x3040..=0x309F // Hiragana
        | 0x30A0..=0x30FF // Katakana
        | 0x3400..=0x4DBF // CJK Unified Ideographs Extension A
        | 0x4E00..=0x9FFF // CJK Unified Ideographs
        | 0xAC00..=0xD7AF // Hangul Syllables
        | 0xF900..=0xFAFF // CJK Compatibility Ideographs
    )
}

/// Build an auxiliary CJK bigram + unigram + separated-ASCII token string for FTS5 indexing.
/// Returns an empty string immediately for pure ASCII text so ASCII indexing incurs zero overhead.
fn build_cjk_index_tokens(text: &str) -> String {
    if text.is_ascii() || !text.chars().any(is_cjk_char) {
        return String::new();
    }
    let mut out = String::with_capacity(text.len() * 2);
    let mut cjk_run: Vec<char> = Vec::new();
    let mut ascii_run = String::new();
    let mut unigrams: Vec<char> = Vec::new();

    let flush_cjk = |run: &mut Vec<char>, out: &mut String, unigrams: &mut Vec<char>| {
        if run.is_empty() {
            return;
        }
        if run.len() >= 2 {
            for pair in run.windows(2) {
                if !out.is_empty() {
                    out.push(' ');
                }
                out.push(pair[0]);
                out.push(pair[1]);
            }
        }
        unigrams.extend(run.iter().copied());
        run.clear();
    };
    let flush_ascii = |run: &mut String, out: &mut String| {
        if run.is_empty() {
            return;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(run);
        run.clear();
    };

    for ch in text.chars() {
        if is_cjk_char(ch) {
            flush_ascii(&mut ascii_run, &mut out);
            cjk_run.push(ch);
        } else if ch.is_alphanumeric() {
            flush_cjk(&mut cjk_run, &mut out, &mut unigrams);
            ascii_run.push(ch);
        } else {
            flush_cjk(&mut cjk_run, &mut out, &mut unigrams);
            flush_ascii(&mut ascii_run, &mut out);
        }
    }
    flush_cjk(&mut cjk_run, &mut out, &mut unigrams);
    flush_ascii(&mut ascii_run, &mut out);

    // Append unigrams after ordered bigrams so single-character CJK queries match
    // without breaking adjacent bigram phrase ordering.
    for ch in unigrams {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

/// Convert a query containing CJK characters into an FTS5 MATCH expression over `cjk_tokens`.
fn build_cjk_fts_query(query: &str) -> Option<String> {
    if query.is_ascii() || !query.chars().any(is_cjk_char) {
        return None;
    }
    let mut clauses: Vec<String> = Vec::new();
    let mut cjk_run: Vec<char> = Vec::new();
    let mut ascii_run = String::new();

    let flush_cjk = |run: &mut Vec<char>, clauses: &mut Vec<String>| {
        if run.is_empty() {
            return;
        }
        if run.len() == 1 {
            clauses.push(format!("cjk_tokens:\"{}\"", run[0]));
        } else {
            let mut phrase = String::new();
            for (idx, pair) in run.windows(2).enumerate() {
                if idx > 0 {
                    phrase.push(' ');
                }
                phrase.push(pair[0]);
                phrase.push(pair[1]);
            }
            clauses.push(format!("cjk_tokens:\"{phrase}\""));
        }
        run.clear();
    };
    let flush_ascii = |run: &mut String, clauses: &mut Vec<String>| {
        if run.is_empty() {
            return;
        }
        let escaped = run.replace('"', "\"\"");
        clauses.push(format!("cjk_tokens:\"{escaped}\""));
        run.clear();
    };

    for ch in query.chars() {
        if is_cjk_char(ch) {
            flush_ascii(&mut ascii_run, &mut clauses);
            cjk_run.push(ch);
        } else if ch.is_alphanumeric() {
            flush_cjk(&mut cjk_run, &mut clauses);
            ascii_run.push(ch);
        } else {
            flush_cjk(&mut cjk_run, &mut clauses);
            flush_ascii(&mut ascii_run, &mut clauses);
        }
    }
    flush_cjk(&mut cjk_run, &mut clauses);
    flush_ascii(&mut ascii_run, &mut clauses);

    if clauses.is_empty() {
        None
    } else {
        Some(clauses.join(" AND "))
    }
}

enum FtsPendingOp {
    Insert {
        msg_id: [u8; 16],
        conv_id: [u8; 32],
        plain_text: String,
    },
    DeleteMsg([u8; 16]),
    DeleteConv([u8; 32]),
}

struct FtsState {
    conn: Connection,
    ready: bool,
    pending: Vec<FtsPendingOp>,
}

impl FtsState {
    fn apply_op(&self, op: FtsPendingOp) {
        match op {
            FtsPendingOp::Insert {
                msg_id,
                conv_id,
                plain_text,
            } => {
                if let Ok(mut stmt) = self
                    .conn
                    .prepare_cached("DELETE FROM messages_fts WHERE msg_id = ?1")
                {
                    let _ = stmt.execute(params![msg_id.as_slice()]);
                }
                let cjk_tokens = build_cjk_index_tokens(&plain_text);
                if let Ok(mut stmt) = self.conn.prepare_cached(
                    "INSERT INTO messages_fts (msg_id, conv_id, plain_text, cjk_tokens) VALUES (?1, ?2, ?3, ?4)",
                ) {
                    let _ = stmt.execute(params![
                        msg_id.as_slice(),
                        conv_id.as_slice(),
                        plain_text,
                        cjk_tokens
                    ]);
                }
            }
            FtsPendingOp::DeleteMsg(msg_id) => {
                if let Ok(mut stmt) = self
                    .conn
                    .prepare_cached("DELETE FROM messages_fts WHERE msg_id = ?1")
                {
                    let _ = stmt.execute(params![msg_id.as_slice()]);
                }
            }
            FtsPendingOp::DeleteConv(conv_id) => {
                if let Ok(mut stmt) = self
                    .conn
                    .prepare_cached("DELETE FROM messages_fts WHERE conv_id = ?1")
                {
                    let _ = stmt.execute(params![conv_id.as_slice()]);
                }
            }
        }
    }
}

pub struct BlinkStore {
    conn: Mutex<Connection>,
    fts: Arc<(Mutex<FtsState>, Condvar)>,
    storage_cipher: Option<Arc<ChaCha20Poly1305>>,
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

    fn enqueue_or_apply_fts(&self, op: FtsPendingOp) {
        let mut state = self.fts.0.lock();
        if state.ready {
            state.apply_op(op);
        } else {
            state.pending.push(op);
        }
    }

    /// Persist an epoch key and retain a bounded window of recent epochs per group.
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
            if !Self::is_sealed_blob(&sealed) {
                return Err(BlinkError::Crypto("unsealed group key".into()));
            }
            let plain = Self::open_bytes_with_cipher(self.storage_cipher.as_deref(), &sealed)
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

    fn is_sealed_blob(stored: &[u8]) -> bool {
        stored.first() == Some(&SEAL_TAG_CHACHA20) && stored.len() >= 1 + SEAL_NONCE_LEN + SEAL_TAG_LEN
    }

    fn seal_bytes_with_cipher(
        cipher: Option<&ChaCha20Poly1305>,
        plain: &[u8],
    ) -> BlinkResult<Vec<u8>> {
        let Some(cipher) = cipher else {
            let mut out = Vec::with_capacity(1 + plain.len());
            out.push(SEAL_TAG_PLAIN);
            out.extend_from_slice(plain);
            return Ok(out);
        };
        let mut nonce_bytes = [0u8; SEAL_NONCE_LEN];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let mut out = Vec::with_capacity(1 + SEAL_NONCE_LEN + plain.len() + SEAL_TAG_LEN);
        out.push(SEAL_TAG_CHACHA20);
        out.extend_from_slice(&nonce_bytes);
        let start = out.len();
        out.extend_from_slice(plain);
        let tag = cipher
            .encrypt_in_place_detached(Nonce::from_slice(&nonce_bytes), b"", &mut out[start..])
            .map_err(|e| BlinkError::Crypto(format!("storage encrypt failed: {e}")))?;
        out.extend_from_slice(&tag);
        Ok(out)
    }

    fn seal_bytes(&self, plain: &[u8]) -> BlinkResult<Vec<u8>> {
        Self::seal_bytes_with_cipher(self.storage_cipher.as_deref(), plain)
    }

    fn open_bytes_with_cipher(cipher: Option<&ChaCha20Poly1305>, stored: &[u8]) -> Option<Vec<u8>> {
        let (&tag, rest) = stored.split_first()?;
        match tag {
            SEAL_TAG_PLAIN => Some(rest.to_vec()),
            SEAL_TAG_CHACHA20 => {
                let cipher = cipher?;
                if rest.len() < SEAL_NONCE_LEN + SEAL_TAG_LEN {
                    return None;
                }
                cipher
                    .decrypt(Nonce::from_slice(&rest[..SEAL_NONCE_LEN]), &rest[SEAL_NONCE_LEN..])
                    .ok()
            }
            _ => None,
        }
    }

    fn open_text_opt_with_cipher(cipher: Option<&ChaCha20Poly1305>, stored: &[u8]) -> Option<String> {
        Self::open_bytes_with_cipher(cipher, stored).and_then(|v| String::from_utf8(v).ok())
    }

    fn open_text(&self, stored: &[u8]) -> String {
        Self::open_text_opt_with_cipher(self.storage_cipher.as_deref(), stored).unwrap_or_default()
    }

    fn decode_body(&self, raw_body: &[u8], deleted_at: Option<u64>) -> MessageBody {
        if let Some(plain) = Self::open_bytes_with_cipher(self.storage_cipher.as_deref(), raw_body) {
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

    fn convert_legacy_v1_value(val: Value) -> Vec<u8> {
        match val {
            Value::Blob(b) => {
                if matches!(b.first(), Some(&SEAL_TAG_PLAIN | &SEAL_TAG_CHACHA20)) {
                    b
                } else {
                    let mut out = Vec::with_capacity(1 + b.len());
                    out.push(SEAL_TAG_PLAIN);
                    out.extend_from_slice(&b);
                    out
                }
            }
            Value::Text(s) => {
                if let Some(rest) = s.strip_prefix(LEGACY_ENC_PREFIX) {
                    if let Some((nonce_hex, ct_hex)) = rest.split_once(':') {
                        if let (Ok(nb), Ok(ct)) = (hex::decode(nonce_hex), hex::decode(ct_hex)) {
                            if nb.len() == SEAL_NONCE_LEN {
                                let mut out = Vec::with_capacity(1 + nb.len() + ct.len());
                                out.push(SEAL_TAG_CHACHA20);
                                out.extend_from_slice(&nb);
                                out.extend_from_slice(&ct);
                                return out;
                            }
                        }
                    }
                }
                let mut out = Vec::with_capacity(1 + s.len());
                out.push(SEAL_TAG_PLAIN);
                out.extend_from_slice(s.as_bytes());
                out
            }
            _ => vec![SEAL_TAG_PLAIN],
        }
    }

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

    fn migrate_to_v2(conn: &mut Connection, cipher: Option<&ChaCha20Poly1305>) -> BlinkResult<()> {
        conn.execute_batch("PRAGMA foreign_keys = OFF;")
            .map_err(|e| BlinkError::Storage(format!("disable fk failed: {e}")))?;
        let result = (|| -> BlinkResult<()> {
            let tx = conn
                .transaction()
                .map_err(|e| BlinkError::Storage(e.to_string()))?;

            if Self::table_exists(&tx, "conversations")? {
                let cols = Self::table_columns(&tx, "conversations")?;
                if !cols.contains_key("last_preview") {
                    tx.execute("ALTER TABLE conversations ADD COLUMN last_preview BLOB", [])
                        .map_err(|e| BlinkError::Storage(format!("conversations v2 failed: {e}")))?;
                }
            }

            if Self::table_exists(&tx, "group_keys")? {
                let cols = Self::table_columns(&tx, "group_keys")?;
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
                        ins.execute(params![cid, epoch, Self::convert_legacy_v1_value(raw)])
                            .map_err(|e| BlinkError::Storage(e.to_string()))?;
                    }
                }
            }

            let mut latest_previews: HashMap<Vec<u8>, (i64, String)> = HashMap::new();
            if Self::table_exists(&tx, "messages")? {
                let cols = Self::table_columns(&tx, "messages")?;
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
                        let body_blob = Self::convert_legacy_v1_value(raw);
                        let mut blob_hash: Option<[u8; 32]> = None;
                        if let Some(plain) = Self::open_bytes_with_cipher(cipher, &body_blob) {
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

            if !latest_previews.is_empty() && Self::table_exists(&tx, "conversations")? {
                let mut upd = tx
                    .prepare("UPDATE conversations SET last_preview = ?1 WHERE conv_id = ?2")
                    .map_err(|e| BlinkError::Storage(e.to_string()))?;
                for (cid, (_hlc, preview)) in latest_previews {
                    let sealed = Self::seal_bytes_with_cipher(cipher, preview.as_bytes())?;
                    upd.execute(params![sealed, cid])
                        .map_err(|e| BlinkError::Storage(e.to_string()))?;
                }
            }

            if Self::table_exists(&tx, "message_reactions")? {
                let has_messages = Self::table_exists(&tx, "messages")?;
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

            if Self::table_exists(&tx, "blobs")? {
                let cols = Self::table_columns(&tx, "blobs")?;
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

            if Self::table_exists(&tx, "clipboard_items")? {
                let cols = Self::table_columns(&tx, "clipboard_items")?;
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
                        ins.execute(params![iid, h, src, ctype, Self::convert_legacy_v1_value(raw), bh, created])
                            .map_err(|e| BlinkError::Storage(e.to_string()))?;
                    }
                }
            }

            if Self::table_exists(&tx, "totp_entries")? {
                let cols = Self::table_columns(&tx, "totp_entries")?;
                let needs_rebuild = cols
                    .get("sealed_payload")
                    .map(|c| c.0 != "BLOB")
                    .unwrap_or(true);
                if needs_rebuild {
                    let rows: Vec<(Vec<u8>, i64, Vec<u8>, i64, Value)> = {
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
                        ins.execute(params![eid, hlc, by, del, Self::convert_legacy_v1_value(raw)])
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

    fn hydrate_fts_from_conn(
        src: &Connection,
        fts_conn: &mut Connection,
        cipher: Option<&ChaCha20Poly1305>,
    ) -> BlinkResult<()> {
        let fts_tx = fts_conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        {
            let mut fts_stmt = fts_tx
                .prepare("INSERT INTO messages_fts (msg_id, conv_id, plain_text, cjk_tokens) VALUES (?1, ?2, ?3, ?4)")
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            let mut stmt = src
                .prepare("SELECT msg_id, conv_id, body_blob FROM messages WHERE deleted_at IS NULL")
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |row| {
                    let mid_b: Vec<u8> = row.get(0)?;
                    let cid_b: Vec<u8> = row.get(1)?;
                    let raw_body: Vec<u8> = row.get(2)?;
                    Ok((mid_b, cid_b, raw_body))
                })
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            for r in rows {
                let (mid_b, cid_b, raw_body) = r.map_err(|e| BlinkError::Storage(e.to_string()))?;
                let Some(plain) = Self::open_bytes_with_cipher(cipher, &raw_body) else {
                    continue;
                };
                if let Ok(body) = serde_json::from_slice::<MessageBody>(&plain) {
                    if !matches!(body, MessageBody::Recalled) {
                        let text = body.plain_text();
                        let cjk = build_cjk_index_tokens(&text);
                        let _ = fts_stmt.execute(params![mid_b, cid_b, text, cjk]);
                    }
                }
            }
        }
        fts_tx
            .commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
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
            Self::migrate_to_v2(&mut conn, storage_cipher.as_deref())?;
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

    pub fn upsert_device(&self, dev: &DeviceInfo) -> BlinkResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO devices (device_id, nickname, ed25519_pub, x25519_pub, trust_level, is_self, os_name, last_ip, port, last_seen_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(device_id) DO UPDATE SET
                nickname = excluded.nickname,
                ed25519_pub = CASE WHEN devices.ed25519_pub = zeroblob(32)
                    THEN excluded.ed25519_pub ELSE devices.ed25519_pub END,
                x25519_pub = CASE WHEN devices.x25519_pub = zeroblob(32)
                    THEN excluded.x25519_pub ELSE devices.x25519_pub END,
                trust_level = MAX(devices.trust_level, excluded.trust_level),
                os_name = excluded.os_name,
                last_ip = COALESCE(excluded.last_ip, devices.last_ip),
                port = CASE WHEN excluded.port > 0 THEN excluded.port ELSE devices.port END,
                last_seen_at = excluded.last_seen_at",
            params![
                dev.device_id.as_bytes().as_slice(),
                dev.nickname,
                dev.ed25519_pub.as_slice(),
                dev.x25519_pub.as_slice(),
                dev.trust_level as i64,
                i64::from(dev.is_self),
                dev.os.as_str(),
                dev.last_ip,
                dev.port as i64,
                dev.last_seen_at as i64,
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn device_name_override(&self, id: DeviceId) -> BlinkResult<Option<String>> {
        self.conn
            .lock()
            .query_row(
                "SELECT name FROM local_device_names WHERE device_id = ?1",
                [id.as_bytes().as_slice()],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| BlinkError::Storage(e.to_string()))
    }

    pub fn set_local_name(&self, id: DeviceId, name: &str, custom: bool) -> BlinkResult<()> {
        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let key = id.as_bytes().as_slice();
        tx.execute(
            "UPDATE devices SET nickname = ?2 WHERE device_id = ?1 AND is_self = 1",
            params![key, name],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        if custom {
            tx.execute(
                "INSERT OR REPLACE INTO local_device_names VALUES (?1, ?2)",
                params![key, name],
            )
        } else {
            tx.execute("DELETE FROM local_device_names WHERE device_id = ?1", [key])
        }
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.commit().map_err(|e| BlinkError::Storage(e.to_string()))
    }

    pub fn set_device_trust(&self, device_id: DeviceId, level: TrustLevel) -> BlinkResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE devices SET trust_level = ?1 WHERE device_id = ?2",
            params![level as i64, device_id.as_bytes().as_slice()],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn delete_device(&self, device_id: DeviceId) -> BlinkResult<()> {
        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let is_self: Option<i64> = tx
            .query_row(
                "SELECT is_self FROM devices WHERE device_id = ?1",
                params![device_id.as_bytes().as_slice()],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        if is_self == Some(1) {
            return Err(BlinkError::PermissionDenied(
                "cannot delete local self device".into(),
            ));
        }
        tx.execute(
            "DELETE FROM conversation_members WHERE device_id = ?1",
            params![device_id.as_bytes().as_slice()],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.execute(
            "DELETE FROM devices WHERE device_id = ?1 AND is_self = 0",
            params![device_id.as_bytes().as_slice()],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn get_device(&self, device_id: DeviceId) -> BlinkResult<Option<DeviceInfo>> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT device_id, nickname, ed25519_pub, x25519_pub, trust_level, is_self, os_name, last_ip, port, last_seen_at
             FROM devices WHERE device_id = ?1",
            params![device_id.as_bytes().as_slice()],
            Self::row_to_device,
        )
        .optional()
        .map_err(|e| BlinkError::Storage(e.to_string()))
    }

    pub fn list_devices(&self) -> BlinkResult<Vec<DeviceInfo>> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare(
                "SELECT device_id, nickname, ed25519_pub, x25519_pub, trust_level, is_self, os_name, last_ip, port, last_seen_at
                 FROM devices ORDER BY is_self DESC, last_seen_at DESC",
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], Self::row_to_device)
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| BlinkError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    fn row_to_device(row: &rusqlite::Row<'_>) -> rusqlite::Result<DeviceInfo> {
        let did_b: Vec<u8> = row.get(0)?;
        let ed_b: Vec<u8> = row.get(2)?;
        let x_b: Vec<u8> = row.get(3)?;
        let os_str: String = row.get(6)?;
        Ok(DeviceInfo {
            device_id: DeviceId::from_slice(&did_b).unwrap_or(DeviceId([0u8; 32])),
            nickname: row.get(1)?,
            ed25519_pub: ed_b.try_into().unwrap_or([0u8; 32]),
            x25519_pub: x_b.try_into().unwrap_or([0u8; 32]),
            trust_level: TrustLevel::from_i64(row.get(4)?),
            is_self: row.get::<_, i64>(5)? != 0,
            os: PlatformOs::parse_str(&os_str),
            last_ip: row.get(7)?,
            port: row.get::<_, i64>(8)? as u16,
            last_seen_at: row.get::<_, i64>(9)? as u64,
            online: false,
        })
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
                i64::from(conv.pinned),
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
            .and_then(|b| Self::open_text_opt_with_cipher(storage_cipher, b));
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
                 ORDER BY c.pinned DESC, c.last_msg_hlc DESC, c.updated_at DESC",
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

    fn attach_reactions_batch_locked(conn: &Connection, msgs: &mut [MessageView]) -> BlinkResult<()> {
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

    /// Full-text search via SQLite FTS5 powering Ctrl/Cmd+K command palette.
    pub fn search_messages(&self, query: &str, limit: u32) -> BlinkResult<Vec<SearchHit>> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        // Wait for async hydration if needed, then query FTS5 and release before locking `conn`.
        let raw_hits: Vec<(MessageId, ConversationId, String)> = {
            let (lock, cvar) = &*self.fts;
            let mut state = lock.lock();
            while !state.ready {
                cvar.wait(&mut state);
            }
            let mut stmt = state
                .conn
                .prepare_cached(
                    "SELECT f.msg_id, f.conv_id, snippet(messages_fts, 2, '[', ']', '...', 12)
                     FROM messages_fts f
                     WHERE messages_fts MATCH ?1
                     LIMIT ?2",
                )
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            let run_query = |stmt: &mut rusqlite::CachedStatement<'_>, expr: &str| {
                let rows = stmt.query_map(params![expr, limit as i64], |row| {
                    Ok((
                        row.get::<_, Vec<u8>>(0)?,
                        row.get::<_, Vec<u8>>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                })?;
                rows.collect::<rusqlite::Result<Vec<_>>>()
            };
            let matched = if let Some(cjk_expr) = build_cjk_fts_query(q) {
                run_query(&mut stmt, &cjk_expr)
                    .map_err(|e| BlinkError::Storage(e.to_string()))?
            } else {
                match run_query(&mut stmt, q) {
                    Ok(v) => v,
                    Err(_) => {
                        let escaped = format!("\"{}\"", q.replace('"', "\"\""));
                        run_query(&mut stmt, &escaped)
                            .map_err(|e| BlinkError::Storage(e.to_string()))?
                    }
                }
            };
            matched
                .into_iter()
                .filter_map(|(mid_b, cid_b, snippet)| {
                    let msg_id = MessageId::from_slice(&mid_b).ok()?;
                    let conv_id = ConversationId::from_slice(&cid_b).ok()?;
                    Some((msg_id, conv_id, snippet))
                })
                .collect()
        };
        if raw_hits.is_empty() {
            return Ok(Vec::new());
        }
        let mut hlc_map: HashMap<MessageId, u64> = HashMap::with_capacity(raw_hits.len());
        {
            let conn = self.conn.lock();
            for chunk in raw_hits.chunks(500) {
                let placeholders = vec!["?"; chunk.len()].join(",");
                let sql = format!("SELECT msg_id, hlc_ts FROM messages WHERE msg_id IN ({placeholders})");
                let mut stmt = conn
                    .prepare(&sql)
                    .map_err(|e| BlinkError::Storage(e.to_string()))?;
                let slices: Vec<&[u8]> = chunk.iter().map(|(mid, _, _)| mid.as_bytes().as_slice()).collect();
                let bind: Vec<&dyn rusqlite::ToSql> = slices.iter().map(|s| s as &dyn rusqlite::ToSql).collect();
                if let Ok(rows) = stmt.query_map(bind.as_slice(), |r| {
                    let mid_b: Vec<u8> = r.get(0)?;
                    let hlc: i64 = r.get(1)?;
                    Ok((mid_b, hlc as u64))
                }) {
                    for (mid_b, hlc) in rows.flatten() {
                        if let Ok(mid) = MessageId::from_slice(&mid_b) {
                            hlc_map.insert(mid, hlc);
                        }
                    }
                };
            }
        }
        Ok(raw_hits
            .into_iter()
            .map(|(msg_id, conv_id, snippet)| SearchHit {
                hlc_ts: HlcTimestamp(hlc_map.get(&msg_id).copied().unwrap_or(0)),
                msg_id,
                conv_id,
                snippet,
            })
            .collect())
    }

    /// Content-addressed blob upsert & LAN instant deduplication lookup (defaults to unmanaged/external).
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

    pub fn incremental_vacuum(&self, pages: u32) -> BlinkResult<()> {
        let conn = self.conn.lock();
        conn.execute_batch(&format!("PRAGMA incremental_vacuum({pages});"))
            .map_err(|e| BlinkError::Storage(e.to_string()))
    }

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

    fn decode_message(&self, row: &rusqlite::Row<'_>) -> rusqlite::Result<MessageView> {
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

    fn require_encrypted_totp(&self) -> BlinkResult<()> {
        if !self.is_encrypted() {
            return Err(BlinkError::Crypto(
                "totp vault requires encrypted storage".into(),
            ));
        }
        Ok(())
    }

    fn decode_totp_row(
        &self,
        id_bytes: Vec<u8>,
        updated_hlc: i64,
        updated_by_bytes: Vec<u8>,
        deleted: i64,
        sealed: Vec<u8>,
    ) -> BlinkResult<TotpEntry> {
        if !Self::is_sealed_blob(&sealed) {
            return Err(BlinkError::Crypto("unsealed totp entry".into()));
        }
        let id: [u8; 16] = id_bytes
            .try_into()
            .map_err(|_| BlinkError::Storage("invalid totp entry_id length".into()))?;
        let updated_by = DeviceId::from_slice(&updated_by_bytes)
            .map_err(|_| BlinkError::Storage("invalid totp updated_by length".into()))?;
        let plain = Self::open_bytes_with_cipher(self.storage_cipher.as_deref(), &sealed)
            .ok_or_else(|| BlinkError::Crypto("cannot decrypt totp entry".into()))?;
        let payload: TotpEntryPayload = serde_json::from_slice(&plain)
            .map_err(|_| BlinkError::Crypto("cannot decrypt totp entry".into()))?;
        Ok(TotpEntry {
            id,
            payload,
            updated_at: HlcTimestamp(updated_hlc as u64),
            updated_by,
            deleted: deleted != 0,
        })
    }

    /// Insert or replace a TOTP entry using LWW ordering `(updated_hlc, updated_by)`.
    /// Returns `true` if the local row was inserted or updated.
    pub fn upsert_totp_entry(&self, entry: &TotpEntry) -> BlinkResult<bool> {
        self.require_encrypted_totp()?;
        let json = serde_json::to_vec(&entry.payload)
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let sealed = self.seal_bytes(&json)?;
        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let existing: Option<(i64, Vec<u8>)> = tx
            .query_row(
                "SELECT updated_hlc, updated_by FROM totp_entries WHERE entry_id = ?1",
                params![entry.id.as_slice()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        if let Some((cur_hlc, cur_by)) = existing {
            let incoming_key = (entry.updated_at.as_u64(), entry.updated_by.as_bytes().as_slice());
            let existing_key = (cur_hlc as u64, cur_by.as_slice());
            if incoming_key <= existing_key {
                return Ok(false);
            }
        }
        tx.execute(
            "INSERT INTO totp_entries (entry_id, updated_hlc, updated_by, deleted, sealed_payload)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(entry_id) DO UPDATE SET
               updated_hlc = excluded.updated_hlc,
               updated_by = excluded.updated_by,
               deleted = excluded.deleted,
               sealed_payload = excluded.sealed_payload",
            params![
                entry.id.as_slice(),
                entry.updated_at.as_u64() as i64,
                entry.updated_by.as_bytes().as_slice(),
                if entry.deleted { 1i64 } else { 0i64 },
                sealed,
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(true)
    }

    pub fn get_totp_entry(&self, id: [u8; 16]) -> BlinkResult<Option<TotpEntry>> {
        self.require_encrypted_totp()?;
        let conn = self.conn.lock();
        let row: Option<(Vec<u8>, i64, Vec<u8>, i64, Vec<u8>)> = conn
            .query_row(
                "SELECT entry_id, updated_hlc, updated_by, deleted, sealed_payload
                 FROM totp_entries WHERE entry_id = ?1",
                params![id.as_slice()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        row.map(|(a, b, c, d, e)| self.decode_totp_row(a, b, c, d, e))
            .transpose()
    }

    pub fn list_totp_entries(&self, include_deleted: bool) -> BlinkResult<Vec<TotpEntry>> {
        self.require_encrypted_totp()?;
        let conn = self.conn.lock();
        let sql = if include_deleted {
            "SELECT entry_id, updated_hlc, updated_by, deleted, sealed_payload FROM totp_entries"
        } else {
            "SELECT entry_id, updated_hlc, updated_by, deleted, sealed_payload FROM totp_entries WHERE deleted = 0"
        };
        let mut stmt = conn
            .prepare(sql)
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, Vec<u8>>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, Vec<u8>>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, Vec<u8>>(4)?,
                ))
            })
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            let (a, b, c, d, e) = r.map_err(|e| BlinkError::Storage(e.to_string()))?;
            out.push(self.decode_totp_row(a, b, c, d, e)?);
        }
        Ok(out)
    }

    pub fn list_totp_versions(&self) -> BlinkResult<Vec<TotpVersionDigest>> {
        self.require_encrypted_totp()?;
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare("SELECT entry_id, updated_hlc, updated_by FROM totp_entries")
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, Vec<u8>>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, Vec<u8>>(2)?,
                ))
            })
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            let (id_bytes, hlc, by_bytes) = r.map_err(|e| BlinkError::Storage(e.to_string()))?;
            let entry_id: [u8; 16] = id_bytes
                .try_into()
                .map_err(|_| BlinkError::Storage("invalid totp entry_id length".into()))?;
            let updated_by = DeviceId::from_slice(&by_bytes)
                .map_err(|_| BlinkError::Storage("invalid totp updated_by length".into()))?;
            out.push(TotpVersionDigest {
                entry_id,
                updated_hlc: HlcTimestamp(hlc as u64),
                updated_by,
            });
        }
        Ok(out)
    }

    fn row_to_self_cluster_roster_entry(
        row: &rusqlite::Row<'_>,
    ) -> rusqlite::Result<SelfClusterRosterEntry> {
        let dev_b: Vec<u8> = row.get(0)?;
        let nickname: String = row.get(1)?;
        let ed_b: Vec<u8> = row.get(2)?;
        let x_b: Vec<u8> = row.get(3)?;
        let os_name: String = row.get(4)?;
        let last_ip: Option<String> = row.get(5)?;
        let port: i64 = row.get(6)?;
        let updated_hlc: i64 = row.get(7)?;
        let revoked: i64 = row.get(8)?;
        let actor_b: Vec<u8> = row.get(9)?;
        let to_arr = |b: Vec<u8>| -> rusqlite::Result<[u8; 32]> {
            b.try_into().map_err(|_| rusqlite::Error::InvalidQuery)
        };
        Ok(SelfClusterRosterEntry {
            device_id: DeviceId(to_arr(dev_b)?),
            nickname,
            ed25519_pub: to_arr(ed_b)?,
            x25519_pub: to_arr(x_b)?,
            os: PlatformOs::parse_str(&os_name),
            last_ip,
            port: u16::try_from(port).unwrap_or(0),
            updated_hlc: HlcTimestamp(updated_hlc as u64),
            revoked: revoked != 0,
            actor_device_id: DeviceId(to_arr(actor_b)?),
        })
    }

    pub fn get_self_cluster_roster_entry(
        &self,
        device_id: DeviceId,
    ) -> BlinkResult<Option<SelfClusterRosterEntry>> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT device_id, nickname, ed25519_pub, x25519_pub, os_name, last_ip, port, updated_hlc, revoked, actor_device_id
             FROM self_cluster_roster WHERE device_id = ?1",
            params![device_id.as_bytes().as_slice()],
            Self::row_to_self_cluster_roster_entry,
        )
        .optional()
        .map_err(|e| BlinkError::Storage(e.to_string()))
    }

    pub fn list_self_cluster_roster(&self) -> BlinkResult<Vec<SelfClusterRosterEntry>> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare(
                "SELECT device_id, nickname, ed25519_pub, x25519_pub, os_name, last_ip, port, updated_hlc, revoked, actor_device_id
                 FROM self_cluster_roster",
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], Self::row_to_self_cluster_roster_entry)
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| BlinkError::Storage(e.to_string()))?);
        }
        Ok(out)
    }

    /// Insert or update a `SelfCluster` roster record using HLC LWW ordering.
    /// Ties on `updated_hlc` favor `revoked = true` so removals never lose to concurrent adds.
    /// Returns `true` if the stored record was created or updated.
    pub fn upsert_self_cluster_roster_entry(
        &self,
        entry: &SelfClusterRosterEntry,
    ) -> BlinkResult<bool> {
        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let existing: Option<(i64, i64)> = tx
            .query_row(
                "SELECT updated_hlc, revoked FROM self_cluster_roster WHERE device_id = ?1",
                params![entry.device_id.as_bytes().as_slice()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        if let Some((cur_hlc, cur_revoked)) = existing {
            let incoming_key = (entry.updated_hlc.as_u64(), entry.revoked);
            let existing_key = (cur_hlc as u64, cur_revoked != 0);
            if incoming_key <= existing_key {
                return Ok(false);
            }
        }
        tx.execute(
            "INSERT INTO self_cluster_roster (device_id, nickname, ed25519_pub, x25519_pub, os_name, last_ip, port, updated_hlc, revoked, actor_device_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(device_id) DO UPDATE SET
                nickname = excluded.nickname,
                ed25519_pub = excluded.ed25519_pub,
                x25519_pub = excluded.x25519_pub,
                os_name = excluded.os_name,
                last_ip = excluded.last_ip,
                port = excluded.port,
                updated_hlc = excluded.updated_hlc,
                revoked = excluded.revoked,
                actor_device_id = excluded.actor_device_id",
            params![
                entry.device_id.as_bytes().as_slice(),
                entry.nickname,
                entry.ed25519_pub.as_slice(),
                entry.x25519_pub.as_slice(),
                entry.os.as_str(),
                entry.last_ip,
                i64::from(entry.port),
                entry.updated_hlc.as_u64() as i64,
                i64::from(entry.revoked),
                entry.actor_device_id.as_bytes().as_slice(),
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_offer_preserves_cache_but_new_transfer_resets_progress() {
        let store = BlinkStore::open_in_memory().unwrap();
        let mut record = BlobRecord {
            blake3_hash: [8; 32],
            file_name: "report.pdf".into(),
            size_bytes: 600_000,
            mime_type: "application/pdf".into(),
            local_path: Some("first/report.pdf".into()),
            received_chunks: 2,
            total_chunks: 2,
        };
        store.upsert_blob(&record).unwrap();
        record.local_path = None;
        record.received_chunks = 0;
        store.upsert_blob(&record).unwrap();
        let saved = store.find_blob(&record.blake3_hash).unwrap().unwrap();
        assert_eq!(saved.received_chunks, 2);
        assert_eq!(saved.local_path.as_deref(), Some("first/report.pdf"));

        // The local file was removed. A partial replacement must not be
        // offered to the Android document picker as a completed download.
        record.local_path = Some("second/report.pdf".into());
        store.upsert_blob(&record).unwrap();
        let restarted = store.find_blob(&record.blake3_hash).unwrap().unwrap();
        assert_eq!(restarted.local_path, record.local_path);
        assert_eq!(restarted.received_chunks, 0);
        assert_eq!(restarted.total_chunks, 2);
    }

    #[test]
    fn discovery_placeholder_is_filled_once_and_keeps_the_peer_keys() {
        let store = BlinkStore::open_in_memory().unwrap();
        let mut peer = DeviceInfo {
            device_id: DeviceId::from_ed25519_pub(&[7; 32]),
            nickname: "phone".into(),
            ed25519_pub: [0; 32],
            x25519_pub: [0; 32],
            trust_level: TrustLevel::Unverified,
            is_self: false,
            os: PlatformOs::Android,
            last_ip: None,
            port: 12345,
            last_seen_at: 1,
            online: true,
        };
        store.upsert_device(&peer).unwrap();
        peer.ed25519_pub = [7; 32];
        peer.x25519_pub = [8; 32];
        store.upsert_device(&peer).unwrap();
        peer.ed25519_pub = [0; 32];
        peer.x25519_pub = [0; 32];
        store.upsert_device(&peer).unwrap();
        let saved = store.get_device(peer.device_id).unwrap().unwrap();
        assert_eq!(saved.ed25519_pub, [7; 32]);
        assert_eq!(saved.x25519_pub, [8; 32]);
    }

    #[test]
    fn store_messages_fts_search_and_recall() {
        let store = BlinkStore::open_in_memory().unwrap();
        let dev = DeviceId::from_ed25519_pub(&[9u8; 32]);
        let conv_id = ConversationId::new_group();
        store
            .upsert_conversation(&ConversationSummary {
                conv_id,
                conv_type: ConversationType::Group,
                title: "LAN Dev Group".into(),
                current_epoch: 1,
                pinned: false,
                muted: false,
                unread_count: 0,
                last_msg_hlc: HlcTimestamp::new(100, 0),
                last_preview: None,
                updated_at: 100,
            })
            .unwrap();

        let msg_id = MessageId::new();
        store
            .insert_message(
                &MessageView {
                    msg_id,
                    conv_id,
                    sender_id: dev,
                    hlc_ts: HlcTimestamp::new(200, 1),
                    epoch: 1,
                    msg_type: MsgType::Text,
                    reply_to_id: None,
                    body: MessageBody::Text {
                        text: "BlinkIM QUIC multipath test".into(),
                        mentions: vec![],
                    },
                    state: DeliveryState::Sent,
                    edited_at: None,
                    deleted_at: None,
                    reactions: BTreeMap::new(),
                },
                false,
            )
            .unwrap();

        let hits = store.search_messages("QUIC", 10).unwrap();
        store
            .mark_conversation_read(conv_id, dev, HlcTimestamp::new(201, 0))
            .unwrap();
        assert_eq!(
            store.list_messages(conv_id, None, 1).unwrap()[0].state,
            DeliveryState::Sent
        );
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].msg_id, msg_id);

        store.add_reaction(msg_id, dev, "🔥").unwrap();
        let msgs = store.list_messages(conv_id, None, 20).unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].reactions.get("🔥").unwrap().len(), 1);

        store.recall_message(msg_id).unwrap();
        assert!(store.search_messages("QUIC", 10).unwrap().is_empty());
        let after = store.list_messages(conv_id, None, 20).unwrap();
        assert!(matches!(after[0].body, MessageBody::Recalled));
    }

    #[test]
    fn at_rest_encryption_hides_plaintext_on_disk_while_fts_works() {
        let tmp = std::env::temp_dir().join(format!("blinkim_enc_test_{}.db", current_wall_ms()));
        let key = [42u8; 32];
        let secret = "TOP_SECRET_LAN_PAYLOAD_991827";
        let dev = DeviceId::from_ed25519_pub(&[3u8; 32]);
        let conv_id = ConversationId::new_group();

        {
            let store = BlinkStore::open_with_key(&tmp, key).unwrap();
            assert!(store.is_encrypted());
            store
                .upsert_conversation(&ConversationSummary {
                    conv_id,
                    conv_type: ConversationType::Group,
                    title: "Encrypted Test".into(),
                    current_epoch: 1,
                    pinned: false,
                    muted: false,
                    unread_count: 0,
                    last_msg_hlc: HlcTimestamp::new(100, 0),
                    last_preview: None,
                    updated_at: 100,
                })
                .unwrap();
            store
                .insert_message(
                    &MessageView {
                        msg_id: MessageId::new(),
                        conv_id,
                        sender_id: dev,
                        hlc_ts: HlcTimestamp::new(200, 1),
                        epoch: 1,
                        msg_type: MsgType::Text,
                        reply_to_id: None,
                        body: MessageBody::Text {
                            text: secret.into(),
                            mentions: vec![],
                        },
                        state: DeliveryState::Sent,
                        edited_at: None,
                        deleted_at: None,
                        reactions: BTreeMap::new(),
                    },
                    false,
                )
                .unwrap();
        }

        let raw_db = std::fs::read(&tmp).unwrap();
        let needle = secret.as_bytes();
        assert!(
            !raw_db.windows(needle.len()).any(|w| w == needle),
            "plaintext leaked into sqlite db file!"
        );

        let reopened = BlinkStore::open_with_key(&tmp, key).unwrap();
        let msgs = reopened.list_messages(conv_id, None, 10).unwrap();
        assert_eq!(msgs.len(), 1);
        assert_eq!(msgs[0].body.plain_text(), secret);
        let hits = reopened
            .search_messages("TOP_SECRET_LAN_PAYLOAD_991827", 5)
            .unwrap();
        assert_eq!(hits.len(), 1);

        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(tmp.with_extension("db-wal"));
        let _ = std::fs::remove_file(tmp.with_extension("db-shm"));
    }

    #[test]
    fn group_keys_retain_bounded_epochs_and_migrate_legacy_schema() {
        let tmp = std::env::temp_dir().join(format!("blinkim_gkey_mig_{}.db", current_wall_ms()));
        let storage_key = [11u8; 32];
        let conv_id = ConversationId::new_group();

        // Simulate legacy single-PK group_keys table
        {
            let conn = Connection::open(&tmp).unwrap();
            conn.execute_batch(
                "CREATE TABLE conversations (
                    conv_id BLOB PRIMARY KEY, conv_type INTEGER NOT NULL, title TEXT NOT NULL,
                    current_epoch INTEGER NOT NULL DEFAULT 0, pinned INTEGER NOT NULL DEFAULT 0,
                    muted INTEGER NOT NULL DEFAULT 0, unread_count INTEGER NOT NULL DEFAULT 0,
                    last_msg_hlc INTEGER NOT NULL DEFAULT 0, updated_at INTEGER NOT NULL
                );
                CREATE TABLE group_keys (
                    conv_id BLOB PRIMARY KEY REFERENCES conversations(conv_id) ON DELETE CASCADE,
                    epoch INTEGER NOT NULL,
                    sealed_key TEXT NOT NULL
                );",
            )
            .unwrap();
        }

        let store = BlinkStore::open_with_key(&tmp, storage_key).unwrap();
        store
            .upsert_conversation(&ConversationSummary {
                conv_id,
                conv_type: ConversationType::Group,
                title: "Migrated Group".into(),
                current_epoch: 1,
                pinned: false,
                muted: false,
                unread_count: 0,
                last_msg_hlc: HlcTimestamp::default(),
                last_preview: None,
                updated_at: 1,
            })
            .unwrap();

        let total = (MAX_RETAINED_GROUP_EPOCHS as u64) + 3;
        for ep in 1..=total {
            store.save_group_key(conv_id, ep, &[ep as u8; 32]).unwrap();
        }
        let loaded = store.load_group_keys().unwrap();
        assert_eq!(loaded.len(), MAX_RETAINED_GROUP_EPOCHS);
        assert_eq!(loaded.first().unwrap().1, 4);
        assert_eq!(loaded.last().unwrap().1, total);

        let peer = DeviceId::from_ed25519_pub(&[5u8; 32]);
        store
            .add_conversation_member(conv_id, peer, MemberRole::Member, total)
            .unwrap();
        store.queue_group_key_sync(conv_id, total, &[peer]).unwrap();
        assert!(store.has_pending_for(peer).unwrap());
        assert_eq!(store.pending_group_keys_for(peer).unwrap(), vec![(conv_id, total)]);

        // Removing the member automatically cancels pending group key sync via trigger.
        store.remove_conversation_member(conv_id, peer).unwrap();
        assert!(!store.has_pending_for(peer).unwrap());
        assert!(store.pending_group_keys_for(peer).unwrap().is_empty());

        drop(store);
        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(tmp.with_extension("db-wal"));
        let _ = std::fs::remove_file(tmp.with_extension("db-shm"));
    }

    #[test]
    fn totp_store_fail_closed_encrypted_and_lww() {
        let dev_a = DeviceId::from_ed25519_pub(&[1u8; 32]);
        let dev_b = DeviceId::from_ed25519_pub(&[2u8; 32]);
        let entry_id = [0x42u8; 16];
        let entry_v1 = TotpEntry {
            id: entry_id,
            payload: TotpEntryPayload {
                issuer: "SecretIssuer".into(),
                account: "alice@acme.test".into(),
                secret: b"SUPER_SECRET_BYTES".to_vec(),
                algorithm: blink_core::TotpAlgorithm::Sha1,
                digits: 6,
                period: 30,
                note: "work".into(),
                pinned: false,
                sort_order: 0,
                created_at_ms: 1000,
            },
            updated_at: HlcTimestamp::new(1000, 0),
            updated_by: dev_a,
            deleted: false,
        };

        // Unencrypted store refuses all TOTP operations.
        let plain_store = BlinkStore::open_in_memory().unwrap();
        assert!(plain_store.upsert_totp_entry(&entry_v1).is_err());
        assert!(plain_store.list_totp_entries(true).is_err());
        assert!(plain_store.list_totp_versions().is_err());

        // Encrypted store seals payload (secret & issuer not stored in plaintext).
        let store = BlinkStore::open_in_memory_with_key([7u8; 32]).unwrap();
        assert!(store.upsert_totp_entry(&entry_v1).unwrap());
        let raw_sealed: Vec<u8> = store
            .conn
            .lock()
            .query_row(
                "SELECT sealed_payload FROM totp_entries WHERE entry_id = ?1",
                params![entry_id.as_slice()],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(raw_sealed.first().copied(), Some(SEAL_TAG_CHACHA20));
        assert!(!raw_sealed.windows(b"SecretIssuer".len()).any(|w| w == b"SecretIssuer"));
        assert!(!raw_sealed.windows(b"alice@acme.test".len()).any(|w| w == b"alice@acme.test"));

        // Older or equal version is ignored; strictly newer version wins (including DeviceId tie-break).
        assert!(!store.upsert_totp_entry(&entry_v1).unwrap());
        let mut stale = entry_v1.clone();
        stale.updated_at = HlcTimestamp::new(999, 0);
        assert!(!store.upsert_totp_entry(&stale).unwrap());

        let mut tie_winner = entry_v1.clone();
        tie_winner.updated_by = dev_a.max(dev_b);
        if tie_winner.updated_by != entry_v1.updated_by {
            tie_winner.payload.issuer = "TieWinner".into();
            assert!(store.upsert_totp_entry(&tie_winner).unwrap());
        }

        // Tombstone hides entry when include_deleted = false, remains visible for sync digests.
        let mut tomb = entry_v1.clone();
        tomb.updated_at = HlcTimestamp::new(2000, 0);
        tomb.deleted = true;
        tomb.payload.secret.clear();
        assert!(store.upsert_totp_entry(&tomb).unwrap());
        assert!(store.list_totp_entries(false).unwrap().is_empty());
        assert_eq!(store.list_totp_entries(true).unwrap().len(), 1);
        assert_eq!(store.list_totp_versions().unwrap().len(), 1);

        // Wrong key cannot read existing file-backed TOTP entry.
        let tmp = std::env::temp_dir().join(format!("blink_totp_{}_{}.db", std::process::id(), current_wall_ms()));
        {
            let s1 = BlinkStore::open_with_key(&tmp, [9u8; 32]).unwrap();
            s1.upsert_totp_entry(&entry_v1).unwrap();
        }
        {
            let s2 = BlinkStore::open_with_key(&tmp, [10u8; 32]).unwrap();
            assert!(s2.get_totp_entry(entry_id).is_err());
        }
        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(tmp.with_extension("db-wal"));
        let _ = std::fs::remove_file(tmp.with_extension("db-shm"));
    }

    #[test]
    fn wrong_key_marks_decrypt_failed_not_recalled() {
        let tmp = std::env::temp_dir().join(format!(
            "blink_wrong_key_{}_{}.db",
            std::process::id(),
            current_wall_ms()
        ));
        let dev = DeviceId::from_ed25519_pub(&[11u8; 32]);
        let conv_id = ConversationId::new_group();
        {
            let s1 = BlinkStore::open_with_key(&tmp, [1u8; 32]).unwrap();
            s1.upsert_conversation(&ConversationSummary {
                conv_id,
                conv_type: ConversationType::Group,
                title: "KeyTest".into(),
                current_epoch: 1,
                pinned: false,
                muted: false,
                unread_count: 0,
                last_msg_hlc: HlcTimestamp::new(10, 0),
                last_preview: None,
                updated_at: 10,
            })
            .unwrap();
            s1.insert_message(
                &MessageView {
                    msg_id: MessageId::new(),
                    conv_id,
                    sender_id: dev,
                    hlc_ts: HlcTimestamp::new(10, 1),
                    epoch: 1,
                    msg_type: MsgType::Text,
                    reply_to_id: None,
                    body: MessageBody::Text {
                        text: "secret payload".into(),
                        mentions: vec![],
                    },
                    state: DeliveryState::Sent,
                    edited_at: None,
                    deleted_at: None,
                    reactions: BTreeMap::new(),
                },
                false,
            )
            .unwrap();
        }
        {
            let s2 = BlinkStore::open_with_key(&tmp, [2u8; 32]).unwrap();
            let msgs = s2.list_messages(conv_id, None, 10).unwrap();
            assert_eq!(msgs.len(), 1);
            match &msgs[0].body {
                MessageBody::System { action, .. } => assert_eq!(action, "decrypt_failed"),
                other => panic!("expected decrypt_failed system body, got {other:?}"),
            }
        }
        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(tmp.with_extension("db-wal"));
        let _ = std::fs::remove_file(tmp.with_extension("db-shm"));
    }

    #[test]
    fn batched_reactions_blobs_bitmap_and_concurrent_fts() {
        let store = std::sync::Arc::new(BlinkStore::open_in_memory().unwrap());
        let dev_a = DeviceId::from_ed25519_pub(&[21u8; 32]);
        let dev_b = DeviceId::from_ed25519_pub(&[22u8; 32]);
        let conv_id = ConversationId::new_group();
        store
            .upsert_conversation(&ConversationSummary {
                conv_id,
                conv_type: ConversationType::Group,
                title: "BatchTest".into(),
                current_epoch: 1,
                pinned: false,
                muted: false,
                unread_count: 0,
                last_msg_hlc: HlcTimestamp::new(1, 0),
                last_preview: None,
                updated_at: 1,
            })
            .unwrap();

        let m1 = MessageId::new();
        let m2 = MessageId::new();
        for (idx, mid) in [(10u64, m1), (20u64, m2)] {
            store
                .insert_message(
                    &MessageView {
                        msg_id: mid,
                        conv_id,
                        sender_id: dev_a,
                        hlc_ts: HlcTimestamp::new(idx, 1),
                        epoch: 1,
                        msg_type: MsgType::Text,
                        reply_to_id: None,
                        body: MessageBody::Text {
                            text: format!("alpha-beta:msg {idx}"),
                            mentions: vec![],
                        },
                        state: DeliveryState::Sent,
                        edited_at: None,
                        deleted_at: None,
                        reactions: BTreeMap::new(),
                    },
                    false,
                )
                .unwrap();
        }
        store.add_reaction(m1, dev_a, "👍").unwrap();
        store.add_reaction(m1, dev_b, "👍").unwrap();
        store.add_reaction(m2, dev_b, "🔥").unwrap();

        let listed = store.list_messages(conv_id, None, 10).unwrap();
        let r1 = listed.iter().find(|m| m.msg_id == m1).unwrap();
        let r2 = listed.iter().find(|m| m.msg_id == m2).unwrap();
        assert_eq!(r1.reactions.get("👍").map(Vec::len), Some(2));
        assert_eq!(r2.reactions.get("🔥").map(Vec::len), Some(1));

        // Punctuation-heavy FTS5 query falls back safely without syntax error.
        assert!(store.search_messages("foo-bar: \"baz", 10).is_ok());

        // Batch blob lookup and chunk_bitmap roundtrip.
        let h1 = [1u8; 32];
        let h2 = [2u8; 32];
        let h_missing = [3u8; 32];
        for (h, name) in [(h1, "a.bin"), (h2, "b.bin")] {
            store
                .upsert_blob(&BlobRecord {
                    blake3_hash: h,
                    file_name: name.into(),
                    size_bytes: 128,
                    mime_type: "application/octet-stream".into(),
                    local_path: None,
                    received_chunks: 0,
                    total_chunks: 4,
                })
                .unwrap();
        }
        let batch = store.find_blobs_batch(&[h1, h_missing, h2, h1]).unwrap();
        assert_eq!(batch.len(), 2);
        assert!(batch.contains_key(&h1) && batch.contains_key(&h2));
        assert_eq!(store.get_blob_chunk_bitmap(&h1).unwrap(), None);
        store.update_blob_chunk_bitmap(&h1, Some(&[0b0101])).unwrap();
        assert_eq!(store.get_blob_chunk_bitmap(&h1).unwrap(), Some(vec![0b0101]));
        store.update_blob_chunk_bitmap(&h1, None).unwrap();
        assert_eq!(store.get_blob_chunk_bitmap(&h1).unwrap(), None);

        // Concurrent insert/search/recall completes without lock-order deadlock.
        let s_writer = store.clone();
        let s_reader = store.clone();
        let w = std::thread::spawn(move || {
            for i in 0..80u64 {
                let mid = MessageId::new();
                s_writer
                    .insert_message(
                        &MessageView {
                            msg_id: mid,
                            conv_id,
                            sender_id: dev_a,
                            hlc_ts: HlcTimestamp::new(100 + i, 1),
                            epoch: 1,
                            msg_type: MsgType::Text,
                            reply_to_id: None,
                            body: MessageBody::Text {
                                text: format!("needle token {i}"),
                                mentions: vec![],
                            },
                            state: DeliveryState::Sent,
                            edited_at: None,
                            deleted_at: None,
                            reactions: BTreeMap::new(),
                        },
                        false,
                    )
                    .unwrap();
                if i % 10 == 0 {
                    let _ = s_writer.recall_message(mid);
                }
            }
        });
        let r = std::thread::spawn(move || {
            for _ in 0..80 {
                let _ = s_reader.search_messages("needle", 20);
            }
        });
        w.join().unwrap();
        r.join().unwrap();
    }

    #[test]
    fn v1_hex_database_migrates_to_v2_binary_blob_and_backfills_indexes() {
        let tmp = std::env::temp_dir().join(format!(
            "blink_v1_mig_{}_{}.db",
            std::process::id(),
            current_wall_ms()
        ));
        let key = [0x33u8; 32];
        let cipher = ChaCha20Poly1305::new_from_slice(&key).unwrap();
        let legacy_seal = |plain: &str| {
            let nonce = [0x11u8; 12];
            let ct = cipher.encrypt(Nonce::from_slice(&nonce), plain.as_bytes()).unwrap();
            format!("{LEGACY_ENC_PREFIX}{}:{}", hex::encode(nonce), hex::encode(ct))
        };
        let dev = DeviceId::from_ed25519_pub(&[1u8; 32]);
        let conv = ConversationId::new_group();
        let m1 = MessageId::new();
        let m2 = MessageId::new();
        let blob_h = [0x99u8; 32];
        let entry_id = [0x77u8; 16];
        let clip_id = [0x66u8; 16];

        {
            let conn = Connection::open(&tmp).unwrap();
            conn.execute_batch(
                "CREATE TABLE conversations (
                    conv_id BLOB PRIMARY KEY, conv_type INTEGER NOT NULL, title TEXT NOT NULL,
                    current_epoch INTEGER NOT NULL DEFAULT 0, pinned INTEGER NOT NULL DEFAULT 0,
                    muted INTEGER NOT NULL DEFAULT 0, unread_count INTEGER NOT NULL DEFAULT 0,
                    last_msg_hlc INTEGER NOT NULL DEFAULT 0, updated_at INTEGER NOT NULL
                );
                CREATE TABLE group_keys (
                    conv_id BLOB NOT NULL, epoch INTEGER NOT NULL, sealed_key TEXT NOT NULL,
                    PRIMARY KEY (conv_id, epoch)
                );
                CREATE TABLE messages (
                    msg_id BLOB PRIMARY KEY, conv_id BLOB NOT NULL, sender_id BLOB NOT NULL,
                    hlc_ts INTEGER NOT NULL, epoch INTEGER NOT NULL DEFAULT 0, msg_type INTEGER NOT NULL,
                    reply_to_id BLOB, body_json TEXT NOT NULL, state INTEGER NOT NULL DEFAULT 0,
                    edited_at INTEGER, deleted_at INTEGER
                );
                CREATE TABLE message_reactions (
                    msg_id BLOB NOT NULL, device_id BLOB NOT NULL, emoji TEXT NOT NULL,
                    PRIMARY KEY (msg_id, device_id, emoji)
                );
                CREATE TABLE blobs (
                    blake3_hash BLOB PRIMARY KEY, file_name TEXT NOT NULL, size_bytes INTEGER NOT NULL,
                    mime_type TEXT NOT NULL, local_path TEXT, received_chunks INTEGER NOT NULL DEFAULT 0,
                    total_chunks INTEGER NOT NULL DEFAULT 1
                );
                CREATE TABLE clipboard_items (
                    item_id BLOB PRIMARY KEY, blake3_hash BLOB NOT NULL, source_device BLOB NOT NULL,
                    content_type INTEGER NOT NULL, preview_text TEXT NOT NULL, blob_hash BLOB,
                    created_at INTEGER NOT NULL
                );
                CREATE TABLE totp_entries (
                    entry_id BLOB PRIMARY KEY, updated_hlc INTEGER NOT NULL, updated_by BLOB NOT NULL,
                    deleted INTEGER NOT NULL DEFAULT 0, sealed_payload TEXT NOT NULL
                );",
            )
            .unwrap();
            conn.execute(
                "INSERT INTO conversations VALUES (?1, 1, 'Legacy', 1, 0, 0, 0, ?2, 100)",
                params![conv.as_bytes().as_slice(), HlcTimestamp::new(200, 0).as_u64() as i64],
            )
            .unwrap();
            let gk_plain = serde_json::to_string(&(conv, 1u64, [0xAAu8; 32])).unwrap();
            conn.execute(
                "INSERT INTO group_keys VALUES (?1, 1, ?2)",
                params![conv.as_bytes().as_slice(), legacy_seal(&gk_plain)],
            )
            .unwrap();
            let b1 = serde_json::to_string(&MessageBody::File {
                file_name: "spec.pdf".into(),
                size_bytes: 1234,
                mime_type: "application/pdf".into(),
                blake3_hash: blob_h,
                total_chunks: 1,
                file_key: [5u8; 32],
            })
            .unwrap();
            let b2 = serde_json::to_string(&MessageBody::Text {
                text: "latest legacy hello".into(),
                mentions: vec![],
            })
            .unwrap();
            conn.execute(
                "INSERT INTO messages VALUES (?1, ?2, ?3, ?4, 1, 2, NULL, ?5, 1, NULL, NULL)",
                params![m1.as_bytes().as_slice(), conv.as_bytes().as_slice(), dev.as_bytes().as_slice(), HlcTimestamp::new(100, 0).as_u64() as i64, legacy_seal(&b1)],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO messages VALUES (?1, ?2, ?3, ?4, 1, 0, NULL, ?5, 1, NULL, NULL)",
                params![m2.as_bytes().as_slice(), conv.as_bytes().as_slice(), dev.as_bytes().as_slice(), HlcTimestamp::new(200, 0).as_u64() as i64, legacy_seal(&b2)],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO message_reactions VALUES (?1, ?2, '👍')",
                params![m1.as_bytes().as_slice(), dev.as_bytes().as_slice()],
            )
            .unwrap();
            // Orphan reaction referencing missing message should be dropped cleanly during FK rebuild.
            conn.execute(
                "INSERT INTO message_reactions VALUES (?1, ?2, '👻')",
                params![[0xFFu8; 16].as_slice(), dev.as_bytes().as_slice()],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO clipboard_items VALUES (?1, ?2, ?3, 0, ?4, NULL, 300)",
                params![clip_id.as_slice(), [0x12u8; 32].as_slice(), dev.as_bytes().as_slice(), legacy_seal("clip legacy")],
            )
            .unwrap();
            let totp_plain = serde_json::to_string(&TotpEntryPayload {
                issuer: "Acme".into(),
                account: "u@acme".into(),
                secret: b"123456".to_vec(),
                algorithm: blink_core::TotpAlgorithm::Sha1,
                digits: 6,
                period: 30,
                note: String::new(),
                pinned: false,
                sort_order: 0,
                created_at_ms: 1,
            })
            .unwrap();
            conn.execute(
                "INSERT INTO totp_entries VALUES (?1, 10, ?2, 0, ?3)",
                params![entry_id.as_slice(), dev.as_bytes().as_slice(), legacy_seal(&totp_plain)],
            )
            .unwrap();
        }

        let store = BlinkStore::open_with_key(&tmp, key).unwrap();
        let ver: i32 = store.conn.lock().query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(ver, SCHEMA_VERSION);
        let summary = store.get_conversation(conv).unwrap().unwrap();
        assert_eq!(summary.last_preview.as_deref(), Some("latest legacy hello"));
        let msgs = store.list_messages(conv, None, 10).unwrap();
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0].reactions.get("👍").map(Vec::len), Some(1));
        assert_eq!(store.load_group_keys().unwrap().len(), 1);
        assert_eq!(store.list_clipboard_items(10).unwrap()[0].preview_text, "clip legacy");
        assert_eq!(store.get_totp_entry(entry_id).unwrap().unwrap().payload.issuer, "Acme");
        assert_eq!(store.search_messages("legacy", 10).unwrap().len(), 1);

        // blob_hash was backfilled for m1 so a managed blob with blob_h is NOT an orphan.
        store
            .upsert_blob_with_managed(
                &BlobRecord {
                    blake3_hash: blob_h,
                    file_name: "spec.pdf".into(),
                    size_bytes: 1234,
                    mime_type: "application/pdf".into(),
                    local_path: Some("/tmp/spec.pdf".into()),
                    received_chunks: 1,
                    total_chunks: 1,
                },
                true,
            )
            .unwrap();
        assert!(store.list_unreferenced_managed_blobs(u64::MAX / 2).unwrap().is_empty());

        drop(store);
        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(tmp.with_extension("db-wal"));
        let _ = std::fs::remove_file(tmp.with_extension("db-shm"));
    }

    #[test]
    fn denormalized_preview_gc_queries_and_reaction_cascade() {
        let store = BlinkStore::open_in_memory_with_key([9u8; 32]).unwrap();
        let dev = DeviceId::from_ed25519_pub(&[2u8; 32]);
        let conv = ConversationId::new_group();
        store
            .upsert_conversation(&ConversationSummary {
                conv_id: conv,
                conv_type: ConversationType::Group,
                title: "Preview".into(),
                current_epoch: 1,
                pinned: false,
                muted: false,
                unread_count: 0,
                last_msg_hlc: HlcTimestamp(0),
                last_preview: None,
                updated_at: 1,
            })
            .unwrap();
        let mk_msg = |hlc: u64, body: MessageBody| MessageView {
            msg_id: MessageId::new(),
            conv_id: conv,
            sender_id: dev,
            hlc_ts: HlcTimestamp::new(hlc, 0),
            epoch: 1,
            msg_type: body.msg_type(),
            reply_to_id: None,
            body,
            state: DeliveryState::Sent,
            edited_at: None,
            deleted_at: None,
            reactions: BTreeMap::new(),
        };
        let m_new = mk_msg(200, MessageBody::Text { text: "second".into(), mentions: vec![] });
        store.insert_message(&m_new, false).unwrap();
        assert_eq!(store.get_conversation(conv).unwrap().unwrap().last_preview.as_deref(), Some("second"));

        // Out-of-order older message must not overwrite latest preview.
        let m_old = mk_msg(100, MessageBody::Text { text: "first".into(), mentions: vec![] });
        store.insert_message(&m_old, false).unwrap();
        assert_eq!(store.get_conversation(conv).unwrap().unwrap().last_preview.as_deref(), Some("second"));

        // Recalling older keeps preview; recalling latest updates preview.
        store.recall_message(m_old.msg_id).unwrap();
        assert_eq!(store.get_conversation(conv).unwrap().unwrap().last_preview.as_deref(), Some("second"));
        store.recall_message(m_new.msg_id).unwrap();
        assert_eq!(
            store.get_conversation(conv).unwrap().unwrap().last_preview.as_deref(),
            Some(MessageBody::Recalled.plain_text().as_str())
        );

        // Managed vs external & orphan detection.
        let h_ref = [1u8; 32];
        let h_orphan = [2u8; 32];
        let h_ext = [3u8; 32];
        let m_file = mk_msg(
            300,
            MessageBody::File {
                file_name: "a.bin".into(),
                size_bytes: 500,
                mime_type: "application/octet-stream".into(),
                blake3_hash: h_ref,
                total_chunks: 1,
                file_key: [0u8; 32],
            },
        );
        store.insert_message(&m_file, false).unwrap();
        store.add_reaction(m_file.msg_id, dev, "🔥").unwrap();
        for (h, sz, managed) in [(h_ref, 500, true), (h_orphan, 700, true), (h_ext, 900, false)] {
            store
                .upsert_blob_with_managed(
                    &BlobRecord {
                        blake3_hash: h,
                        file_name: "f".into(),
                        size_bytes: sz,
                        mime_type: "application/octet-stream".into(),
                        local_path: Some(format!("/tmp/{}", hex::encode(h))),
                        received_chunks: 1,
                        total_chunks: 1,
                    },
                    managed,
                )
                .unwrap();
        }
        let stats = store.blob_storage_stats().unwrap();
        assert_eq!(stats.managed_blobs, 2);
        assert_eq!(stats.managed_bytes, 1200);
        assert_eq!(stats.external_blobs, 1);
        assert_eq!(stats.orphan_managed_blobs, 1);
        assert_eq!(stats.orphan_managed_bytes, 700);
        let orphans = store.list_unreferenced_managed_blobs(u64::MAX / 2).unwrap();
        assert_eq!(orphans.len(), 1);
        assert_eq!(orphans[0].blake3_hash, h_orphan);

        // Deleting conversation cascades message_reactions and turns h_ref into an orphan.
        store.delete_conversation(conv).unwrap();
        let rx_cnt: i64 = store
            .conn
            .lock()
            .query_row("SELECT COUNT(*) FROM message_reactions", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rx_cnt, 0);
        assert_eq!(store.list_unreferenced_managed_blobs(u64::MAX / 2).unwrap().len(), 2);
    }

    #[test]
    fn clipboard_items_auto_prunes_oldest_and_releases_blob_refs() {
        let store = BlinkStore::open_in_memory_with_key([7u8; 32]).unwrap();
        let dev = DeviceId([1u8; 32]);
        let old_blob = [0xAA; 32];
        store
            .upsert_blob_with_managed(
                &BlobRecord {
                    blake3_hash: old_blob,
                    file_name: "old-clip.png".into(),
                    size_bytes: 1024,
                    mime_type: "image/png".into(),
                    local_path: Some("/tmp/old-clip.png".into()),
                    received_chunks: 1,
                    total_chunks: 1,
                },
                true,
            )
            .unwrap();

        // Insert MAX_CLIPBOARD_ITEMS + 5 items; item 0 references old_blob.
        for i in 0..(MAX_CLIPBOARD_ITEMS + 5) {
            let mut item_id = [0u8; 16];
            item_id[..8].copy_from_slice(&(i as u64).to_le_bytes());
            store
                .insert_clipboard_item(&ClipboardItemRecord {
                    item_id,
                    blake3_hash: [i as u8; 32],
                    source_device: dev,
                    content_type: ClipboardContentType::Image,
                    preview_text: format!("clip-{i}"),
                    blob_hash: if i == 0 { Some(old_blob) } else { None },
                    created_at: 1000 + i as u64,
                })
                .unwrap();
        }

        let items = store.list_clipboard_items((MAX_CLIPBOARD_ITEMS + 20) as u32).unwrap();
        assert_eq!(items.len(), MAX_CLIPBOARD_ITEMS);
        assert_eq!(items[0].created_at, 1000 + (MAX_CLIPBOARD_ITEMS + 4) as u64);
        assert_eq!(items.last().unwrap().created_at, 1005);
        // Item 0 was pruned, so old_blob is now unreferenced and eligible for GC.
        let orphans = store.list_unreferenced_managed_blobs(u64::MAX / 2).unwrap();
        assert_eq!(orphans.len(), 1);
        assert_eq!(orphans[0].blake3_hash, old_blob);

        // Manual tighter pruning also works.
        let pruned = store.prune_clipboard_items(10).unwrap();
        assert_eq!(pruned, MAX_CLIPBOARD_ITEMS - 10);
        assert_eq!(store.list_clipboard_items(100).unwrap().len(), 10);
    }

    #[test]
    fn fts5_cjk_bigram_mixed_and_reopen_search() {
        let tmp = std::env::temp_dir().join(format!(
            "blink_cjk_fts_{}_{}.db",
            std::process::id(),
            current_wall_ms()
        ));
        let key = [0x55u8; 32];
        let dev = DeviceId::from_ed25519_pub(&[0x44u8; 32]);
        let conv = ConversationId::new_group();
        let m1 = MessageId::new();
        let m2 = MessageId::new();
        let m3 = MessageId::new();
        let m4 = MessageId::new();

        let mk_msg = |msg_id: MessageId, hlc: u64, text: &str| MessageView {
            msg_id,
            conv_id: conv,
            sender_id: dev,
            hlc_ts: HlcTimestamp::new(hlc, 0),
            epoch: 1,
            msg_type: MsgType::Text,
            reply_to_id: None,
            body: MessageBody::Text {
                text: text.to_string(),
                mentions: vec![],
            },
            state: DeliveryState::Sent,
            edited_at: None,
            deleted_at: None,
            reactions: BTreeMap::new(),
        };

        {
            let store = BlinkStore::open_with_key(&tmp, key).unwrap();
            store
                .upsert_conversation(&ConversationSummary {
                    conv_id: conv,
                    conv_type: ConversationType::Group,
                    title: "中文检索测试".into(),
                    current_epoch: 1,
                    pinned: false,
                    muted: false,
                    unread_count: 0,
                    last_msg_hlc: HlcTimestamp::new(1, 0),
                    last_preview: None,
                    updated_at: 1,
                })
                .unwrap();

            store
                .insert_message(&mk_msg(m1, 10, "局域网即时通讯加密协议说明"), false)
                .unwrap();
            store
                .insert_message(&mk_msg(m2, 20, "BlinkIM局域网文件传输速度极快"), false)
                .unwrap();
            store
                .insert_message(&mk_msg(m3, 30, "通讯即时顺序相反不应误命中"), false)
                .unwrap();
            store
                .insert_message(&mk_msg(m4, 40, "こんにちは世界 테스트"), false)
                .unwrap();

            // 1. Unspaced Chinese substring (4 chars) matches exact order only (m1, not m3).
            let hits = store.search_messages("即时通讯", 10).unwrap();
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].msg_id, m1);

            // 2. 2-char/3-char Chinese substring matches both m1 and m2.
            let hits_lan = store.search_messages("局域网", 10).unwrap();
            assert_eq!(hits_lan.len(), 2);

            // 3. Single-character Chinese query matches.
            let hits_single = store.search_messages("极", 10).unwrap();
            assert_eq!(hits_single.len(), 1);
            assert_eq!(hits_single[0].msg_id, m2);

            // 4. Mixed ASCII + Chinese without spaces matches both spaced and unspaced queries.
            let hits_mixed1 = store.search_messages("BlinkIM 传输", 10).unwrap();
            assert_eq!(hits_mixed1.len(), 1);
            assert_eq!(hits_mixed1[0].msg_id, m2);
            let hits_mixed2 = store.search_messages("BlinkIM局域网", 10).unwrap();
            assert_eq!(hits_mixed2.len(), 1);
            assert_eq!(hits_mixed2[0].msg_id, m2);

            // 5. Japanese Hiragana & Korean Hangul substring queries match.
            assert_eq!(store.search_messages("こんにちは", 10).unwrap().len(), 1);
            assert_eq!(store.search_messages("테스트", 10).unwrap().len(), 1);

            // 6. Recalling removes message from CJK FTS index.
            store.recall_message(m1).unwrap();
            assert!(store.search_messages("即时通讯", 10).unwrap().is_empty());
        }

        // 7. Reopening encrypted DB hydrates CJK tokens cleanly.
        {
            let reopened = BlinkStore::open_with_key(&tmp, key).unwrap();
            let hits = reopened.search_messages("文件传输", 10).unwrap();
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].msg_id, m2);
        }

        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(tmp.with_extension("db-wal"));
        let _ = std::fs::remove_file(tmp.with_extension("db-shm"));
    }
}
