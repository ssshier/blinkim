pub const SCHEMA_VERSION: i32 = 2;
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

pub(crate) const SCHEMA_SQL: &str = r#"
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

pub(crate) const FTS_SCHEMA_SQL: &str = r#"
CREATE VIRTUAL TABLE IF NOT EXISTS messages_fts USING fts5(
    msg_id UNINDEXED,
    conv_id UNINDEXED,
    plain_text,
    cjk_tokens,
    tokenize = 'unicode61'
);
"#;
