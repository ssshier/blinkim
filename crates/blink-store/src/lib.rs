//! `blink-store`: Local SQLite WAL + FTS5 persistence layer and content-addressed Blob store.

use blink_core::{
    current_wall_ms, BlinkError, BlinkResult, BlobRecord, ClipboardContentType,
    ClipboardItemRecord, ConversationId, ConversationSummary, ConversationType, DeliveryState,
    DeviceId, DeviceInfo, HlcTimestamp, MemberRole, MessageBody, MessageId, MessageView, MsgType,
    PlatformOs, SearchHit, SelfClusterRosterEntry, TotpEntry, TotpEntryPayload, TotpVersionDigest,
    TrustLevel, MAX_RETAINED_GROUP_EPOCHS,
};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use parking_lot::Mutex;
use rand::RngCore;
use rusqlite::{params, Connection, OptionalExtension};

const ENC_PREFIX: &str = "enc:v1:";
use std::collections::BTreeMap;
use std::path::Path;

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
    updated_at      INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS group_keys (
    conv_id BLOB NOT NULL REFERENCES conversations(conv_id) ON DELETE CASCADE,
    epoch INTEGER NOT NULL,
    sealed_key TEXT NOT NULL,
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

CREATE TABLE IF NOT EXISTS messages (
    msg_id          BLOB PRIMARY KEY,
    conv_id         BLOB NOT NULL,
    sender_id       BLOB NOT NULL,
    hlc_ts          INTEGER NOT NULL,
    epoch           INTEGER NOT NULL DEFAULT 0,
    msg_type        INTEGER NOT NULL,
    reply_to_id     BLOB,
    body_json       TEXT NOT NULL,
    state           INTEGER NOT NULL DEFAULT 0,
    edited_at       INTEGER,
    deleted_at      INTEGER
);
CREATE INDEX IF NOT EXISTS idx_messages_conv_hlc ON messages(conv_id, hlc_ts DESC);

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
    msg_id          BLOB NOT NULL,
    device_id       BLOB NOT NULL,
    emoji           TEXT NOT NULL,
    PRIMARY KEY (msg_id, device_id, emoji)
);

CREATE TABLE IF NOT EXISTS blobs (
    blake3_hash     BLOB PRIMARY KEY,
    file_name       TEXT NOT NULL,
    size_bytes      INTEGER NOT NULL,
    mime_type       TEXT NOT NULL,
    local_path      TEXT,
    received_chunks INTEGER NOT NULL DEFAULT 0,
    total_chunks    INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS clipboard_items (
    item_id         BLOB PRIMARY KEY,
    blake3_hash     BLOB NOT NULL,
    source_device   BLOB NOT NULL,
    content_type    INTEGER NOT NULL,
    preview_text    TEXT NOT NULL,
    blob_hash       BLOB,
    created_at      INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS totp_entries (
    entry_id        BLOB PRIMARY KEY,
    updated_hlc     INTEGER NOT NULL,
    updated_by      BLOB NOT NULL,
    deleted         INTEGER NOT NULL DEFAULT 0,
    sealed_payload  TEXT NOT NULL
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
    tokenize = 'unicode61'
);
"#;
pub struct BlinkStore {
    conn: Mutex<Connection>,
    fts_conn: Mutex<Connection>,
    storage_key: Option<[u8; 32]>,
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
        if let Some(parent) = path.as_ref().parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| BlinkError::Storage(format!("create data dir failed: {e}")))?;
            }
        }
        let conn = Connection::open(path)
            .map_err(|e| BlinkError::Storage(format!("sqlite open failed: {e}")))?;
        Self::init_conn(conn, key)
    }

    pub fn open_in_memory() -> BlinkResult<Self> {
        let conn = Connection::open_in_memory()
            .map_err(|e| BlinkError::Storage(format!("sqlite memory open failed: {e}")))?;
        Self::init_conn(conn, None)
    }

    pub fn open_in_memory_with_key(key: [u8; 32]) -> BlinkResult<Self> {
        let conn = Connection::open_in_memory()
            .map_err(|e| BlinkError::Storage(format!("sqlite memory open failed: {e}")))?;
        Self::init_conn(conn, Some(key))
    }

    pub fn is_encrypted(&self) -> bool {
        self.storage_key.is_some()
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
        let data = serde_json::to_string(&(id, epoch, key))
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let sealed = self.seal_text(&data)?;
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
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut keys = Vec::new();
        for row in rows {
            let (id, epoch, sealed) = row.map_err(|e| BlinkError::Storage(e.to_string()))?;
            if !sealed.starts_with(ENC_PREFIX) {
                return Err(BlinkError::Crypto("unsealed group key".into()));
            }
            let record: (ConversationId, u64, [u8; 32]) =
                serde_json::from_str(&self.open_text(&sealed))
                    .map_err(|_| BlinkError::Crypto("cannot decrypt group key".into()))?;
            if record.0.as_bytes().as_slice() != id || record.1 != epoch {
                return Err(BlinkError::Crypto("group key metadata mismatch".into()));
            }
            keys.push(record);
        }
        Ok(keys)
    }

    fn seal_text(&self, plain: &str) -> BlinkResult<String> {
        let Some(key) = self.storage_key else {
            return Ok(plain.to_string());
        };
        let cipher = ChaCha20Poly1305::new_from_slice(&key)
            .map_err(|e| BlinkError::Crypto(format!("storage cipher init failed: {e}")))?;
        let mut nonce_bytes = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let ct = cipher
            .encrypt(Nonce::from_slice(&nonce_bytes), plain.as_bytes())
            .map_err(|e| BlinkError::Crypto(format!("storage encrypt failed: {e}")))?;
        Ok(format!(
            "{ENC_PREFIX}{}:{}",
            hex::encode(nonce_bytes),
            hex::encode(ct)
        ))
    }

    fn open_text_with_key(key: Option<[u8; 32]>, stored: &str) -> String {
        let Some(rest) = stored.strip_prefix(ENC_PREFIX) else {
            return stored.to_string();
        };
        let Some(key) = key else {
            return stored.to_string();
        };
        let Some((nonce_hex, ct_hex)) = rest.split_once(':') else {
            return String::new();
        };
        let (Ok(nb), Ok(ct)) = (hex::decode(nonce_hex), hex::decode(ct_hex)) else {
            return String::new();
        };
        if nb.len() != 12 {
            return String::new();
        }
        let Ok(cipher) = ChaCha20Poly1305::new_from_slice(&key) else {
            return String::new();
        };
        cipher
            .decrypt(Nonce::from_slice(&nb), ct.as_slice())
            .ok()
            .and_then(|v| String::from_utf8(v).ok())
            .unwrap_or_default()
    }

    fn open_text(&self, stored: &str) -> String {
        Self::open_text_with_key(self.storage_key, stored)
    }

    fn migrate_group_keys_composite_pk(conn: &mut Connection) -> BlinkResult<()> {
        let epoch_pk: i64 = {
            let mut stmt = conn
                .prepare("PRAGMA table_info(group_keys)")
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            let mut rows = stmt
                .query([])
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            let mut pk = 0i64;
            while let Some(row) = rows.next().map_err(|e| BlinkError::Storage(e.to_string()))? {
                let name: String = row.get(1).map_err(|e| BlinkError::Storage(e.to_string()))?;
                if name == "epoch" {
                    pk = row.get(5).map_err(|e| BlinkError::Storage(e.to_string()))?;
                    break;
                }
            }
            pk
        };
        if epoch_pk > 0 {
            return Ok(());
        }
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        tx.execute_batch(
            "CREATE TABLE group_keys_v2 (
                conv_id BLOB NOT NULL REFERENCES conversations(conv_id) ON DELETE CASCADE,
                epoch INTEGER NOT NULL,
                sealed_key TEXT NOT NULL,
                PRIMARY KEY (conv_id, epoch)
            );
            INSERT OR IGNORE INTO group_keys_v2 (conv_id, epoch, sealed_key)
                SELECT conv_id, epoch, sealed_key FROM group_keys;
            DROP TABLE group_keys;
            ALTER TABLE group_keys_v2 RENAME TO group_keys;",
        )
        .map_err(|e| BlinkError::Storage(format!("group_keys migration failed: {e}")))?;
        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    fn init_conn(mut conn: Connection, key: Option<[u8; 32]>) -> BlinkResult<Self> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;",
        )
        .map_err(|e| BlinkError::Storage(format!("pragma setup failed: {e}")))?;
        conn.execute_batch(SCHEMA_SQL)
            .map_err(|e| BlinkError::Storage(format!("schema migration failed: {e}")))?;
        Self::migrate_group_keys_composite_pk(&mut conn)?;

        let fts_conn = Connection::open_in_memory()
            .map_err(|e| BlinkError::Storage(format!("in-memory fts5 open failed: {e}")))?;
        fts_conn
            .execute_batch(FTS_SCHEMA_SQL)
            .map_err(|e| BlinkError::Storage(format!("in-memory fts5 schema failed: {e}")))?;

        // Hydrate in-memory FTS5 index from decrypted persisted messages
        {
            let mut stmt = conn
                .prepare("SELECT msg_id, conv_id, body_json FROM messages WHERE deleted_at IS NULL")
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            let rows = stmt
                .query_map([], |row| {
                    let mid_b: Vec<u8> = row.get(0)?;
                    let cid_b: Vec<u8> = row.get(1)?;
                    let raw_body: String = row.get(2)?;
                    Ok((mid_b, cid_b, raw_body))
                })
                .map_err(|e| BlinkError::Storage(e.to_string()))?;
            for r in rows {
                let (mid_b, cid_b, raw_body) = r.map_err(|e| BlinkError::Storage(e.to_string()))?;
                let body_json = Self::open_text_with_key(key, &raw_body);
                if let Ok(body) = serde_json::from_str::<MessageBody>(&body_json) {
                    if !matches!(body, MessageBody::Recalled) {
                        let _ = fts_conn.execute(
                            "INSERT INTO messages_fts (msg_id, conv_id, plain_text) VALUES (?1, ?2, ?3)",
                            params![hex::encode(&mid_b), hex::encode(&cid_b), body.plain_text()],
                        );
                    }
                }
            }
        }

        Ok(Self {
            conn: Mutex::new(conn),
            fts_conn: Mutex::new(fts_conn),
            storage_key: key,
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
        {
            let fts = self.fts_conn.lock();
            let _ = fts.execute(
                "DELETE FROM messages_fts WHERE conv_id = ?1",
                params![conv_id.to_hex()],
            );
        }
        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    fn decode_conversation_summary(
        storage_key: Option<[u8; 32]>,
        row: &rusqlite::Row<'_>,
    ) -> rusqlite::Result<ConversationSummary> {
        let cid_b: Vec<u8> = row.get(0)?;
        let last_body_json: Option<String> = row.get(9)?;
        let preview = last_body_json.and_then(|j| {
            let dec = Self::open_text_with_key(storage_key, &j);
            serde_json::from_str::<MessageBody>(&dec)
                .ok()
                .map(|b| b.plain_text())
        });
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
                    c.unread_count, c.last_msg_hlc, c.updated_at,
                    (SELECT m.body_json FROM messages m WHERE m.conv_id = c.conv_id ORDER BY m.hlc_ts DESC LIMIT 1)
             FROM conversations c
             WHERE c.conv_id = ?1",
            params![conv_id.as_bytes().as_slice()],
            |row| Self::decode_conversation_summary(self.storage_key, row),
        )
        .optional()
        .map_err(|e| BlinkError::Storage(e.to_string()))
    }

    pub fn list_conversations(&self) -> BlinkResult<Vec<ConversationSummary>> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare(
                "SELECT c.conv_id, c.conv_type,
                        COALESCE((SELECT d.nickname FROM conversation_members cm
                                  JOIN devices d ON d.device_id = cm.device_id
                                  WHERE c.conv_type = 0 AND cm.conv_id = c.conv_id AND d.is_self = 0
                                  LIMIT 1), c.title),
                        c.current_epoch, c.pinned, c.muted,
                        c.unread_count, c.last_msg_hlc, c.updated_at,
                        (SELECT m.body_json FROM messages m WHERE m.conv_id = c.conv_id ORDER BY m.hlc_ts DESC LIMIT 1)
                 FROM conversations c
                 ORDER BY c.pinned DESC, c.last_msg_hlc DESC, c.updated_at DESC",
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| Self::decode_conversation_summary(self.storage_key, row))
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
        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let body_json_plain = serde_json::to_string(&msg.body)
            .map_err(|e| BlinkError::Storage(format!("serialize body failed: {e}")))?;
        let body_json = self.seal_text(&body_json_plain)?;
        let reply_bytes = msg.reply_to_id.map(|r| r.as_bytes().to_vec());

        let inserted = tx
            .execute(
                "INSERT OR IGNORE INTO messages (msg_id, conv_id, sender_id, hlc_ts, epoch, msg_type, reply_to_id, body_json, state, edited_at, deleted_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    msg.msg_id.as_bytes().as_slice(),
                    msg.conv_id.as_bytes().as_slice(),
                    msg.sender_id.as_bytes().as_slice(),
                    msg.hlc_ts.as_u64() as i64,
                    msg.epoch as i64,
                    msg.msg_type as i64,
                    reply_bytes,
                    body_json,
                    msg.state as i64,
                    msg.edited_at.map(|v| v as i64),
                    msg.deleted_at.map(|v| v as i64),
                ],
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;

        if inserted == 0 {
            return Ok(());
        }
        // Capture membership at send time, even when discovery has no address yet.
        if queue {
            tx.execute(
                "INSERT INTO pending_deliveries (recipient, msg_id)
                 SELECT device_id, ?1 FROM conversation_members WHERE conv_id = ?2 AND device_id <> ?3",
                params![msg.msg_id.as_bytes().as_slice(), msg.conv_id.as_bytes().as_slice(), msg.sender_id.as_bytes().as_slice()],
            ).map_err(|e| BlinkError::Storage(e.to_string()))?;
        }
        if !matches!(msg.body, MessageBody::Recalled) {
            let fts = self.fts_conn.lock();
            let _ = fts.execute(
                "INSERT INTO messages_fts (msg_id, conv_id, plain_text) VALUES (?1, ?2, ?3)",
                params![
                    msg.msg_id.to_hex(),
                    msg.conv_id.to_hex(),
                    msg.body.plain_text()
                ],
            );
        }

        let unread_delta = if increment_unread { 1i64 } else { 0i64 };
        tx.execute(
            "UPDATE conversations
             SET last_msg_hlc = MAX(last_msg_hlc, ?1),
                 unread_count = unread_count + ?2,
                 updated_at = ?3
             WHERE conv_id = ?4",
            params![
                msg.hlc_ts.as_u64() as i64,
                unread_delta,
                current_wall_ms() as i64,
                msg.conv_id.as_bytes().as_slice(),
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;

        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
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
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE conversation_members SET last_read_hlc = MAX(last_read_hlc, ?1)
             WHERE conv_id = ?2 AND device_id = ?3",
            params![
                up_to_hlc.as_u64() as i64,
                conv_id.as_bytes().as_slice(),
                reader_id.as_bytes().as_slice(),
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        conn.execute(
            "UPDATE messages SET state = ?1 WHERE conv_id = ?2 AND hlc_ts <= ?3
             AND state < ?1 AND sender_id <> ?4",
            params![
                DeliveryState::Read as i64,
                conv_id.as_bytes().as_slice(),
                up_to_hlc.as_u64() as i64,
                reader_id.as_bytes().as_slice(),
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn mark_conversation_read(
        &self,
        conv_id: ConversationId,
        reader_id: DeviceId,
        up_to_hlc: HlcTimestamp,
    ) -> BlinkResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE conversations SET unread_count = 0 WHERE conv_id = ?1",
            params![conv_id.as_bytes().as_slice()],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        conn.execute(
            "UPDATE conversation_members SET last_read_hlc = MAX(last_read_hlc, ?1)
             WHERE conv_id = ?2 AND device_id = ?3",
            params![
                up_to_hlc.as_u64() as i64,
                conv_id.as_bytes().as_slice(),
                reader_id.as_bytes().as_slice(),
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        conn.execute(
            "UPDATE messages SET state = ?1 WHERE conv_id = ?2 AND hlc_ts <= ?3
             AND state < ?1 AND sender_id <> ?4",
            params![
                DeliveryState::Read as i64,
                conv_id.as_bytes().as_slice(),
                up_to_hlc.as_u64() as i64,
                reader_id.as_bytes().as_slice(),
            ],
        )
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
        let mut conn = self.conn.lock();
        let tx = conn
            .transaction()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let conv_bytes: Option<Vec<u8>> = tx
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
        tx.execute(
            "DELETE FROM pending_deliveries WHERE msg_id = ?1",
            params![msg_id.as_bytes().as_slice()],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let recalled_plain = serde_json::to_string(&MessageBody::Recalled)
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let recalled_json = self.seal_text(&recalled_plain)?;
        tx.execute(
            "UPDATE messages SET body_json = ?1, deleted_at = ?2 WHERE msg_id = ?3",
            params![
                recalled_json,
                current_wall_ms() as i64,
                msg_id.as_bytes().as_slice()
            ],
        )
        .map_err(|e| BlinkError::Storage(e.to_string()))?;
        {
            let fts = self.fts_conn.lock();
            let _ = fts.execute(
                "DELETE FROM messages_fts WHERE msg_id = ?1",
                params![msg_id.to_hex()],
            );
        }
        tx.commit()
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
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
        let mut stmt = conn
            .prepare(
                "SELECT msg_id, conv_id, sender_id, hlc_ts, epoch, msg_type, reply_to_id, body_json, state, edited_at, deleted_at
                 FROM messages
                 WHERE conv_id = ?1 AND hlc_ts < ?2
                 ORDER BY hlc_ts DESC
                 LIMIT ?3",
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map(
                params![conv_id.as_bytes().as_slice(), max_hlc, limit as i64],
                |row| {
                    let mid_b: Vec<u8> = row.get(0)?;
                    let cid_b: Vec<u8> = row.get(1)?;
                    let sid_b: Vec<u8> = row.get(2)?;
                    let reply_b: Option<Vec<u8>> = row.get(6)?;
                    let raw_body: String = row.get(7)?;
                    let body_json = self.open_text(&raw_body);
                    let body: MessageBody =
                        serde_json::from_str(&body_json).unwrap_or(MessageBody::Recalled);
                    Ok(MessageView {
                        msg_id: MessageId::from_slice(&mid_b).unwrap_or_default(),
                        conv_id: ConversationId::from_slice(&cid_b)
                            .unwrap_or(ConversationId([0u8; 32])),
                        sender_id: DeviceId::from_slice(&sid_b).unwrap_or(DeviceId([0u8; 32])),
                        hlc_ts: HlcTimestamp(row.get::<_, i64>(3)? as u64),
                        epoch: row.get::<_, i64>(4)? as u64,
                        msg_type: MsgType::from_i64(row.get(5)?),
                        reply_to_id: reply_b.and_then(|b| MessageId::from_slice(&b).ok()),
                        body,
                        state: DeliveryState::from_i64(row.get(8)?),
                        edited_at: row.get::<_, Option<i64>>(9)?.map(|v| v as u64),
                        deleted_at: row.get::<_, Option<i64>>(10)?.map(|v| v as u64),
                        reactions: BTreeMap::new(),
                    })
                },
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;

        let mut msgs = Vec::new();
        for r in rows {
            let mut m = r.map_err(|e| BlinkError::Storage(e.to_string()))?;
            m.reactions = Self::load_reactions_locked(&conn, m.msg_id)?;
            msgs.push(m);
        }
        msgs.reverse(); // return chronological order
        Ok(msgs)
    }

    fn load_reactions_locked(
        conn: &Connection,
        msg_id: MessageId,
    ) -> BlinkResult<BTreeMap<String, Vec<DeviceId>>> {
        let mut stmt = conn
            .prepare("SELECT emoji, device_id FROM message_reactions WHERE msg_id = ?1")
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map(params![msg_id.as_bytes().as_slice()], |r| {
                let emoji: String = r.get(0)?;
                let did_b: Vec<u8> = r.get(1)?;
                Ok((
                    emoji,
                    DeviceId::from_slice(&did_b).unwrap_or(DeviceId([0u8; 32])),
                ))
            })
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let mut map: BTreeMap<String, Vec<DeviceId>> = BTreeMap::new();
        for r in rows {
            let (emoji, did) = r.map_err(|e| BlinkError::Storage(e.to_string()))?;
            map.entry(emoji).or_default().push(did);
        }
        Ok(map)
    }

    /// Full-text search via SQLite FTS5 powering Ctrl/Cmd+K command palette.
    pub fn search_messages(&self, query: &str, limit: u32) -> BlinkResult<Vec<SearchHit>> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let fts = self.fts_conn.lock();
        let conn = self.conn.lock();
        let mut stmt = fts
            .prepare(
                "SELECT f.msg_id, f.conv_id, snippet(messages_fts, 2, '[', ']', '...', 12)
                 FROM messages_fts f
                 WHERE messages_fts MATCH ?1
                 LIMIT ?2",
            )
            .map_err(|e| BlinkError::Storage(e.to_string()))?;

        let rows = stmt
            .query_map(params![q, limit as i64], |row| {
                let mid_hex: String = row.get(0)?;
                let cid_hex: String = row.get(1)?;
                let snippet: String = row.get(2)?;
                Ok((mid_hex, cid_hex, snippet))
            })
            .map_err(|e| BlinkError::Storage(e.to_string()))?;

        let mut hits = Vec::new();
        for r in rows {
            let (mid_hex, cid_hex, snippet) = r.map_err(|e| BlinkError::Storage(e.to_string()))?;
            let mid_b = hex::decode(&mid_hex).unwrap_or_default();
            let cid_b = hex::decode(&cid_hex).unwrap_or_default();
            let (Ok(msg_id), Ok(conv_id)) = (
                MessageId::from_slice(&mid_b),
                ConversationId::from_slice(&cid_b),
            ) else {
                continue;
            };
            let hlc: i64 = conn
                .query_row(
                    "SELECT hlc_ts FROM messages WHERE msg_id = ?1",
                    params![msg_id.as_bytes().as_slice()],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            hits.push(SearchHit {
                msg_id,
                conv_id,
                snippet,
                hlc_ts: HlcTimestamp(hlc as u64),
            });
        }
        Ok(hits)
    }

    /// Content-addressed blob upsert & LAN instant deduplication lookup.
    pub fn upsert_blob(&self, blob: &BlobRecord) -> BlinkResult<()> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO blobs (blake3_hash, file_name, size_bytes, mime_type, local_path, received_chunks, total_chunks)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(blake3_hash) DO UPDATE SET
                local_path = COALESCE(excluded.local_path, blobs.local_path),
                received_chunks = CASE WHEN excluded.local_path IS NULL THEN blobs.received_chunks
                                       ELSE excluded.received_chunks END,
                total_chunks = CASE WHEN excluded.local_path IS NULL THEN blobs.total_chunks
                                    ELSE excluded.total_chunks END,
                size_bytes = CASE WHEN excluded.local_path IS NOT NULL
                                       AND excluded.received_chunks >= excluded.total_chunks
                                  THEN excluded.size_bytes ELSE blobs.size_bytes END",
            params![
                blob.blake3_hash.as_slice(),
                blob.file_name,
                blob.size_bytes as i64,
                blob.mime_type,
                blob.local_path,
                blob.received_chunks as i64,
                blob.total_chunks as i64,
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

    pub fn insert_clipboard_item(&self, item: &ClipboardItemRecord) -> BlinkResult<()> {
        let sealed_preview = self.seal_text(&item.preview_text)?;
        let conn = self.conn.lock();
        conn.execute(
            "INSERT OR REPLACE INTO clipboard_items (item_id, blake3_hash, source_device, content_type, preview_text, blob_hash, created_at)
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
        Ok(())
    }

    fn decode_message(&self, row: &rusqlite::Row<'_>) -> rusqlite::Result<MessageView> {
        let mid_b: Vec<u8> = row.get(0)?;
        let cid_b: Vec<u8> = row.get(1)?;
        let sid_b: Vec<u8> = row.get(2)?;
        let reply_b: Option<Vec<u8>> = row.get(6)?;
        let raw_body: String = row.get(7)?;
        let body_json = self.open_text(&raw_body);
        let body: MessageBody = serde_json::from_str(&body_json).unwrap_or(MessageBody::Recalled);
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
            deleted_at: row.get::<_, Option<i64>>(10)?.map(|v| v as u64),
            reactions: BTreeMap::new(),
        })
    }

    pub fn get_message(&self, id: MessageId) -> BlinkResult<Option<MessageView>> {
        self.conn
            .lock()
            .query_row(
                "SELECT msg_id, conv_id, sender_id, hlc_ts, epoch, msg_type, reply_to_id,
                        body_json, state, edited_at, deleted_at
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
                    m.body_json, m.state, m.edited_at, m.deleted_at, p.rowid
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
        let mut stmt = conn
            .prepare(
                "SELECT msg_id, conv_id, sender_id, hlc_ts, epoch, msg_type, reply_to_id, body_json, state, edited_at, deleted_at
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
        let mut msgs = Vec::new();
        for r in rows {
            let mut m = r.map_err(|e| BlinkError::Storage(e.to_string()))?;
            m.reactions = Self::load_reactions_locked(&conn, m.msg_id)?;
            msgs.push(m);
        }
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
                "SELECT item_id, blake3_hash, source_device, content_type, preview_text, blob_hash, created_at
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
                    preview_text: self.open_text(&r.get::<_, String>(4)?),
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
        sealed: String,
    ) -> BlinkResult<TotpEntry> {
        if !sealed.starts_with(ENC_PREFIX) {
            return Err(BlinkError::Crypto("unsealed totp entry".into()));
        }
        let id: [u8; 16] = id_bytes
            .try_into()
            .map_err(|_| BlinkError::Storage("invalid totp entry_id length".into()))?;
        let updated_by = DeviceId::from_slice(&updated_by_bytes)
            .map_err(|_| BlinkError::Storage("invalid totp updated_by length".into()))?;
        let plain = self.open_text(&sealed);
        let payload: TotpEntryPayload = serde_json::from_str(&plain)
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
        let json = serde_json::to_string(&entry.payload)
            .map_err(|e| BlinkError::Storage(e.to_string()))?;
        let sealed = self.seal_text(&json)?;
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
        let row: Option<(Vec<u8>, i64, Vec<u8>, i64, String)> = conn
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
                    r.get::<_, String>(4)?,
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
        let raw_sealed: String = store
            .conn
            .lock()
            .query_row(
                "SELECT sealed_payload FROM totp_entries WHERE entry_id = ?1",
                params![entry_id.as_slice()],
                |r| r.get(0),
            )
            .unwrap();
        assert!(raw_sealed.starts_with(ENC_PREFIX));
        assert!(!raw_sealed.contains("SecretIssuer"));
        assert!(!raw_sealed.contains("alice@acme.test"));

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
}
