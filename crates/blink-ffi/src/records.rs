use crate::enums::{
    FfiAppRestoreMode, FfiClipboardContentType, FfiConversationType, FfiDeliveryState,
    FfiMsgType, FfiQuickDropDirection, FfiQuickDropStatus, FfiTotpAlgorithm, FfiTrustLevel,
};

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiBlinkConfig {
    pub data_dir: String,
    pub device_name: String,
    pub listen_port: u16,
    pub auto_download_limit: u64,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiDeviceInfo {
    pub device_id: Vec<u8>,
    pub direct_chat_id: Vec<u8>,
    pub short_fingerprint: String,
    pub nickname: String,
    pub trust_level: FfiTrustLevel,
    pub os_name: String,
    pub last_ip: Option<String>,
    pub port: u16,
    pub online: bool,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiConversationSummary {
    pub conv_id: Vec<u8>,
    pub conv_type: FfiConversationType,
    pub title: String,
    pub current_epoch: u64,
    pub pinned: bool,
    pub unread_count: u32,
    pub last_msg_hlc: u64,
    pub last_preview: Option<String>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiMessageView {
    pub msg_id: Vec<u8>,
    pub conv_id: Vec<u8>,
    pub sender_id: Vec<u8>,
    pub sender_fingerprint: String,
    pub hlc_ts: u64,
    pub msg_type: FfiMsgType,
    pub reply_to_id: Option<Vec<u8>>,
    pub plain_text: String,
    pub state: FfiDeliveryState,
    pub is_recalled: bool,
    pub reactions_summary: Vec<String>,
    pub image: Option<FfiImageAttachment>,
    pub file: Option<FfiBlobRecord>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiImageAttachment {
    pub blake3_hash: Vec<u8>,
    pub file_name: String,
    /// Available only once all chunks have been received and verified.
    pub local_path: Option<String>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiBlobRecord {
    pub blake3_hash: Vec<u8>,
    pub file_name: String,
    pub size_bytes: u64,
    pub mime_type: String,
    pub local_path: Option<String>,
    pub received_chunks: u32,
    pub total_chunks: u32,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiBlobStorageStats {
    pub total_blobs: u64,
    pub managed_blobs: u64,
    pub managed_bytes: u64,
    pub external_blobs: u64,
    pub external_bytes: u64,
    pub orphan_managed_blobs: u64,
    pub orphan_managed_bytes: u64,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiBlobGcReport {
    pub removed_orphan_blobs: u64,
    pub evicted_quota_blobs: u64,
    pub removed_part_files: u64,
    pub removed_thumb_files: u64,
    pub freed_bytes: u64,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiClipboardItemRecord {
    pub item_id: Vec<u8>,
    pub blake3_hash: Vec<u8>,
    pub source_device: Vec<u8>,
    pub source_fingerprint: String,
    pub content_type: FfiClipboardContentType,
    pub preview_text: String,
    pub created_at: u64,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiSearchHit {
    pub msg_id: Vec<u8>,
    pub conv_id: Vec<u8>,
    pub snippet: String,
    pub hlc_ts: u64,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiTotpCodeView {
    pub id: Vec<u8>,
    pub issuer: String,
    pub account: String,
    pub note: String,
    pub algorithm: FfiTotpAlgorithm,
    pub digits: u8,
    pub period: u32,
    pub pinned: bool,
    pub sort_order: i32,
    pub code: String,
    pub next_code: String,
    pub remaining_secs: u32,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiTotpParsedPreview {
    pub issuer: String,
    pub account: String,
    pub algorithm: FfiTotpAlgorithm,
    pub digits: u8,
    pub period: u32,
    pub current_code: String,
    pub remaining_secs: u32,
    pub duplicate_entry_id: Option<Vec<u8>>,
    pub duplicate_label: Option<String>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiTotpImportReport {
    pub imported: u32,
    pub skipped_duplicates: u32,
    pub skipped_invalid: u32,
    pub has_identity: bool,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiQuickDropFileMeta {
    pub transfer_id: Vec<u8>,
    pub relative_path: String,
    pub size_bytes: u64,
    pub mime_type: String,
    pub total_chunks: u32,
    pub blake3_verified: bool,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiQuickDropSessionView {
    pub session_id: Vec<u8>,
    pub peer_id: Vec<u8>,
    pub peer_name: String,
    pub peer_trust: FfiTrustLevel,
    pub direction: FfiQuickDropDirection,
    pub status: FfiQuickDropStatus,
    pub files: Vec<FfiQuickDropFileMeta>,
    pub total_bytes: u64,
    pub transferred_bytes: u64,
    pub completed_files: u32,
    pub save_dir: Option<String>,
    pub saved_paths: Vec<String>,
    pub error: Option<String>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiAppBackupOptions {
    pub include_identity: bool,
    pub include_blobs: bool,
    pub include_clipboard: bool,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiAppBackupSummary {
    pub format_version: u32,
    pub exported_at_ms: u64,
    pub source_device_id: Option<Vec<u8>>,
    pub source_nickname: Option<String>,
    pub source_os: Option<String>,
    pub includes_identity: bool,
    pub includes_blobs: bool,
    pub device_count: u32,
    pub conversation_count: u32,
    pub message_count: u32,
    pub totp_count: u32,
    pub clipboard_count: u32,
    pub blob_count: u32,
    pub blob_total_bytes: u64,
    pub archive_size_bytes: u64,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiAppRestoreReport {
    pub mode: FfiAppRestoreMode,
    pub identity_replaced: bool,
    pub devices_imported: u32,
    pub conversations_imported: u32,
    pub messages_imported: u32,
    pub totp_imported: u32,
    pub totp_skipped_duplicates: u32,
    pub clipboard_imported: u32,
    pub blobs_restored: u32,
    pub restart_required: bool,
}


#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiUpdateReleaseInfo {
    pub version: String,
    pub published_at: String,
    pub release_notes: String,
    pub download_url: String,
    pub sha256_hex: String,
    pub size_bytes: u64,
    pub version_code: Option<u32>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiPendingUpdate {
    pub version: String,
    pub version_code: Option<u32>,
    pub platform: crate::enums::FfiUpdatePlatform,
    pub artifact_path: String,
    pub sha256_hex: String,
    pub size_bytes: u64,
    pub attempts: u32,
    pub created_at_ms: u64,
    pub last_error: Option<String>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiUpdateStatusSnapshot {
    pub kind: crate::enums::FfiUpdateStateKind,
    pub manual: bool,
    pub info: Option<FfiUpdateReleaseInfo>,
    pub pending: Option<FfiPendingUpdate>,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub error_message: Option<String>,
}
