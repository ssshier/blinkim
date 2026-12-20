//! `blink-ffi`: UniFFI bindings exporting Kotlin Coroutines & Swift async/await APIs
//! directly from `blink-sdk`.

use blink_core::{
    AppLifecycleState, BlinkEvent, BlobGcReport, BlobStorageStats, ConversationId, DeviceId,
    HlcTimestamp, MessageId, QuickDropFileMeta, QuickDropReceivePolicy, QuickDropSessionView,
    TotpAlgorithm, TotpCodeView, TotpImportReport, TotpParsedPreview,
};
use blink_sdk::{BlinkClient, BlinkConfig, BlinkEventListener, PlatformAdapters};
use std::path::PathBuf;
use std::sync::Arc;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum FfiBlinkError {
    #[error("{reason}")]
    Failure { reason: String },
}

impl From<blink_core::BlinkError> for FfiBlinkError {
    fn from(e: blink_core::BlinkError) -> Self {
        Self::Failure {
            reason: e.to_string(),
        }
    }
}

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
    pub trust_level: u8,
    pub os_name: String,
    pub last_ip: Option<String>,
    pub port: u16,
    pub online: bool,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiConversationSummary {
    pub conv_id: Vec<u8>,
    pub conv_type: u8,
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
    pub msg_type: u8,
    pub reply_to_id: Option<Vec<u8>>,
    pub plain_text: String,
    pub state: u8,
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
    pub content_type: u8,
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

#[derive(Clone, Debug, uniffi::Enum)]
pub enum FfiAppLifecycleState {
    Foreground,
    Background,
    Suspended,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FfiTotpCodeView {
    pub id: Vec<u8>,
    pub issuer: String,
    pub account: String,
    pub note: String,
    pub algorithm: u8,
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
    pub algorithm: u8,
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

fn map_totp_import_report(r: TotpImportReport) -> FfiTotpImportReport {
    FfiTotpImportReport {
        imported: r.imported,
        skipped_duplicates: r.skipped_duplicates,
        skipped_invalid: r.skipped_invalid,
        has_identity: r.has_identity,
    }
}

fn map_totp_code(v: TotpCodeView) -> FfiTotpCodeView {
    FfiTotpCodeView {
        id: v.id.to_vec(),
        issuer: v.issuer,
        account: v.account,
        note: v.note,
        algorithm: v.algorithm as u8,
        digits: v.digits,
        period: v.period,
        pinned: v.pinned,
        sort_order: v.sort_order,
        code: v.code,
        next_code: v.next_code,
        remaining_secs: v.remaining_secs,
    }
}

fn map_totp_preview(p: TotpParsedPreview) -> FfiTotpParsedPreview {
    FfiTotpParsedPreview {
        issuer: p.issuer,
        account: p.account,
        algorithm: p.algorithm as u8,
        digits: p.digits,
        period: p.period,
        current_code: p.current_code,
        remaining_secs: p.remaining_secs,
        duplicate_entry_id: p.duplicate_entry_id.map(|id| id.to_vec()),
        duplicate_label: p.duplicate_label,
    }
}

fn parse_totp_id(bytes: &[u8]) -> Result<[u8; 16], FfiBlinkError> {
    bytes.try_into().map_err(|_| FfiBlinkError::Failure {
        reason: "invalid TOTP entry id length".to_string(),
    })
}

fn parse_quick_drop_session_id(bytes: &[u8]) -> Result<[u8; 16], FfiBlinkError> {
    bytes.try_into().map_err(|_| FfiBlinkError::Failure {
        reason: "invalid Quick Drop session id length".to_string(),
    })
}

fn parse_quick_drop_policy(value: u8) -> Result<QuickDropReceivePolicy, FfiBlinkError> {
    match value {
        0..=2 => Ok(QuickDropReceivePolicy::from_u8(value)),
        _ => Err(FfiBlinkError::Failure {
            reason: format!("invalid Quick Drop receive policy: {value}"),
        }),
    }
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
    pub peer_trust: u8,
    pub direction: u8,
    pub status: u8,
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

fn map_quick_drop_file(f: &QuickDropFileMeta) -> FfiQuickDropFileMeta {
    FfiQuickDropFileMeta {
        transfer_id: f.transfer_id.to_vec(),
        relative_path: f.relative_path.clone(),
        size_bytes: f.size_bytes,
        mime_type: f.mime_type.clone(),
        total_chunks: f.total_chunks,
        blake3_verified: f.blake3_verified,
    }
}

fn map_quick_drop_session(s: &QuickDropSessionView) -> FfiQuickDropSessionView {
    FfiQuickDropSessionView {
        session_id: s.session_id.to_vec(),
        peer_id: s.peer_id.as_bytes().to_vec(),
        peer_name: s.peer_name.clone(),
        peer_trust: s.peer_trust as u8,
        direction: s.direction as u8,
        status: s.status as u8,
        files: s.files.iter().map(map_quick_drop_file).collect(),
        total_bytes: s.total_bytes,
        transferred_bytes: s.transferred_bytes,
        completed_files: s.completed_files,
        save_dir: s.save_dir.clone(),
        saved_paths: s.saved_paths.clone(),
        error: s.error.clone(),
        created_at_ms: s.created_at_ms,
        updated_at_ms: s.updated_at_ms,
    }
}

#[derive(Clone, Debug, uniffi::Enum)]
pub enum FfiBlinkEvent {
    DeviceOffline {
        device_id: Vec<u8>,
    },
    DeviceDiscovered {
        device: FfiDeviceInfo,
    },
    PairingRequested {
        device_id: Vec<u8>,
        short_fingerprint: String,
    },
    PairingFailed {
        device_id: Vec<u8>,
    },
    DeviceVerified {
        device_id: Vec<u8>,
        trust_level: u8,
    },
    ConversationUpdated {
        conversation: FfiConversationSummary,
    },
    MessageReceived {
        message: FfiMessageView,
    },
    MessageStateChanged {
        conv_id: Vec<u8>,
        msg_id: Vec<u8>,
        state: u8,
    },
    MessageRecalled {
        conv_id: Vec<u8>,
        msg_id: Vec<u8>,
    },
    ReactionUpdated {
        conv_id: Vec<u8>,
        msg_id: Vec<u8>,
        emoji: String,
        sender_id: Vec<u8>,
    },
    ClipboardSynced {
        item: FfiClipboardItemRecord,
    },
    TransferProgress {
        blake3_hash: Vec<u8>,
        received_chunks: u32,
        total_chunks: u32,
    },
    TypingIndicator {
        conv_id: Vec<u8>,
        sender_id: Vec<u8>,
        is_typing: bool,
    },
    TotpVaultUpdated,
    SelfUpgradeRequested {
        device_id: Vec<u8>,
        short_fingerprint: String,
    },
    SelfUpgradeDeclined {
        device_id: Vec<u8>,
    },
    SelfClusterAutoLinked {
        device_id: Vec<u8>,
        device_name: String,
        via_device_id: Vec<u8>,
        via_device_name: String,
    },
    SelfClusterMemberRevoked {
        device_id: Vec<u8>,
        device_name: String,
        via_device_id: Vec<u8>,
        via_device_name: String,
    },
    QuickDropOffered {
        session: FfiQuickDropSessionView,
    },
    QuickDropUpdated {
        session: FfiQuickDropSessionView,
    },
}

#[uniffi::export(callback_interface)]
pub trait FfiPlatformAdapters: Send + Sync {
    fn load_identity_secret(&self) -> Option<Vec<u8>>;
    fn save_identity_secret(&self, bytes: Vec<u8>) -> Result<(), FfiBlinkError>;
    fn read_clipboard_text(&self) -> Result<String, FfiBlinkError>;
    fn write_clipboard_text(&self, text: String) -> Result<(), FfiBlinkError>;
}

#[uniffi::export(callback_interface)]
pub trait FfiBlinkEventListener: Send + Sync {
    fn on_event(&self, event: FfiBlinkEvent);
}

struct AdapterBridge(Box<dyn FfiPlatformAdapters>);

impl PlatformAdapters for AdapterBridge {
    fn load_identity_secret(&self) -> Option<Vec<u8>> {
        self.0.load_identity_secret()
    }
    fn save_identity_secret(&self, bytes: &[u8]) -> blink_core::BlinkResult<()> {
        self.0
            .save_identity_secret(bytes.to_vec())
            .map_err(|e| blink_core::BlinkError::Storage(e.to_string()))
    }
    fn read_clipboard_text(&self) -> blink_core::BlinkResult<String> {
        self.0
            .read_clipboard_text()
            .map_err(|e| blink_core::BlinkError::Clipboard(e.to_string()))
    }
    fn write_clipboard_text(&self, text: &str) -> blink_core::BlinkResult<()> {
        self.0
            .write_clipboard_text(text.to_string())
            .map_err(|e| blink_core::BlinkError::Clipboard(e.to_string()))
    }
}

fn map_device(d: &blink_core::DeviceInfo, local: DeviceId) -> FfiDeviceInfo {
    FfiDeviceInfo {
        device_id: d.device_id.as_bytes().to_vec(),
        direct_chat_id: ConversationId::direct_chat(local, d.device_id)
            .as_bytes()
            .to_vec(),
        short_fingerprint: d.device_id.short_fingerprint(),
        nickname: d.nickname.clone(),
        trust_level: d.trust_level as u8,
        os_name: d.os.as_str().to_string(),
        last_ip: d.last_ip.clone(),
        port: d.port,
        online: d.online,
    }
}

fn map_conv(c: &blink_core::ConversationSummary) -> FfiConversationSummary {
    FfiConversationSummary {
        conv_id: c.conv_id.as_bytes().to_vec(),
        conv_type: c.conv_type as u8,
        title: c.title.clone(),
        current_epoch: c.current_epoch,
        pinned: c.pinned,
        unread_count: c.unread_count,
        last_msg_hlc: c.last_msg_hlc.as_u64(),
        last_preview: c.last_preview.clone(),
    }
}

fn image_source(body: &blink_core::MessageBody) -> Option<(&[u8; 32], &str)> {
    use blink_core::{ClipboardContentType, MessageBody};
    match body {
        MessageBody::Image {
            blake3_hash,
            file_name,
            ..
        } => Some((blake3_hash, file_name)),
        MessageBody::File {
            blake3_hash,
            file_name,
            mime_type,
            ..
        } => {
            let extension = std::path::Path::new(file_name)
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            (mime_type.starts_with("image/")
                || matches!(
                    extension.as_str(),
                    "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "heic" | "heif" | "avif"
                ))
            .then_some((blake3_hash, file_name))
        }
        MessageBody::Clipboard {
            content_type: ClipboardContentType::Image,
            blake3_hash,
            blob_hash,
            ..
        } => Some((blob_hash.as_ref().unwrap_or(blake3_hash), "clipboard.png")),
        _ => None,
    }
}

fn map_msg(m: &blink_core::MessageView, client: &BlinkClient) -> FfiMessageView {
    let mut hashes = Vec::new();
    collect_msg_blob_hashes(&m.body, &mut hashes);
    let blobs = if hashes.is_empty() {
        std::collections::HashMap::new()
    } else {
        client
            .find_blobs_batch(&hashes)
            .unwrap_or_default()
            .into_iter()
            .map(|(h, b)| (h, map_blob(&b)))
            .collect()
    };
    map_msg_with_blobs(m, &blobs)
}

fn collect_msg_blob_hashes(body: &blink_core::MessageBody, out: &mut Vec<[u8; 32]>) {
    use blink_core::MessageBody;
    match body {
        MessageBody::File { blake3_hash, .. } | MessageBody::Image { blake3_hash, .. } => {
            out.push(*blake3_hash);
        }
        _ => {}
    }
    if let Some((hash, _)) = image_source(body) {
        out.push(*hash);
    }
}

fn map_msg_with_blobs(
    m: &blink_core::MessageView,
    blobs: &std::collections::HashMap<[u8; 32], FfiBlobRecord>,
) -> FfiMessageView {
    use blink_core::MessageBody;
    let file = match &m.body {
        MessageBody::File {
            blake3_hash,
            file_name,
            size_bytes,
            ..
        }
        | MessageBody::Image {
            blake3_hash,
            file_name,
            size_bytes,
            ..
        } => {
            let mut record = blobs.get(blake3_hash).cloned().unwrap_or_else(|| FfiBlobRecord {
                blake3_hash: blake3_hash.to_vec(),
                file_name: file_name.clone(),
                size_bytes: *size_bytes,
                mime_type: "application/octet-stream".into(),
                local_path: None,
                received_chunks: 0,
                total_chunks: 0,
            });
            // A hash can occur in several messages under different names.
            record.file_name = file_name.clone();
            record.size_bytes = *size_bytes;
            Some(record)
        }
        _ => None,
    };
    let reactions_summary = m
        .reactions
        .iter()
        .map(|(emoji, users)| format!("{emoji} {}", users.len()))
        .collect();
    FfiMessageView {
        msg_id: m.msg_id.as_bytes().to_vec(),
        conv_id: m.conv_id.as_bytes().to_vec(),
        sender_id: m.sender_id.as_bytes().to_vec(),
        sender_fingerprint: m.sender_id.short_fingerprint(),
        hlc_ts: m.hlc_ts.as_u64(),
        msg_type: m.msg_type as u8,
        reply_to_id: m.reply_to_id.map(|r| r.as_bytes().to_vec()),
        plain_text: m.body.plain_text(),
        state: m.state as u8,
        is_recalled: matches!(m.body, blink_core::MessageBody::Recalled),
        reactions_summary,
        image: image_source(&m.body).map(|(hash, name)| FfiImageAttachment {
            blake3_hash: hash.to_vec(),
            file_name: name.to_owned(),
            local_path: match &file {
                Some(blob) => blob.local_path.clone(),
                None => blobs.get(hash).and_then(|b| b.local_path.clone()),
            },
        }),
        file,
    }
}

fn map_blob_stats(s: BlobStorageStats) -> FfiBlobStorageStats {
    FfiBlobStorageStats {
        total_blobs: s.total_blobs,
        managed_blobs: s.managed_blobs,
        managed_bytes: s.managed_bytes,
        external_blobs: s.external_blobs,
        external_bytes: s.external_bytes,
        orphan_managed_blobs: s.orphan_managed_blobs,
        orphan_managed_bytes: s.orphan_managed_bytes,
    }
}

fn map_blob_gc_report(r: BlobGcReport) -> FfiBlobGcReport {
    FfiBlobGcReport {
        removed_orphan_blobs: r.removed_orphan_blobs,
        evicted_quota_blobs: r.evicted_quota_blobs,
        removed_part_files: r.removed_part_files,
        removed_thumb_files: r.removed_thumb_files,
        freed_bytes: r.freed_bytes,
    }
}

fn map_blob(b: &blink_core::BlobRecord) -> FfiBlobRecord {
    FfiBlobRecord {
        blake3_hash: b.blake3_hash.to_vec(),
        file_name: b.file_name.clone(),
        size_bytes: b.size_bytes,
        mime_type: b.mime_type.clone(),
        local_path: b.local_path.clone().filter(|path| {
            b.total_chunks > 0
                && b.received_chunks >= b.total_chunks
                // Older clipboard records did not store the final size.
                && std::fs::metadata(path)
                    .is_ok_and(|m| m.is_file() && (b.size_bytes == 0 || m.len() == b.size_bytes))
        }),
        received_chunks: b.received_chunks,
        total_chunks: b.total_chunks,
    }
}

fn map_clip(c: &blink_core::ClipboardItemRecord) -> FfiClipboardItemRecord {
    FfiClipboardItemRecord {
        item_id: c.item_id.to_vec(),
        blake3_hash: c.blake3_hash.to_vec(),
        source_device: c.source_device.as_bytes().to_vec(),
        source_fingerprint: c.source_device.short_fingerprint(),
        content_type: c.content_type as u8,
        preview_text: c.preview_text.clone(),
        created_at: c.created_at,
    }
}

struct ListenerBridge(Box<dyn FfiBlinkEventListener>, std::sync::Weak<BlinkClient>);

impl BlinkEventListener for ListenerBridge {
    fn on_event(&self, event: BlinkEvent) {
        let mapped = match event {
            BlinkEvent::DeviceDiscovered(d) => {
                let Some(client) = self.1.upgrade() else {
                    return;
                };
                FfiBlinkEvent::DeviceDiscovered {
                    device: map_device(&d, client.self_device_id()),
                }
            }
            BlinkEvent::PairingRequested { device_id } => FfiBlinkEvent::PairingRequested {
                device_id: device_id.as_bytes().to_vec(),
                short_fingerprint: device_id.short_fingerprint(),
            },
            BlinkEvent::PairingFailed { device_id } => FfiBlinkEvent::PairingFailed {
                device_id: device_id.as_bytes().to_vec(),
            },
            BlinkEvent::DeviceVerified {
                device_id,
                trust_level,
            } => FfiBlinkEvent::DeviceVerified {
                device_id: device_id.as_bytes().to_vec(),
                trust_level: trust_level as u8,
            },
            BlinkEvent::ConversationUpdated(c) => FfiBlinkEvent::ConversationUpdated {
                conversation: map_conv(&c),
            },
            BlinkEvent::MessageReceived(m) => {
                let Some(client) = self.1.upgrade() else {
                    return;
                };
                FfiBlinkEvent::MessageReceived {
                    message: map_msg(&m, &client),
                }
            }
            BlinkEvent::MessageStateChanged {
                conv_id,
                msg_id,
                state,
            } => FfiBlinkEvent::MessageStateChanged {
                conv_id: conv_id.as_bytes().to_vec(),
                msg_id: msg_id.as_bytes().to_vec(),
                state: state as u8,
            },
            BlinkEvent::MessageRecalled { conv_id, msg_id } => FfiBlinkEvent::MessageRecalled {
                conv_id: conv_id.as_bytes().to_vec(),
                msg_id: msg_id.as_bytes().to_vec(),
            },
            BlinkEvent::ReactionUpdated {
                conv_id,
                msg_id,
                emoji,
                sender_id,
            } => FfiBlinkEvent::ReactionUpdated {
                conv_id: conv_id.as_bytes().to_vec(),
                msg_id: msg_id.as_bytes().to_vec(),
                emoji,
                sender_id: sender_id.as_bytes().to_vec(),
            },
            BlinkEvent::ClipboardSynced(item) => FfiBlinkEvent::ClipboardSynced {
                item: map_clip(&item),
            },
            BlinkEvent::TransferProgress {
                blake3_hash,
                received_chunks,
                total_chunks,
            } => FfiBlinkEvent::TransferProgress {
                blake3_hash: blake3_hash.to_vec(),
                received_chunks,
                total_chunks,
            },
            BlinkEvent::DeviceOffline(id) => FfiBlinkEvent::DeviceOffline {
                device_id: id.as_bytes().to_vec(),
            },
            BlinkEvent::TypingIndicator {
                conv_id,
                sender_id,
                is_typing,
            } => FfiBlinkEvent::TypingIndicator {
                conv_id: conv_id.as_bytes().to_vec(),
                sender_id: sender_id.as_bytes().to_vec(),
                is_typing,
            },
            BlinkEvent::TotpVaultUpdated => FfiBlinkEvent::TotpVaultUpdated,
            BlinkEvent::SelfUpgradeRequested { device_id } => FfiBlinkEvent::SelfUpgradeRequested {
                device_id: device_id.as_bytes().to_vec(),
                short_fingerprint: device_id.short_fingerprint(),
            },
            BlinkEvent::SelfUpgradeDeclined { device_id } => FfiBlinkEvent::SelfUpgradeDeclined {
                device_id: device_id.as_bytes().to_vec(),
            },
            BlinkEvent::SelfClusterAutoLinked {
                device_id,
                device_name,
                via_device_id,
                via_device_name,
            } => FfiBlinkEvent::SelfClusterAutoLinked {
                device_id: device_id.as_bytes().to_vec(),
                device_name,
                via_device_id: via_device_id.as_bytes().to_vec(),
                via_device_name,
            },
            BlinkEvent::SelfClusterMemberRevoked {
                device_id,
                device_name,
                via_device_id,
                via_device_name,
            } => FfiBlinkEvent::SelfClusterMemberRevoked {
                device_id: device_id.as_bytes().to_vec(),
                device_name,
                via_device_id: via_device_id.as_bytes().to_vec(),
                via_device_name,
            },
            BlinkEvent::QuickDropOffered(session) => FfiBlinkEvent::QuickDropOffered {
                session: map_quick_drop_session(&session),
            },
            BlinkEvent::QuickDropUpdated(session) => FfiBlinkEvent::QuickDropUpdated {
                session: map_quick_drop_session(&session),
            },
            BlinkEvent::DeviceRemoved(_)
            | BlinkEvent::ConversationDeleted(_) => return,
        };
        self.0.on_event(mapped);
    }
}

#[derive(uniffi::Object)]
pub struct FfiBlinkClient {
    inner: Arc<BlinkClient>,
}

#[uniffi::export]
impl FfiBlinkClient {
    #[uniffi::constructor]
    pub fn start(
        config: FfiBlinkConfig,
        adapters: Box<dyn FfiPlatformAdapters>,
    ) -> Result<Arc<Self>, FfiBlinkError> {
        let cfg = BlinkConfig {
            data_dir: config.data_dir,
            device_name: config.device_name,
            listen_port: config.listen_port,
            auto_download_limit: config.auto_download_limit,
            enable_lan_discovery: true,
        };
        let inner = BlinkClient::start(cfg, Arc::new(AdapterBridge(adapters)))?;
        Ok(Arc::new(Self { inner }))
    }

    pub fn shutdown(&self) {
        self.inner.shutdown();
    }

    pub fn on_app_lifecycle(&self, state: FfiAppLifecycleState) {
        let mapped = match state {
            FfiAppLifecycleState::Foreground => AppLifecycleState::Foreground,
            FfiAppLifecycleState::Background => AppLifecycleState::Background,
            FfiAppLifecycleState::Suspended => AppLifecycleState::Suspended,
        };
        self.inner.on_app_lifecycle(mapped);
    }

    pub fn on_network_changed(&self) {
        self.inner.on_network_changed();
    }

    pub fn self_device_id(&self) -> Vec<u8> {
        self.inner.self_device_id().as_bytes().to_vec()
    }

    pub fn self_fingerprint(&self) -> String {
        self.inner.self_fingerprint()
    }

    pub fn device_name(&self) -> String {
        self.inner.device_name()
    }

    pub fn set_device_name(&self, name: Option<String>) -> Result<String, FfiBlinkError> {
        Ok(self.inner.set_device_name(name)?)
    }

    pub fn local_port(&self) -> u16 {
        self.inner.local_addr().port()
    }

    pub fn set_auto_clipboard_sync(&self, enabled: bool) {
        self.inner.set_auto_clipboard_sync(enabled);
    }

    pub fn auto_clipboard_sync(&self) -> bool {
        self.inner.auto_clipboard_sync()
    }

    pub fn connect_manual_address(&self, ip_port: String) -> Result<(), FfiBlinkError> {
        self.inner.connect_manual_address(&ip_port)?;
        Ok(())
    }

    pub fn list_discovered_devices(&self) -> Vec<FfiDeviceInfo> {
        self.inner
            .list_discovered_devices()
            .iter()
            .map(|device| map_device(device, self.inner.self_device_id()))
            .collect()
    }

    pub fn start_pairing(&self, device_id: Vec<u8>) -> Result<String, FfiBlinkError> {
        Ok(self
            .inner
            .start_pairing(DeviceId::from_slice(&device_id)?)?)
    }

    pub fn cancel_pairing(&self, device_id: Vec<u8>) -> Result<(), FfiBlinkError> {
        self.inner.cancel_pairing(DeviceId::from_slice(&device_id)?);
        Ok(())
    }

    pub fn confirm_pairing(
        &self,
        device_id: Vec<u8>,
        pin: String,
        mark_as_self: bool,
    ) -> Result<(), FfiBlinkError> {
        self.inner
            .confirm_pairing(DeviceId::from_slice(&device_id)?, &pin, mark_as_self)?;
        Ok(())
    }

    pub fn request_self_upgrade(&self, device_id: Vec<u8>) -> Result<(), FfiBlinkError> {
        self.inner
            .request_self_upgrade(DeviceId::from_slice(&device_id)?)?;
        Ok(())
    }

    pub fn respond_self_upgrade(
        &self,
        device_id: Vec<u8>,
        accept: bool,
    ) -> Result<(), FfiBlinkError> {
        self.inner
            .respond_self_upgrade(DeviceId::from_slice(&device_id)?, accept)?;
        Ok(())
    }

    pub fn cancel_self_upgrade(&self, device_id: Vec<u8>) -> Result<(), FfiBlinkError> {
        self.inner
            .cancel_self_upgrade(DeviceId::from_slice(&device_id)?);
        Ok(())
    }

    pub fn open_direct_chat(
        &self,
        peer_device_id: Vec<u8>,
    ) -> Result<FfiConversationSummary, FfiBlinkError> {
        let c = self
            .inner
            .open_direct_chat(DeviceId::from_slice(&peer_device_id)?)?;
        Ok(map_conv(&c))
    }

    pub fn create_group(
        &self,
        title: String,
        member_ids: Vec<Vec<u8>>,
    ) -> Result<FfiConversationSummary, FfiBlinkError> {
        let mut members = Vec::with_capacity(member_ids.len());
        for m in member_ids {
            members.push(DeviceId::from_slice(&m)?);
        }
        let c = self.inner.create_group(title, members)?;
        Ok(map_conv(&c))
    }

    pub fn invite_to_group(
        &self,
        conv_id: Vec<u8>,
        member_ids: Vec<Vec<u8>>,
    ) -> Result<Vec<Vec<u8>>, FfiBlinkError> {
        let mut members = Vec::with_capacity(member_ids.len());
        for m in member_ids {
            members.push(DeviceId::from_slice(&m)?);
        }
        let all = self
            .inner
            .invite_to_group(ConversationId::from_slice(&conv_id)?, members)?;
        Ok(all.into_iter().map(|d| d.as_bytes().to_vec()).collect())
    }

    pub fn delete_conversation(&self, conv_id: Vec<u8>) -> Result<(), FfiBlinkError> {
        self.inner
            .delete_conversation(ConversationId::from_slice(&conv_id)?)?;
        Ok(())
    }

    pub fn set_conversation_pinned(
        &self,
        conv_id: Vec<u8>,
        pinned: bool,
    ) -> Result<FfiConversationSummary, FfiBlinkError> {
        let c = self
            .inner
            .set_conversation_pinned(ConversationId::from_slice(&conv_id)?, pinned)?;
        Ok(map_conv(&c))
    }

    pub fn rotate_group_key(&self, conv_id: Vec<u8>) -> Result<u64, FfiBlinkError> {
        Ok(self
            .inner
            .rotate_group_key(ConversationId::from_slice(&conv_id)?)?)
    }

    pub fn remove_group_member(
        &self,
        conv_id: Vec<u8>,
        target_id: Vec<u8>,
    ) -> Result<Vec<Vec<u8>>, FfiBlinkError> {
        let rem = self.inner.remove_group_member(
            ConversationId::from_slice(&conv_id)?,
            DeviceId::from_slice(&target_id)?,
        )?;
        Ok(rem.into_iter().map(|d| d.as_bytes().to_vec()).collect())
    }

    pub fn leave_group(&self, conv_id: Vec<u8>) -> Result<(), FfiBlinkError> {
        self.inner
            .leave_group(ConversationId::from_slice(&conv_id)?)?;
        Ok(())
    }

    pub fn remove_device(&self, device_id: Vec<u8>) -> Result<(), FfiBlinkError> {
        self.inner
            .remove_device(DeviceId::from_slice(&device_id)?)?;
        Ok(())
    }

    pub fn request_sync(&self, peer_id: Vec<u8>, conv_id: Vec<u8>) -> Result<(), FfiBlinkError> {
        self.inner.request_sync(
            DeviceId::from_slice(&peer_id)?,
            ConversationId::from_slice(&conv_id)?,
        )?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn request_file_download(
        &self,
        peer_id: Vec<u8>,
        blake3_hash: Vec<u8>,
        file_name: String,
        size_bytes: u64,
        total_chunks: u32,
        file_key: Vec<u8>,
        dest_dir: String,
    ) -> Result<String, FfiBlinkError> {
        let hash: [u8; 32] = blake3_hash.try_into().map_err(|_| FfiBlinkError::Failure {
            reason: "blake3_hash must be 32 bytes".into(),
        })?;
        let key: [u8; 32] = file_key.try_into().map_err(|_| FfiBlinkError::Failure {
            reason: "file_key must be 32 bytes".into(),
        })?;
        let dest = self.inner.request_file_download(
            DeviceId::from_slice(&peer_id)?,
            hash,
            file_name,
            size_bytes,
            total_chunks,
            key,
            PathBuf::from(dest_dir),
        )?;
        Ok(dest.to_string_lossy().to_string())
    }

    pub fn list_conversations(&self) -> Result<Vec<FfiConversationSummary>, FfiBlinkError> {
        Ok(self
            .inner
            .list_conversations()?
            .iter()
            .map(map_conv)
            .collect())
    }

    pub fn list_conversation_members(
        &self,
        conv_id: Vec<u8>,
    ) -> Result<Vec<Vec<u8>>, FfiBlinkError> {
        Ok(self
            .inner
            .list_conversation_members(ConversationId::from_slice(&conv_id)?)?
            .into_iter()
            .map(|d| d.as_bytes().to_vec())
            .collect())
    }

    pub fn list_messages(
        &self,
        conv_id: Vec<u8>,
        before_hlc: Option<u64>,
        limit: u32,
    ) -> Result<Vec<FfiMessageView>, FfiBlinkError> {
        let msgs = self.inner.list_messages(
            ConversationId::from_slice(&conv_id)?,
            before_hlc.map(HlcTimestamp),
            limit,
        )?;
        let mut hashes = Vec::new();
        for m in &msgs {
            collect_msg_blob_hashes(&m.body, &mut hashes);
        }
        hashes.sort_unstable();
        hashes.dedup();
        let blobs: std::collections::HashMap<[u8; 32], FfiBlobRecord> = if hashes.is_empty() {
            std::collections::HashMap::new()
        } else {
            self.inner
                .find_blobs_batch(&hashes)
                .unwrap_or_default()
                .into_iter()
                .map(|(h, b)| (h, map_blob(&b)))
                .collect()
        };
        Ok(msgs
            .iter()
            .map(|m| map_msg_with_blobs(m, &blobs))
            .collect())
    }

    pub fn request_message_download(&self, msg_id: Vec<u8>) -> Result<(), FfiBlinkError> {
        self.inner.request_message_download(
            MessageId::from_slice(&msg_id)?,
            self.inner.downloads_dir(),
        )?;
        Ok(())
    }

    pub fn find_blob(&self, hash: Vec<u8>) -> Result<Option<FfiBlobRecord>, FfiBlinkError> {
        let hash = hash.try_into().map_err(|_| FfiBlinkError::Failure {
            reason: "blake3_hash must be 32 bytes".into(),
        })?;
        Ok(self.inner.find_blob(&hash)?.as_ref().map(map_blob))
    }

    pub fn read_clipboard_full_text(&self, hash: Vec<u8>) -> Result<Option<String>, FfiBlinkError> {
        let hash: [u8; 32] = hash.try_into().map_err(|_| FfiBlinkError::Failure {
            reason: "blake3_hash must be 32 bytes".into(),
        })?;
        Ok(self.inner.read_clipboard_full_text(&hash)?)
    }

    pub fn list_blobs(&self, limit: u32) -> Result<Vec<FfiBlobRecord>, FfiBlinkError> {
        Ok(self.inner.list_blobs(limit)?.iter().map(map_blob).collect())
    }

    pub fn cancel_download(
        &self,
        blake3_hash: Vec<u8>,
        keep_partial: bool,
    ) -> Result<bool, FfiBlinkError> {
        let hash: [u8; 32] = blake3_hash.try_into().map_err(|_| FfiBlinkError::Failure {
            reason: "blake3_hash must be 32 bytes".into(),
        })?;
        Ok(self.inner.cancel_download(hash, keep_partial)?)
    }

    pub fn run_blob_gc(
        &self,
        max_managed_bytes: u64,
        min_orphan_age_secs: u64,
    ) -> Result<FfiBlobGcReport, FfiBlinkError> {
        Ok(map_blob_gc_report(
            self.inner
                .run_blob_gc(max_managed_bytes, min_orphan_age_secs)?,
        ))
    }

    pub fn blob_storage_stats(&self) -> Result<FfiBlobStorageStats, FfiBlinkError> {
        Ok(map_blob_stats(self.inner.blob_storage_stats()?))
    }

    pub fn list_clipboard_items(
        &self,
        limit: u32,
    ) -> Result<Vec<FfiClipboardItemRecord>, FfiBlinkError> {
        Ok(self
            .inner
            .list_clipboard_items(limit)?
            .iter()
            .map(map_clip)
            .collect())
    }

    pub fn write_clipboard_text(&self, text: String) -> Result<(), FfiBlinkError> {
        self.inner.write_clipboard_text(&text)?;
        Ok(())
    }

    pub fn search_messages(
        &self,
        query: String,
        limit: u32,
    ) -> Result<Vec<FfiSearchHit>, FfiBlinkError> {
        Ok(self
            .inner
            .search_messages(&query, limit)?
            .into_iter()
            .map(|h| FfiSearchHit {
                msg_id: h.msg_id.as_bytes().to_vec(),
                conv_id: h.conv_id.as_bytes().to_vec(),
                snippet: h.snippet,
                hlc_ts: h.hlc_ts.as_u64(),
            })
            .collect())
    }

    pub fn send_text(
        &self,
        conv_id: Vec<u8>,
        text: String,
        reply_to: Option<Vec<u8>>,
        mentions: Vec<Vec<u8>>,
    ) -> Result<FfiMessageView, FfiBlinkError> {
        let reply = reply_to.map(|b| MessageId::from_slice(&b)).transpose()?;
        let mut mention_ids = Vec::with_capacity(mentions.len());
        for m in mentions {
            mention_ids.push(DeviceId::from_slice(&m)?);
        }
        let msg = self.inner.send_text(
            ConversationId::from_slice(&conv_id)?,
            text,
            reply,
            mention_ids,
        )?;
        Ok(map_msg(&msg, &self.inner))
    }

    pub fn send_file(
        &self,
        conv_id: Vec<u8>,
        file_path: String,
    ) -> Result<FfiMessageView, FfiBlinkError> {
        let msg = self
            .inner
            .send_file(ConversationId::from_slice(&conv_id)?, &file_path)?;
        Ok(map_msg(&msg, &self.inner))
    }

    pub fn push_clipboard(&self, conv_id: Vec<u8>) -> Result<FfiMessageView, FfiBlinkError> {
        let msg = self
            .inner
            .push_clipboard(ConversationId::from_slice(&conv_id)?)?;
        Ok(map_msg(&msg, &self.inner))
    }

    pub fn mark_read(&self, conv_id: Vec<u8>, up_to_hlc: u64) -> Result<(), FfiBlinkError> {
        self.inner.mark_read(
            ConversationId::from_slice(&conv_id)?,
            HlcTimestamp(up_to_hlc),
        )?;
        Ok(())
    }

    pub fn add_reaction(&self, msg_id: Vec<u8>, emoji: String) -> Result<(), FfiBlinkError> {
        self.inner
            .add_reaction(MessageId::from_slice(&msg_id)?, emoji)?;
        Ok(())
    }

    pub fn recall_message(&self, msg_id: Vec<u8>) -> Result<(), FfiBlinkError> {
        self.inner.recall_message(MessageId::from_slice(&msg_id)?)?;
        Ok(())
    }

    pub fn forward_message(
        &self,
        msg_id: Vec<u8>,
        target_conv_id: Vec<u8>,
    ) -> Result<FfiMessageView, FfiBlinkError> {
        let msg = self.inner.forward_message(
            MessageId::from_slice(&msg_id)?,
            ConversationId::from_slice(&target_conv_id)?,
        )?;
        Ok(map_msg(&msg, &self.inner))
    }

    pub fn send_typing(&self, conv_id: Vec<u8>, is_typing: bool) -> Result<(), FfiBlinkError> {
        self.inner
            .send_typing(ConversationId::from_slice(&conv_id)?, is_typing)?;
        Ok(())
    }

    pub fn suppress_clipboard_sync_text(&self, text: String) {
        self.inner.suppress_clipboard_sync_text(&text);
    }

    pub fn preview_totp_uri(
        &self,
        uri: String,
        now_secs: u64,
    ) -> Result<FfiTotpParsedPreview, FfiBlinkError> {
        let preview = self.inner.preview_totp_uri(&uri, now_secs)?;
        Ok(map_totp_preview(preview))
    }

    pub fn add_totp_from_uri(
        &self,
        uri: String,
        issuer_override: Option<String>,
        account_override: Option<String>,
        note: String,
    ) -> Result<FfiTotpCodeView, FfiBlinkError> {
        let view = self
            .inner
            .add_totp_from_uri(&uri, issuer_override, account_override, note)?;
        Ok(map_totp_code(view))
    }

    pub fn add_totp_manual(
        &self,
        issuer: String,
        account: String,
        secret_base32: String,
        algorithm: u8,
        digits: u8,
        period: u32,
        note: String,
    ) -> Result<FfiTotpCodeView, FfiBlinkError> {
        let view = self.inner.add_totp_manual(
            issuer,
            account,
            secret_base32,
            TotpAlgorithm::from_u8(algorithm),
            digits,
            period,
            note,
        )?;
        Ok(map_totp_code(view))
    }

    pub fn update_totp_entry(
        &self,
        id: Vec<u8>,
        issuer: String,
        account: String,
        note: String,
        pinned: bool,
    ) -> Result<FfiTotpCodeView, FfiBlinkError> {
        let entry_id = parse_totp_id(&id)?;
        let view = self
            .inner
            .update_totp_entry(entry_id, issuer, account, note, pinned)?;
        Ok(map_totp_code(view))
    }

    pub fn delete_totp_entry(&self, id: Vec<u8>) -> Result<(), FfiBlinkError> {
        let entry_id = parse_totp_id(&id)?;
        self.inner.delete_totp_entry(entry_id)?;
        Ok(())
    }

    pub fn list_totp_codes(&self, now_secs: u64) -> Vec<FfiTotpCodeView> {
        self.inner
            .list_totp_codes(now_secs)
            .into_iter()
            .map(map_totp_code)
            .collect()
    }

    pub fn sync_totp_vault_now(&self) {
        self.inner.sync_totp_vault_now();
    }

    pub fn export_totp_backup(
        &self,
        passphrase: String,
        include_identity: bool,
    ) -> Result<Vec<u8>, FfiBlinkError> {
        Ok(self
            .inner
            .export_totp_backup(&passphrase, include_identity)?)
    }

    pub fn import_totp_backup(
        &self,
        archive: Vec<u8>,
        passphrase: String,
    ) -> Result<FfiTotpImportReport, FfiBlinkError> {
        let report = self.inner.import_totp_backup(&archive, &passphrase)?;
        Ok(map_totp_import_report(report))
    }

    pub fn export_totp_uris(&self) -> Result<Vec<String>, FfiBlinkError> {
        Ok(self.inner.export_totp_uris()?)
    }

    pub fn import_totp_uris(&self, uris: Vec<String>) -> Result<FfiTotpImportReport, FfiBlinkError> {
        let report = self.inner.import_totp_uris(&uris)?;
        Ok(map_totp_import_report(report))
    }

    pub fn import_google_authenticator_migration(
        &self,
        uri: String,
    ) -> Result<FfiTotpImportReport, FfiBlinkError> {
        let report = self.inner.import_google_authenticator_migration(&uri)?;
        Ok(map_totp_import_report(report))
    }

    pub fn create_pairing_qr(
        &self,
        addr_override: Option<String>,
        allow_self: bool,
    ) -> Result<String, FfiBlinkError> {
        Ok(self.inner.create_pairing_qr(addr_override, allow_self)?)
    }

    pub fn cancel_pairing_qr(&self) {
        self.inner.cancel_pairing_qr();
    }

    pub fn connect_and_pair_via_uri(
        &self,
        uri: String,
        mark_as_self: bool,
    ) -> Result<Vec<u8>, FfiBlinkError> {
        let device_id = self.inner.connect_and_pair_via_uri(&uri, mark_as_self)?;
        Ok(device_id.as_bytes().to_vec())
    }

    pub fn send_quick_drop(
        &self,
        target_device_id: Vec<u8>,
        paths: Vec<String>,
    ) -> Result<FfiQuickDropSessionView, FfiBlinkError> {
        let peer = DeviceId::from_slice(&target_device_id)?;
        let session = self.inner.send_quick_drop(peer, paths)?;
        Ok(map_quick_drop_session(&session))
    }

    pub fn respond_quick_drop(
        &self,
        session_id: Vec<u8>,
        accept: bool,
        save_dir: Option<String>,
    ) -> Result<FfiQuickDropSessionView, FfiBlinkError> {
        let sid = parse_quick_drop_session_id(&session_id)?;
        let session = self
            .inner
            .respond_quick_drop(sid, accept, save_dir.map(PathBuf::from))?;
        Ok(map_quick_drop_session(&session))
    }

    pub fn cancel_quick_drop(&self, session_id: Vec<u8>) -> Result<(), FfiBlinkError> {
        let sid = parse_quick_drop_session_id(&session_id)?;
        Ok(self.inner.cancel_quick_drop(sid)?)
    }

    pub fn list_quick_drop_sessions(&self) -> Vec<FfiQuickDropSessionView> {
        self.inner
            .list_quick_drop_sessions()
            .iter()
            .map(map_quick_drop_session)
            .collect()
    }

    pub fn clear_quick_drop_history(&self) {
        self.inner.clear_quick_drop_history();
    }

    pub fn quick_drop_receive_policy(&self) -> u8 {
        self.inner.quick_drop_receive_policy() as u8
    }

    pub fn set_quick_drop_receive_policy(&self, policy: u8) -> Result<(), FfiBlinkError> {
        self.inner
            .set_quick_drop_receive_policy(parse_quick_drop_policy(policy)?);
        Ok(())
    }

    pub fn default_quick_drop_dir(&self) -> String {
        self.inner
            .default_quick_drop_dir()
            .to_string_lossy()
            .into_owned()
    }

    pub fn set_quick_drop_save_dir(&self, dir: Option<String>) {
        self.inner.set_quick_drop_save_dir(dir.map(PathBuf::from));
    }

    pub fn subscribe_events(&self, listener: Box<dyn FfiBlinkEventListener>) {
        self.inner.subscribe_events(Box::new(ListenerBridge(
            listener,
            Arc::downgrade(&self.inner),
        )));
    }
}

#[cfg(test)]
mod image_tests {
    use super::*;
    use blink_core::{ClipboardContentType, MessageBody};

    #[test]
    fn only_complete_local_files_are_available_to_export() {
        let path = std::env::current_exe().unwrap();
        let mut blob = blink_core::BlobRecord {
            blake3_hash: [7; 32],
            file_name: "report.pdf".into(),
            size_bytes: path.metadata().unwrap().len(),
            mime_type: "application/pdf".into(),
            local_path: Some(path.to_string_lossy().into_owned()),
            received_chunks: 1,
            total_chunks: 2,
        };
        assert!(map_blob(&blob).local_path.is_none());
        blob.received_chunks = 2;
        assert_eq!(map_blob(&blob).local_path, blob.local_path);
        blob.size_bytes += 1;
        assert!(map_blob(&blob).local_path.is_none());
        blob.local_path = None;
        assert!(map_blob(&blob).local_path.is_none());
    }

    fn file(name: &str, mime: &str, value: u8) -> MessageBody {
        MessageBody::File {
            file_name: name.into(),
            mime_type: mime.into(),
            size_bytes: 32,
            blake3_hash: [value; 32],
            total_chunks: 1,
            file_key: [0; 32],
        }
    }

    #[test]
    fn identifies_image_attachments_by_type_and_content_hash() {
        for value in [1, 2] {
            let photo = file("photo.JPEG", "application/octet-stream", value);
            assert_eq!(image_source(&photo), Some((&[value; 32], "photo.JPEG")));
        }
        assert!(image_source(&file("no-extension", "image/png", 3)).is_some());
        assert!(image_source(&file("photo.png.txt", "text/plain", 4)).is_none());
        assert!(image_source(&MessageBody::Recalled).is_none());
        let clip = MessageBody::Clipboard {
            content_type: ClipboardContentType::Image,
            preview_text: "test".into(),
            blake3_hash: [5; 32],
            blob_hash: Some([6; 32]),
        };
        assert_eq!(image_source(&clip), Some((&[6; 32], "clipboard.png")));
    }
}
