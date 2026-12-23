//! Logical backup snapshot export & re-sealing import for `BlinkStore`.
//!
//! All encrypted columns (`conversations.last_preview`, `group_keys.sealed_key`,
//! `messages.body_blob`, `clipboard_items.preview_blob`, `totp_entries.sealed_payload`)
//! are decrypted to logical Rust structs on export and re-sealed with the destination
//! store's storage key on import. Transient delivery outbox tables
//! (`pending_deliveries`, `pending_group_keys`) are intentionally excluded.

mod export;
mod import;
mod import_tables;
#[cfg(test)]
mod tests;

use blink_core::{
    ClipboardItemRecord, ConversationId, ConversationSummary, DeviceId, DeviceInfo, HlcTimestamp,
    MemberRole, MessageView, SelfClusterRosterEntry, TotpEntry,
};
use serde::{Deserialize, Serialize};

/// Snapshot of a single `conversation_members` row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupConversationMember {
    pub conv_id: ConversationId,
    pub device_id: DeviceId,
    pub role: MemberRole,
    pub last_read_hlc: HlcTimestamp,
    pub joined_epoch: u64,
}

/// Logical snapshot of all non-message, non-blob core tables.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BackupCoreTables {
    pub devices: Vec<DeviceInfo>,
    pub local_device_names: Vec<(DeviceId, String)>,
    pub conversations: Vec<ConversationSummary>,
    pub conversation_members: Vec<BackupConversationMember>,
    pub group_keys: Vec<(ConversationId, u64, [u8; 32])>,
    pub clipboard_items: Vec<ClipboardItemRecord>,
    pub totp_entries: Vec<TotpEntry>,
    pub self_cluster_roster: Vec<SelfClusterRosterEntry>,
}

/// A paginated batch of messages (with reactions attached) for streaming backup.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BackupMessageBatch {
    pub messages: Vec<MessageView>,
}

/// Serializable metadata for a single blob entry inside a backup archive.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupBlobMeta {
    pub blake3_hash: [u8; 32],
    pub file_name: String,
    pub size_bytes: u64,
    pub mime_type: String,
    pub last_accessed_at: u64,
    pub is_managed: bool,
    pub included_in_backup: bool,
}

/// Export-time pair of serializable blob metadata and its current local disk path
/// (the disk path is never written into the backup archive).
#[derive(Clone, Debug)]
pub struct ExportedBlobEntry {
    pub meta: BackupBlobMeta,
    pub local_path: Option<String>,
}

/// Per-category row counts applied by backup import routines.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BackupImportCounts {
    pub devices_imported: u64,
    pub conversations_imported: u64,
    pub messages_imported: u64,
    pub totp_entries_imported: u64,
    pub clipboard_items_imported: u64,
    pub blobs_imported: u64,
    pub group_keys_imported: u64,
}
